//! Captura con la API de Windows (Windows.Graphics.Capture).
//!
//! No se engancha al juego ni toca su proceso: lee la misma imagen que Windows ya compone.
//! La imagen nunca sale de la tarjeta gráfica hasta estar comprimida.

use crate::codificador::{Formato, Imagen, Quien, Video};
use crate::sesion::Cintas;
use crate::tarjetas::{anotar_lenta, candidatos, es, es_lenta, Candidato, AUTOMATICA};
use crate::ventanas::{ahora, iniciar_com};
use anyhow::{anyhow, bail, Context, Result};
use clipazo_nucleo::ajustes::Captura as Ajustes;
use clipazo_nucleo::SEGUNDO;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{factory, Interface, PCWSTR};
use windows::Foundation::TimeSpan;
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_NV12,
    DXGI_RATIONAL, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{IDXGIAdapter1, IDXGIDevice};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::Threading::{
    CreateWaitableTimerExW, GetCurrentProcess, GetCurrentThread, ProcessPowerThrottling, SetProcessInformation, SetThreadPriority,
    SetWaitableTimer, WaitForSingleObject, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE, THREAD_PRIORITY_HIGHEST, TIMER_ALL_ACCESS,
};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

/// Imágenes en juego a la vez entre el conversor y el codificador, como mucho.
pub const TEXTURAS: usize = 10;

/// Tres en fila, una comprimiéndose y otra por llenar. Los codificadores de Windows además se
/// quedan con algunas adentro y no dicen cuántas.
fn texturas(quien: Quien) -> usize {
    if let Quien::Tarjeta(_) = quien { TEXTURAS } else { 6 }
}

#[derive(Clone, Copy)]
pub enum Destino {
    /// Identificador de la ventana del juego.
    Ventana(isize),
    Pantalla,
    /// Imágenes propias, siempre las mismas, para medir sin mirar la pantalla de nadie.
    Prueba,
}

/// Por qué dejó de grabar.
enum Fin {
    Pedido,
    /// Esta tarjeta no alcanza y hay otra por probar.
    Lenta,
}

/// Graba hasta que `parar` sea verdadero. Bloquea el hilo.
pub fn grabar(destino: Destino, a: &Ajustes, parar: &AtomicBool, cintas: Arc<Mutex<Cintas>>) -> Result<()> {
    iniciar_com();
    let _pausas = PausasCortas::pedir();
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        while let Fin::Lenta = tomar(destino, a, parar, &cintas)? {
            // La otra tarjeta comprime distinto: lo grabado hasta aquí no se puede mezclar.
            let mut c = cintas.lock().unwrap();
            c.video.vaciar();
            (c.sps, c.pps, c.cuadros, c.perdidos) = (vec![], vec![], 0, 0);
        }
    }
    Ok(())
}

/// Abre el primer codificador que pueda con lo pedido. Solo si ninguno puede se baja un escalón.
#[allow(clippy::type_complexity)]
unsafe fn elegir(
    a: &Ajustes,
    lista: &[Candidato],
    tamano: (u32, u32),
    cintas: &Arc<Mutex<Cintas>>,
) -> Result<(ID3D11Device, ID3D11DeviceContext, Video, Formato, usize)> {
    let pedido = medida(tamano.0, tamano.1, a.alto);
    let menor = medida(tamano.0, tamano.1, a.alto.min(1080));
    let mut escalones = vec![(pedido, a.fps), (pedido, a.fps.min(120)), (menor, a.fps.min(120)), (menor, a.fps.min(60))];
    escalones.dedup();
    let mut error = anyhow!("sin formatos");
    // Abrir una tarjeta la despierta: cada una se abre solo si llega su turno.
    let mut abiertas: Vec<Option<(ID3D11Device, ID3D11DeviceContext)>> = vec![None; lista.len()];
    for &((ancho, alto), fps) in &escalones {
        for (i, c) in lista.iter().enumerate() {
            if a.grafica == AUTOMATICA && i + 1 < lista.len() && es_lenta(c, alto, fps) {
                continue;
            }
            let (d, contexto) = match &abiertas[i] {
                Some(x) => x.clone(),
                None => match crear_dispositivo(&c.tarjeta.adaptador) {
                    Ok(x) => abiertas[i].insert(x).clone(),
                    Err(e) => {
                        error = e;
                        continue;
                    }
                },
            };
            let f = Formato { ancho, alto, fps, mbps: a.mbps };
            let (recibe, avisa) = (cintas.clone(), cintas.clone());
            let salida = move |pts, cuadro: clipazo_nucleo::mp4::Cuadro| {
                let mut c = recibe.lock().unwrap();
                if let Some(s) = cuadro.sps {
                    c.sps = s;
                }
                if let Some(p) = cuadro.pps {
                    c.pps = p;
                }
                c.video.meter(&cuadro.datos, pts, cuadro.clave);
            };
            match Video::abrir(&d, c.quien, f, salida, move |e| avisa.lock().unwrap().fallo = Some(e)) {
                Ok(v) => return Ok((d, contexto, v, f, i)),
                Err(e) => error = e,
            }
        }
    }
    Err(error)
}

unsafe fn abrir_origen(destino: Destino, ventana: HWND, monitor: HMONITOR) -> Result<(GraphicsCaptureItem, SizeInt32)> {
    let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
    let origen: GraphicsCaptureItem = match destino {
        Destino::Ventana(_) => interop.CreateForWindow(ventana),
        _ => interop.CreateForMonitor(monitor),
    }
    .context("Windows no dejó capturar esta ventana")?;
    let tamano = origen.Size()?;
    if tamano.Width < 64 || tamano.Height < 64 {
        bail!("la ventana está minimizada");
    }
    Ok((origen, tamano))
}

unsafe fn tomar(destino: Destino, a: &Ajustes, parar: &AtomicBool, cintas: &Arc<Mutex<Cintas>>) -> Result<Fin> {
    let ventana = match destino {
        Destino::Ventana(v) => HWND(v as *mut _),
        _ => HWND::default(),
    };
    let cercano = if let Destino::Ventana(_) = destino { MONITOR_DEFAULTTONEAREST } else { MONITOR_DEFAULTTOPRIMARY };
    let monitor = MonitorFromWindow(ventana, cercano);

    // Un juego que recién abre puede tardar en tener su ventana lista.
    let limite = ahora() + 8 * SEGUNDO;
    let (origen, mut tamano) = loop {
        if let Destino::Prueba = destino {
            break (None, SizeInt32 { Width: VISTA.0 as i32, Height: VISTA.1 as i32 });
        }
        match abrir_origen(destino, ventana, monitor) {
            Ok((o, t)) => break (Some(o), t),
            Err(e) if parar.load(Ordering::Relaxed) || ahora() > limite => return Err(e),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(200)),
        }
    };

    let lista = candidatos(&a.grafica, monitor)?;
    let (dispositivo, contexto, codificador, f, cual) = elegir(a, &lista, (tamano.Width as u32, tamano.Height as u32), cintas)?;
    let elegido = &lista[cual];
    // Otra tarjeta que todavía no se haya descartado para este formato. Una prueba no descarta a nadie.
    let hay_otra = a.grafica == AUTOMATICA
        && !matches!(destino, Destino::Prueba)
        && lista.iter().any(|c| c.quien != Quien::Procesador && c.nombre() != elegido.nombre() && !es_lenta(c, f.alto, f.fps));
    {
        let pedido = medida(tamano.Width as u32, tamano.Height as u32, a.alto);
        let mut c = cintas.lock().unwrap();
        (c.ancho, c.alto, c.fps) = (f.ancho, f.alto, f.fps);
        c.codificador = elegido.nombre().into();
        c.nota = if a.grafica != AUTOMATICA && !es(elegido, &a.grafica) {
            Some(format!("No pude usar {} para grabar. Estoy usando {}", a.grafica, elegido.nombre()))
        } else if (f.alto, f.fps) != (pedido.1, a.fps) {
            Some(format!("Tu equipo no pudo con {}p a {} fps. Estoy grabando a {}p y {} fps", pedido.1, a.fps, f.alto, f.fps))
        } else {
            None
        };
    }

    let periodo = SEGUNDO / f.fps as i64;
    let mut fuente = match origen {
        Some(o) => Fuente::de_windows(&dispositivo, &o, tamano, matches!(destino, Destino::Pantalla), periodo)?,
        None => Fuente::de_prueba(&dispositivo, &contexto, periodo)?,
    };
    let cuantas = texturas(elegido.quien);
    let mut conversor = Conversor::nuevo(&dispositivo, &contexto, (tamano.Width as u32, tamano.Height as u32), f, cuantas)?;
    let reloj = Reloj::nuevo()?;
    let mut ultima: Option<ID3D11Texture2D> = None;
    let mut siguiente = ahora() + periodo;
    let mut fin = Fin::Pedido;
    while !parar.load(Ordering::Relaxed) {
        reloj.esperar(siguiente);
        let pts = siguiente;
        siguiente += periodo;
        // Tras una pausa larga del sistema se retoma, en vez de disparar cuadros atrasados.
        if ahora() - siguiente > 4 * periodo {
            siguiente = ahora() + periodo;
        }

        match fuente.nueva(tamano)? {
            // La captura tiene que seguir viva hasta terminar de convertirla.
            Some(Nueva::Imagen(t, _viva)) => ultima = Some(conversor.convertir(&t)?),
            Some(Nueva::OtroTamano(t)) => {
                tamano = t;
                conversor = Conversor::nuevo(&dispositivo, &contexto, (t.Width as u32, t.Height as u32), f, cuantas)?;
            }
            None => {}
        }
        if let Some(t) = &ultima {
            let entro = codificador.enviar(Imagen { textura: t.clone(), pts, dura: periodo });
            if entro {
                conversor.enviada(t);
            }
            let mut c = cintas.lock().unwrap();
            c.cuadros += 1;
            c.perdidos += !entro as u64;
            // Pierde más de uno de cada doce durante varios segundos.
            if c.cuadros > f.fps as u64 * 8 && c.perdidos * 12 > c.cuadros {
                if hay_otra {
                    anotar_lenta(elegido, f.alto, f.fps);
                    fin = Fin::Lenta;
                    break;
                }
                if c.nota.is_none() {
                    c.nota = Some(format!("{} no alcanza a grabar {}p a {} fps. Baja los FPS o la resolución en Ajustes", elegido.nombre(), f.alto, f.fps));
                }
            }
            if c.fallo.is_some() {
                break;
            }
        }
    }
    Ok(fin)
}

/// De dónde salen las imágenes.
enum Fuente {
    Windows { winrt: IDirect3DDevice, cuadros: Direct3D11CaptureFramePool, sesion: GraphicsCaptureSession },
    /// Un fondo con mucho detalle por el que la vista se pasea como en un juego.
    Prueba { contexto: ID3D11DeviceContext, fondo: ID3D11Texture2D, vistas: [ID3D11Texture2D; 2], van: i64, periodo: i64 },
}

enum Nueva {
    Imagen(ID3D11Texture2D, Option<Direct3D11CaptureFrame>),
    OtroTamano(SizeInt32),
}

const RGB: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;
const VISTA: (u32, u32) = (1920, 1080);
const FONDO: (u32, u32) = (2560, 1440);

impl Fuente {
    unsafe fn de_windows(d: &ID3D11Device, origen: &GraphicsCaptureItem, tamano: SizeInt32, cursor: bool, periodo: i64) -> Result<Self> {
        let winrt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&d.cast::<IDXGIDevice>()?)?.cast()?;
        let cuadros = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, RGB, 2, tamano)?;
        let sesion = cuadros.CreateCaptureSession(origen)?;
        // Estas opciones dependen de la versión de Windows.
        let _ = sesion.SetIsBorderRequired(false);
        let _ = sesion.SetIsCursorCaptureEnabled(cursor);
        let _ = sesion.SetMinUpdateInterval(TimeSpan { Duration: periodo / 2 });
        sesion.StartCapture()?;
        Ok(Self::Windows { winrt, cuadros, sesion })
    }

    unsafe fn de_prueba(d: &ID3D11Device, contexto: &ID3D11DeviceContext, periodo: i64) -> Result<Self> {
        let puntos = paisaje(FONDO);
        let crear = |(ancho, alto): (u32, u32), puntos: Option<&[u32]>| -> Result<ID3D11Texture2D> {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: ancho,
                Height: alto,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let datos = puntos.map(|p| D3D11_SUBRESOURCE_DATA { pSysMem: p.as_ptr() as *const _, SysMemPitch: ancho * 4, ..Default::default() });
            let mut t = None;
            d.CreateTexture2D(&desc, datos.as_ref().map(|d| d as *const _), Some(&mut t))?;
            t.context("sin textura")
        };
        let vistas = [crear(VISTA, None)?, crear(VISTA, None)?];
        Ok(Self::Prueba { contexto: contexto.clone(), fondo: crear(FONDO, Some(&puntos))?, vistas, van: 0, periodo })
    }

    /// La imagen más nueva, si algo cambió desde la anterior.
    unsafe fn nueva(&mut self, tamano: SizeInt32) -> Result<Option<Nueva>> {
        match self {
            Self::Windows { winrt, cuadros, .. } => {
                // Si llegaron varios cuadros solo interesa el último.
                let mut nuevo = None;
                while let Ok(c) = cuadros.TryGetNextFrame() {
                    nuevo = Some(c);
                }
                let Some(c) = nuevo else { return Ok(None) };
                let t = c.ContentSize()?;
                if t != tamano && t.Width >= 64 && t.Height >= 64 {
                    drop(c);
                    cuadros.Recreate(&*winrt, RGB, 2, t)?;
                    return Ok(Some(Nueva::OtroTamano(t)));
                }
                let acceso: IDirect3DDxgiInterfaceAccess = c.Surface()?.cast()?;
                Ok(Some(Nueva::Imagen(acceso.GetInterface()?, Some(c))))
            }
            Self::Prueba { contexto, fondo, vistas, van, periodo } => {
                *van += 1;
                // El recorrido depende del tiempo y no de los cuadros: a 60 y a 120 fps se ve lo mismo.
                let t = (*van * *periodo) as f64 / SEGUNDO as f64;
                let (x, y) = (320.0 * (1.0 + (t * 2.3).sin()), 180.0 * (1.0 + (t * 3.1).cos()));
                let trozo = D3D11_BOX { left: x as u32, top: y as u32, front: 0, right: x as u32 + VISTA.0, bottom: y as u32 + VISTA.1, back: 1 };
                let vista = &vistas[*van as usize % 2];
                contexto.CopySubresourceRegion(vista, 0, 0, 0, 0, &*fondo, 0, Some(&trozo));
                Ok(Some(Nueva::Imagen(vista.clone(), None)))
            }
        }
    }
}

impl Drop for Fuente {
    fn drop(&mut self) {
        if let Self::Windows { cuadros, sesion, .. } = self {
            let _ = sesion.Close();
            let _ = cuadros.Close();
        }
    }
}

/// Manchas de todos los tamaños, de las grandes al grano. Siempre sale igual.
fn paisaje((ancho, alto): (u32, u32)) -> Vec<u32> {
    let azar = |x: u32, y: u32, lado: u32| ((x / lado).wrapping_mul(73_856_093) ^ (y / lado).wrapping_mul(19_349_663) ^ lado).wrapping_mul(2_654_435_761) >> 24;
    let punto = |x, y| {
        let luz = [(256, 5), (48, 6), (12, 8), (3, 14), (1, 26)].iter().map(|&(lado, entre)| azar(x, y, lado) / entre).sum::<u32>().min(255);
        let tono = azar(x, y, 200) / 4;
        0xFF00_0000 | luz << 16 | (luz * (255 - tono) / 255) << 8 | luz * (190 + tono) / 255
    };
    (0..alto).flat_map(|y| (0..ancho).map(move |x| punto(x, y))).collect()
}

/// Nunca agranda la imagen. H.264 en la tarjeta gráfica llega a 4096 de ancho.
pub fn medida(ancho: u32, alto: u32, maximo: u32) -> (u32, u32) {
    let h = alto.min(maximo).min(4096 * alto / ancho);
    ((ancho * h / alto) & !1, h & !1)
}

pub unsafe fn crear_dispositivo(a: &IDXGIAdapter1) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut d, mut c) = (None, None);
    let marcas = D3D11_CREATE_DEVICE_BGRA_SUPPORT
        | D3D11_CREATE_DEVICE_VIDEO_SUPPORT
        // El controlador de NVIDIA abre unos 20 hilos para dibujar; aquí no se dibuja nada.
        | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
    D3D11CreateDevice(
        a,
        D3D_DRIVER_TYPE_UNKNOWN,
        HMODULE::default(),
        marcas,
        None,
        D3D11_SDK_VERSION,
        Some(&mut d),
        None,
        Some(&mut c),
    )?;
    let (d, c) = (d.context("sin dispositivo")?, c.context("sin contexto")?);
    let _ = c.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
    Ok((d, c))
}

/// Pasa de RGB a NV12 y ajusta el tamaño, todo dentro de la tarjeta gráfica.
struct Conversor {
    video: ID3D11VideoDevice,
    contexto: ID3D11VideoContext1,
    enumerador: ID3D11VideoProcessorEnumerator,
    procesador: ID3D11VideoProcessor,
    salidas: Vec<(ID3D11Texture2D, ID3D11VideoProcessorOutputView)>,
    turno: usize,
    /// Windows alterna entre muy pocas texturas: su vista se crea una vez y se reutiliza.
    entradas: Vec<(ID3D11Texture2D, ID3D11VideoProcessorInputView)>,
}

impl Conversor {
    unsafe fn nuevo(d: &ID3D11Device, c: &ID3D11DeviceContext, (ancho, alto): (u32, u32), f: Formato, cuantas: usize) -> Result<Self> {
        let video: ID3D11VideoDevice = d.cast()?;
        let contexto: ID3D11VideoContext1 = c.cast()?;
        let ritmo = DXGI_RATIONAL { Numerator: f.fps, Denominator: 1 };
        let enumerador = video.CreateVideoProcessorEnumerator(&D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: ritmo,
            InputWidth: ancho,
            InputHeight: alto,
            OutputFrameRate: ritmo,
            OutputWidth: f.ancho,
            OutputHeight: f.alto,
            Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED,
        })?;
        let procesador = video.CreateVideoProcessor(&enumerador, 0)?;
        contexto.VideoProcessorSetStreamFrameFormat(&procesador, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
        contexto.VideoProcessorSetStreamColorSpace1(&procesador, 0, DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709);
        contexto.VideoProcessorSetOutputColorSpace1(&procesador, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709);

        // Conserva la proporción si la ventana cambió de forma: lo que sobra queda negro.
        let escala = (f.ancho as f64 / ancho as f64).min(f.alto as f64 / alto as f64);
        let (w, h) = ((ancho as f64 * escala).round() as i32, (alto as f64 * escala).round() as i32);
        let (x, y) = ((f.ancho as i32 - w) / 2, (f.alto as i32 - h) / 2);
        let marco = RECT { left: x, top: y, right: x + w, bottom: y + h };
        contexto.VideoProcessorSetStreamDestRect(&procesador, 0, true, Some(&marco));

        let mut salidas = Vec::with_capacity(cuantas);
        for _ in 0..cuantas {
            let t = textura(d, f)?;
            let desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
                ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
                Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 } },
            };
            let mut vista = None;
            video.CreateVideoProcessorOutputView(&t, &enumerador, &desc, Some(&mut vista))?;
            salidas.push((t, vista.context("sin vista de salida")?));
        }
        Ok(Self { video, contexto, enumerador, procesador, salidas, turno: 0, entradas: Vec::new() })
    }

    unsafe fn convertir(&mut self, entrada: &ID3D11Texture2D) -> Result<ID3D11Texture2D> {
        let vista = match self.entradas.iter().find(|(t, _)| t == entrada) {
            Some((_, v)) => v.clone(),
            None => self.vista(entrada)?,
        };
        let (textura, salida) = &self.salidas[self.turno];
        let mut flujo = [D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            pInputSurface: ManuallyDrop::new(Some(vista)),
            ..Default::default()
        }];
        let r = self.contexto.VideoProcessorBlt(&self.procesador, salida, 0, &flujo);
        ManuallyDrop::drop(&mut flujo[0].pInputSurface);
        r?;
        Ok(textura.clone())
    }

    /// Solo se pasa a la siguiente textura cuando esta ya va en camino. Si el codificador se atrasa
    /// se vuelve a llenar la misma, en vez de dar la vuelta y pisar una que todavía está comprimiendo.
    fn enviada(&mut self, t: &ID3D11Texture2D) {
        if self.salidas[self.turno].0 == *t {
            self.turno = (self.turno + 1) % self.salidas.len();
        }
    }

    unsafe fn vista(&mut self, entrada: &ID3D11Texture2D) -> Result<ID3D11VideoProcessorInputView> {
        let desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 } },
        };
        let mut vista = None;
        self.video.CreateVideoProcessorInputView(entrada, &self.enumerador, &desc, Some(&mut vista))?;
        let vista = vista.context("sin vista de entrada")?;
        if self.entradas.len() >= 4 {
            self.entradas.clear();
        }
        self.entradas.push((entrada.clone(), vista.clone()));
        Ok(vista)
    }
}

pub unsafe fn textura(d: &ID3D11Device, f: Formato) -> Result<ID3D11Texture2D> {
    let mut desc = D3D11_TEXTURE2D_DESC {
        Width: f.ancho,
        Height: f.alto,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_NV12,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_VIDEO_ENCODER.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let mut t = None;
    if d.CreateTexture2D(&desc, None, Some(&mut t)).is_err() {
        // Algunos controladores no aceptan las dos marcas juntas.
        desc.BindFlags = D3D11_BIND_RENDER_TARGET.0 as u32;
        d.CreateTexture2D(&desc, None, Some(&mut t))?;
    }
    t.context("sin textura")
}

/// Los codificadores esperan a la tarjeta con pausas cortas que Windows redondea a 15,6 ms: a 120 fps
/// se perderían cuadros. Esto pide pausas de 1 ms, también con Clipazo tapado por el juego.
struct PausasCortas;

impl PausasCortas {
    fn pedir() -> Self {
        let regla = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            StateMask: 0,
        };
        unsafe {
            // Solo existe en Windows 11; en Windows 10 no hace falta.
            let _ = SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &regla as *const _ as *const _, size_of_val(&regla) as u32);
            timeBeginPeriod(1);
        }
        Self
    }
}

impl Drop for PausasCortas {
    fn drop(&mut self) {
        unsafe { timeEndPeriod(1) };
    }
}

/// Espera precisa sin gastar procesador.
struct Reloj(HANDLE);

impl Reloj {
    unsafe fn nuevo() -> Result<Self> {
        Ok(Self(CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?))
    }

    unsafe fn esperar(&self, hasta: i64) {
        // Negativo significa "dentro de", en unidades de 100 ns.
        let falta = ahora() - hasta;
        if falta < 0 && SetWaitableTimer(self.0, &falta, 0, None, None, false).is_ok() {
            WaitForSingleObject(self.0, INFINITE);
        }
    }
}

impl Drop for Reloj {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use windows::Win32::Media::MediaFoundation::{MFStartup, MFSTARTUP_FULL, MF_VERSION};

    #[test]
    fn respeta_la_forma_y_los_limites() {
        assert_eq!(medida(1920, 1080, 1440), (1920, 1080));
        assert_eq!(medida(2560, 1440, 1080), (1920, 1080));
        assert_eq!(medida(3840, 2160, 2160), (3840, 2160));
        assert_eq!(medida(5120, 1440, 2160), (4096, 1152));
        assert_eq!(medida(1080, 1920, 720), (404, 720));
    }

    /// A ritmo real: con la imagen quieta se repite la misma textura, y en juego se alternan.
    /// `cargo test -p clipazo-motor -- --ignored --nocapture`, con `TARJETA=NVIDIA` para una sola.
    #[test]
    #[ignore = "necesita una tarjeta gráfica con codificador H.264"]
    fn cada_tarjeta_aguanta_el_ritmo() {
        use crate::tarjetas::{candidatos, AUTOMATICA};
        iniciar_com();
        let _pausas = PausasCortas::pedir();
        let solo = std::env::var("TARJETA").unwrap_or_default();
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
            let monitor = MonitorFromWindow(HWND::default(), MONITOR_DEFAULTTOPRIMARY);
            for c in candidatos(AUTOMATICA, monitor).unwrap().iter().filter(|c| c.nombre().contains(&solo)) {
                let Ok((d, _)) = crear_dispositivo(&c.tarjeta.adaptador) else { continue };
                for (alto, fps) in [(1080, 60), (1080, 120), (1080, 240), (1440, 144), (2160, 60)] {
                    for quieta in [false, true] {
                        let f = Formato { ancho: alto * 16 / 9, alto, fps, mbps: 30 };
                        let titulo = format!("{} {:?} | {alto}p{fps}", c.nombre(), c.quien);
                        let (tx, rx) = std::sync::mpsc::channel();
                        let v = match Video::abrir(&d, c.quien, f, move |pts, q| drop(tx.send((pts, q))), |e| println!("{e}")) {
                            Ok(v) => v,
                            Err(e) => {
                                println!("{titulo}: no abre ({e:#})");
                                continue;
                            }
                        };
                        let t: Vec<_> = (0..TEXTURAS).map(|_| textura(&d, f).unwrap()).collect();
                        let (reloj, periodo, total) = (Reloj::nuevo().unwrap(), SEGUNDO / fps as i64, fps as i64);
                        let mut uso = crate::uso::Uso::default();
                        uso.medir();
                        let (mut siguiente, mut perdidos) = (ahora(), 0);
                        for n in 0..total {
                            siguiente += periodo;
                            reloj.esperar(siguiente);
                            let cual = if quieta { 0 } else { n as usize % TEXTURAS };
                            perdidos += !v.enviar(Imagen { textura: t[cual].clone(), pts: n * periodo, dura: periodo }) as i64;
                        }
                        drop(v);
                        let salieron: Vec<_> = rx.iter().collect();
                        assert!(salieron.is_sorted_by_key(|(pts, _)| *pts), "{titulo}: cuadros en desorden");
                        assert!(salieron[0].1.clave && salieron[0].1.sps.is_some() && salieron[0].1.pps.is_some(), "{titulo}: sin parámetros");
                        println!("{titulo} {}: {perdidos} perdidos de {total}, salieron {}", if quieta { "quieta" } else { "alterna" }, salieron.len());
                    }
                }
            }
        }
    }
}
