//! Captura con la API de Windows (Windows.Graphics.Capture).
//!
//! No se engancha al juego ni toca su proceso: lee la misma imagen que Windows ya compone.
//! La imagen nunca sale de la tarjeta gráfica hasta estar comprimida.

use crate::codificador::{Formato, Video};
use crate::sesion::Cintas;
use crate::ventanas::{ahora, iniciar_com};
use anyhow::{anyhow, bail, Context, Result};
use clipazo_nucleo::ajustes::Captura as Ajustes;
use clipazo_nucleo::SEGUNDO;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{factory, Interface, PCWSTR};
use windows::Foundation::TimeSpan;
use windows::Graphics::Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HMODULE, HWND, LUID, RECT};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_YCBCR_STUDIO_G22_LEFT_P709, DXGI_FORMAT_NV12, DXGI_RATIONAL,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIDevice, IDXGIFactory1};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY};
use windows::Win32::Media::MediaFoundation::{IMF2DBuffer, IMFSample, MFCreateDXGISurfaceBuffer, MFCreateSample};
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::Threading::{
    CreateWaitableTimerExW, GetCurrentProcess, GetCurrentThread, ProcessPowerThrottling, SetProcessInformation, SetThreadPriority,
    SetWaitableTimer, WaitForSingleObject, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, INFINITE, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE, THREAD_PRIORITY_HIGHEST, TIMER_ALL_ACCESS,
};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;

/// Imágenes en juego a la vez entre el conversor y el codificador.
const TEXTURAS: usize = 10;

#[derive(Clone, Copy)]
pub enum Destino {
    /// Identificador de la ventana del juego.
    Ventana(isize),
    Pantalla,
}

/// Graba hasta que `parar` sea verdadero. Bloquea el hilo.
pub fn grabar(destino: Destino, a: &Ajustes, parar: &AtomicBool, cintas: Arc<Mutex<Cintas>>) -> Result<()> {
    iniciar_com();
    let _pausas = PausasCortas::pedir();
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let ventana = match destino {
            Destino::Ventana(v) => HWND(v as *mut _),
            Destino::Pantalla => HWND::default(),
        };
        let cercano = if let Destino::Ventana(_) = destino { MONITOR_DEFAULTTONEAREST } else { MONITOR_DEFAULTTOPRIMARY };
        let monitor = MonitorFromWindow(ventana, cercano);
        let (adaptador, luid) = adaptador_de(monitor)?;
        let (dispositivo, contexto) = crear_dispositivo(&adaptador)?;

        let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let origen: GraphicsCaptureItem = match destino {
            Destino::Ventana(_) => interop.CreateForWindow(ventana),
            Destino::Pantalla => interop.CreateForMonitor(monitor),
        }
        .context("Windows no dejó capturar esta ventana")?;
        let mut tamano = origen.Size()?;
        if tamano.Width < 64 || tamano.Height < 64 {
            bail!("la ventana está minimizada");
        }

        let abrir = |f: Formato| {
            let recibe = cintas.clone();
            let avisa = cintas.clone();
            Video::abrir(
            &dispositivo,
            luid,
            f,
            move |pts, cuadro| {
                let mut c = recibe.lock().unwrap();
                if let Some(s) = cuadro.sps {
                    c.sps = s;
                }
                if let Some(p) = cuadro.pps {
                    c.pps = p;
                }
                c.video.meter(&cuadro.datos, pts, cuadro.clave);
            },
            move |e| avisa.lock().unwrap().fallo = Some(e),
            )
        };
        // Si la tarjeta no puede con lo pedido, se baja un escalón en lugar de no grabar.
        let pedido = medida(tamano.Width as u32, tamano.Height as u32, a.alto);
        let menor = medida(tamano.Width as u32, tamano.Height as u32, a.alto.min(1080));
        let escalones = [(pedido, a.fps), (pedido, a.fps.min(120)), (menor, a.fps.min(120)), (menor, a.fps.min(60))];
        let mut abierto = Err(anyhow!("sin formatos"));
        for (i, &((ancho, alto), fps)) in escalones.iter().enumerate() {
            if i > 0 && escalones[i - 1] == escalones[i] {
                continue;
            }
            let f = Formato { ancho, alto, fps, mbps: a.mbps };
            abierto = abrir(f).map(|c| (c, f));
            if abierto.is_ok() {
                break;
            }
        }
        let (codificador, f) = abierto?;
        {
            let mut c = cintas.lock().unwrap();
            (c.ancho, c.alto, c.fps) = (f.ancho, f.alto, f.fps);
            c.codificador = codificador.nombre.clone();
            if (f.alto, f.fps) != (pedido.1, a.fps) {
                c.nota = Some(format!("Tu tarjeta gráfica no pudo con {}p a {} fps. Estoy grabando a {}p y {} fps", pedido.1, a.fps, f.alto, f.fps));
            }
        }

        let dxgi: IDXGIDevice = dispositivo.cast()?;
        let winrt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi)?.cast()?;
        let formato = DirectXPixelFormat::B8G8R8A8UIntNormalized;
        let cuadros = Direct3D11CaptureFramePool::CreateFreeThreaded(&winrt, formato, 2, tamano)?;
        let sesion = cuadros.CreateCaptureSession(&origen)?;
        // Estas opciones dependen de la versión de Windows.
        let _ = sesion.SetIsBorderRequired(false);
        let _ = sesion.SetIsCursorCaptureEnabled(matches!(destino, Destino::Pantalla));
        let periodo = SEGUNDO / f.fps as i64;
        let _ = sesion.SetMinUpdateInterval(TimeSpan { Duration: periodo / 2 });
        sesion.StartCapture()?;

        let mut conversor = Conversor::nuevo(&dispositivo, &contexto, (tamano.Width as u32, tamano.Height as u32), f)?;
        let reloj = Reloj::nuevo()?;
        let mut ultima: Option<ID3D11Texture2D> = None;
        let mut siguiente = ahora() + periodo;
        while !parar.load(Ordering::Relaxed) {
            reloj.esperar(siguiente);
            let pts = siguiente;
            siguiente += periodo;
            // Tras una pausa larga del sistema se retoma, en vez de disparar cuadros atrasados.
            if ahora() - siguiente > 4 * periodo {
                siguiente = ahora() + periodo;
            }

            // Si llegaron varios cuadros solo interesa el más nuevo.
            let mut nuevo = None;
            while let Ok(c) = cuadros.TryGetNextFrame() {
                nuevo = Some(c);
            }
            if let Some(c) = nuevo {
                let t = c.ContentSize()?;
                if t != tamano && t.Width >= 64 && t.Height >= 64 {
                    tamano = t;
                    drop(c);
                    cuadros.Recreate(&winrt, formato, 2, tamano)?;
                    conversor = Conversor::nuevo(&dispositivo, &contexto, (t.Width as u32, t.Height as u32), f)?;
                } else {
                    let acceso: IDirect3DDxgiInterfaceAccess = c.Surface()?.cast()?;
                    let textura: ID3D11Texture2D = acceso.GetInterface()?;
                    ultima = Some(conversor.convertir(&textura)?);
                }
            }
            if let Some(t) = &ultima {
                let entro = codificador.enviar(muestra(t, pts, periodo)?);
                let mut c = cintas.lock().unwrap();
                c.cuadros += 1;
                c.perdidos += !entro as u64;
                if c.nota.is_none() && c.cuadros > f.fps as u64 * 10 && c.perdidos * 12 > c.cuadros {
                    c.nota = Some(format!("Tu tarjeta gráfica no alcanza a grabar {}p a {} fps. Baja los FPS o la resolución en Ajustes", f.alto, f.fps));
                }
                if c.fallo.is_some() {
                    break;
                }
            }
        }
        let _ = sesion.Close();
        let _ = cuadros.Close();
    }
    Ok(())
}

/// Nunca agranda la imagen. H.264 en la tarjeta gráfica llega a 4096 de ancho.
fn medida(ancho: u32, alto: u32, maximo: u32) -> (u32, u32) {
    let h = alto.min(maximo).min(4096 * alto / ancho);
    ((ancho * h / alto) & !1, h & !1)
}

/// La tarjeta que dibuja ese monitor: así la imagen no tiene que cruzar entre tarjetas.
unsafe fn adaptador_de(monitor: HMONITOR) -> Result<(IDXGIAdapter1, LUID)> {
    let fabrica: IDXGIFactory1 = CreateDXGIFactory1()?;
    for i in 0.. {
        let Ok(a) = fabrica.EnumAdapters1(i) else { break };
        for j in 0.. {
            let Ok(s) = a.EnumOutputs(j) else { break };
            if s.GetDesc()?.Monitor == monitor {
                let luid = a.GetDesc1()?.AdapterLuid;
                return Ok((a, luid));
            }
        }
    }
    bail!("no encontré la tarjeta gráfica de esta pantalla")
}

unsafe fn crear_dispositivo(a: &IDXGIAdapter1) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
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

unsafe fn muestra(t: &ID3D11Texture2D, pts: i64, dura: i64) -> Result<IMFSample> {
    let b = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, t, 0, false)?;
    b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
    let m = MFCreateSample()?;
    m.AddBuffer(&b)?;
    m.SetSampleTime(pts)?;
    m.SetSampleDuration(dura)?;
    Ok(m)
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
    unsafe fn nuevo(d: &ID3D11Device, c: &ID3D11DeviceContext, (ancho, alto): (u32, u32), f: Formato) -> Result<Self> {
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

        let mut salidas = Vec::with_capacity(TEXTURAS);
        for _ in 0..TEXTURAS {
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
        self.turno = (self.turno + 1) % self.salidas.len();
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

unsafe fn textura(d: &ID3D11Device, f: Formato) -> Result<ID3D11Texture2D> {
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

    /// Codifica un segundo de cada formato con la tarjeta real: `cargo test -p clipazo-motor -- --ignored --nocapture`.
    #[test]
    #[ignore = "necesita una tarjeta gráfica con codificador H.264"]
    fn la_tarjeta_admite_los_formatos_de_los_ajustes() {
        iniciar_com();
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
            let monitor = MonitorFromWindow(HWND::default(), MONITOR_DEFAULTTOPRIMARY);
            let (adaptador, luid) = adaptador_de(monitor).unwrap();
            let (d, _) = crear_dispositivo(&adaptador).unwrap();
            for (ancho, alto, fps) in [(1280, 720, 60), (1920, 1080, 120), (1920, 1080, 165), (1920, 1080, 240), (2560, 1440, 144), (2560, 1440, 240), (3840, 2160, 60), (3840, 2160, 120)] {
                let f = Formato { ancho, alto, fps, mbps: 40 };
                let (tx, rx) = std::sync::mpsc::channel();
                let fallo = tx.clone();
                let v = Video::abrir(&d, luid, f, move |_, c| drop(tx.send(Ok(c.datos.len()))), move |e| drop(fallo.send(Err(e))));
                let v = match v {
                    Ok(v) => v,
                    Err(e) => {
                        println!("{ancho}x{alto} a {fps}: no lo acepta ({e:#})");
                        continue;
                    }
                };
                let inicio = std::time::Instant::now();
                let t: Vec<_> = (0..TEXTURAS).map(|_| textura(&d, f).unwrap()).collect();
                let periodo = SEGUNDO / fps as i64;
                let mut entraron = 0;
                while entraron < fps as i64 {
                    if v.enviar(muestra(&t[entraron as usize % TEXTURAS], entraron * periodo, periodo).unwrap()) {
                        entraron += 1;
                    } else {
                        std::thread::sleep(std::time::Duration::from_micros(300));
                    }
                }
                drop(v);
                let salidas: Vec<_> = rx.iter().collect();
                let error = salidas.iter().find_map(|s| s.as_ref().err());
                println!("{ancho}x{alto} a {fps}: {} cuadros en {} ms {}", salidas.len(), inicio.elapsed().as_millis(), error.cloned().unwrap_or_default());
            }
        }
    }

    /// A ritmo real: con la imagen quieta se repite la misma textura, y en juego se alternan.
    #[test]
    #[ignore = "necesita una tarjeta gráfica con codificador H.264"]
    fn cada_tarjeta_aguanta_el_ritmo() {
        iniciar_com();
        let _pausas = PausasCortas::pedir();
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
            let fabrica: IDXGIFactory1 = CreateDXGIFactory1().unwrap();
            let solo = std::env::var("TARJETA").unwrap_or_default();
            for a in (0..).map_while(|i| fabrica.EnumAdapters1(i).ok()) {
                let desc = a.GetDesc1().unwrap();
                let nombre = String::from_utf16_lossy(&desc.Description);
                if !nombre.contains(&solo) {
                    continue;
                }
                let salidas = (0..).map_while(|i| a.EnumOutputs(i).ok()).count();
                println!("{}: {salidas} pantallas", nombre.trim_end_matches('\0'));
                let Ok((d, _)) = crear_dispositivo(&a) else { continue };
                for (alto, fps) in [(1080, 60), (1080, 120), (1080, 240), (1440, 144)] {
                    for quieta in [false, true] {
                        let f = Formato { ancho: alto * 16 / 9, alto, fps, mbps: 30 };
                        let v = match Video::abrir(&d, desc.AdapterLuid, f, |_, _| {}, |e| println!("{e}")) {
                            Ok(v) => v,
                            Err(e) => {
                                println!("{} | {alto}p{fps}: no abre ({e:#})", nombre.trim_end_matches('\0'));
                                continue;
                            }
                        };
                        let t: Vec<_> = (0..TEXTURAS).map(|_| textura(&d, f).unwrap()).collect();
                        let (reloj, periodo, total) = (Reloj::nuevo().unwrap(), SEGUNDO / fps as i64, fps as i64 * 2);
                        let (mut siguiente, mut perdidos) = (ahora(), 0);
                        for n in 0..total {
                            siguiente += periodo;
                            reloj.esperar(siguiente);
                            let cual = if quieta { 0 } else { n as usize % TEXTURAS };
                            perdidos += !v.enviar(muestra(&t[cual], siguiente, periodo).unwrap()) as i64;
                        }
                        println!("{} | {} | {alto}p{fps} {}: {perdidos} perdidos de {total}", nombre.trim_end_matches('\0'), v.nombre, if quieta { "quieta" } else { "alterna" });
                    }
                }
            }
        }
    }
}
