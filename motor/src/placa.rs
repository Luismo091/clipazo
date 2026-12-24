//! Muestra la placa sobre el juego: una ventana normal de Windows que no toca al juego.
//!
//! No existe hasta que hay algo que decir y se destruye al terminar. No recibe clics ni teclas,
//! no se queda con el foco y no aparece en los clips, que capturan solo la ventana del juego.

use crate::logos;
use crate::ventanas;
use anyhow::{Context, Result};
use clipazo_nucleo::ajustes::Lugar;
use clipazo_nucleo::placa::{descanso, pose, Contenido, Mascara, Placa, Signo, ENTRA};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Once;
use std::time::Instant;
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone)]
pub struct Noticia {
    pub titulo: String,
    pub detalle: String,
    pub juego: String,
    pub acento: [u8; 3],
    pub signo: Signo,
}

/// Solo la última noticia sigue en pantalla.
static TURNO: AtomicU32 = AtomicU32::new(0);
static VISIBLES: AtomicU32 = AtomicU32::new(0);

/// Aparece en otro hilo: quien guarda el clip no espera a nadie.
pub fn mostrar(n: Noticia, lugar: Lugar, sobre: Option<isize>) {
    let turno = TURNO.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        // Si ya había una, esta la reemplaza en su sitio sin volver a entrar.
        let seguida = VISIBLES.fetch_add(1, Ordering::SeqCst) > 0;
        if let Err(e) = unsafe { presentar(&n, lugar, sobre, turno, seguida) } {
            eprintln!("No se pudo mostrar el aviso: {e:#}");
        }
        VISIBLES.fetch_sub(1, Ordering::SeqCst);
    });
}

/// Arma la imagen sin mostrarla.
pub fn componer(n: &Noticia, escala: f32) -> Placa {
    letras();
    let logo = logos::leer(&n.juego);
    let c = Contenido {
        titulo: unsafe { texto(&n.titulo, 18.0 * escala, true) }.unwrap_or_default(),
        detalle: unsafe { texto(&n.detalle, 14.5 * escala, false) }.unwrap_or_default(),
        logo: logo.as_ref().map(|l| (l.rgba.as_slice(), l.lado)),
        acento: n.acento,
        juego: logo.as_ref().and_then(|l| l.color).unwrap_or(n.acento),
        signo: n.signo,
    };
    Placa::nueva(&c, escala)
}

unsafe fn presentar(n: &Noticia, lugar: Lugar, sobre: Option<isize>, turno: u32, seguida: bool) -> Result<()> {
    let marco = marco(sobre);
    let alto = (marco.bottom - marco.top) as f32;
    let escala = (alto / 1080.0).clamp(0.8, 3.0);
    let placa = componer(n, escala);
    let (ancho, m) = (placa.ancho as i32, placa.margen as i32);
    let orilla = (24.0 * escala) as i32;
    let x = match lugar {
        Lugar::Izquierda => marco.left + orilla - m,
        Lugar::Centro => (marco.left + marco.right - ancho) / 2,
        Lugar::Derecha => marco.right - orilla - ancho + m,
    };
    // Debajo del marcador, para no tapar el tiempo de la ronda.
    let y = marco.top + (alto * 0.105) as i32 - m;

    static CLASE: Once = Once::new();
    let modulo = GetModuleHandleW(None)?;
    CLASE.call_once(|| {
        unsafe extern "system" fn nada(v: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
            DefWindowProcW(v, m, a, b)
        }
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(nada), hInstance: modulo.into(), lpszClassName: w!("ClipazoAviso"), ..Default::default() });
    });
    let v = CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        w!("ClipazoAviso"),
        w!("Clipazo"),
        WS_POPUP,
        x,
        y,
        ancho,
        placa.alto as i32,
        None,
        None,
        Some(modulo.into()),
        None,
    )?;
    let r = animar(v, &placa, (x, y), 20.0 * escala, turno, seguida);
    let _ = DestroyWindow(v);
    r
}

unsafe fn animar(v: HWND, placa: &Placa, (x, y): (i32, i32), recorrido: f32, turno: u32, seguida: bool) -> Result<()> {
    let lienzo = Lienzo::nuevo(placa.ancho, placa.alto)?;
    let reloj = Instant::now();
    // La que reemplaza a otra ya está en su sitio: solo vuelve a dibujar el visto.
    let salto = if seguida { 90.0 } else { 0.0 };
    let mut mostrada = false;
    while TURNO.load(Ordering::SeqCst) == turno {
        let ms = reloj.elapsed().as_secs_f32() * 1000.0 + salto;
        let Some((mut opaca, mut sube)) = pose(ms) else { break };
        if seguida && ms < 1000.0 {
            (opaca, sube) = (1.0, 0.0);
        }
        placa.cuadro(ms, lienzo.puntos());
        let mezcla = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (opaca * 255.0) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
        let sitio = POINT { x, y: y + (sube * recorrido).round() as i32 };
        let tamano = SIZE { cx: placa.ancho as i32, cy: placa.alto as i32 };
        UpdateLayeredWindow(v, None, Some(&sitio), Some(&tamano), Some(lienzo.dc), Some(&POINT::default()), COLORREF(0), Some(&mezcla), ULW_ALPHA)?;
        if !mostrada {
            let _ = ShowWindow(v, SW_SHOWNOACTIVATE);
            mostrada = true;
        }
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&m);
        }
        let quieta = descanso(ms);
        if quieta > 0.0 {
            // Duerme de verdad; una noticia nueva la reemplaza en menos de un parpadeo.
            let hasta = Instant::now() + std::time::Duration::from_secs_f32(quieta / 1000.0);
            while Instant::now() < hasta && TURNO.load(Ordering::SeqCst) == turno {
                MsgWaitForMultipleObjects(None, false, 100, QS_ALLINPUT);
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            }
            continue;
        }
        // Ya en su sitio solo corre la luz del borde: 60 cuadros por segundo le sobran.
        if ms > ENTRA && opaca == 1.0 {
            std::thread::sleep(std::time::Duration::from_millis(11));
        }
        // Al ritmo de la pantalla. Si Windows no espera, se frena aquí.
        let antes = Instant::now();
        let _ = DwmFlush();
        if antes.elapsed().as_millis() < 2 {
            std::thread::sleep(std::time::Duration::from_millis(6));
        }
    }
    Ok(())
}

/// Dónde se ve el juego. Sin juego, la pantalla principal.
unsafe fn marco(sobre: Option<isize>) -> RECT {
    let mut r = RECT::default();
    if let Some(v) = sobre.map(|v| HWND(v as *mut c_void)) {
        if GetWindowRect(v, &mut r).is_ok() && r.right - r.left >= 640 {
            return r;
        }
    }
    let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(HWND::default(), MONITOR_DEFAULTTOPRIMARY), &mut i);
    i.rcMonitor
}

/// La misma letra de la interfaz, solo para este programa.
fn letras() {
    static UNA: Once = Once::new();
    UNA.call_once(|| {
        for datos in [&include_bytes!("../recursos/bai-jamjuree-500.ttf")[..], include_bytes!("../recursos/bai-jamjuree-700.ttf")] {
            let mut n = 0u32;
            unsafe { AddFontMemResourceEx(datos.as_ptr() as *const c_void, datos.len() as u32, None, &mut n) };
        }
    });
}

/// Imagen en memoria donde Windows sabe dibujar.
struct Lienzo {
    dc: HDC,
    imagen: HBITMAP,
    antes: HGDIOBJ,
    p: *mut u32,
    n: usize,
}

impl Lienzo {
    unsafe fn nuevo(ancho: usize, alto: usize) -> Result<Self> {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: ancho as i32,
                biHeight: -(alto as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut p = std::ptr::null_mut();
        let imagen = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut p, None, 0) {
            Ok(i) => i,
            Err(e) => {
                let _ = DeleteDC(dc);
                return Err(e).context("sin memoria para el aviso");
            }
        };
        Ok(Self { dc, imagen, antes: SelectObject(dc, imagen.into()), p: p as *mut u32, n: ancho * alto })
    }

    #[allow(clippy::mut_from_ref)]
    unsafe fn puntos(&self) -> &mut [u32] {
        let _ = GdiFlush();
        std::slice::from_raw_parts_mut(self.p, self.n)
    }
}

impl Drop for Lienzo {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.antes);
            let _ = DeleteObject(self.imagen.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// Un texto suelto con la letra fuerte de la interfaz.
pub(crate) fn letrero(t: &str, tamano: f32) -> Mascara {
    letras();
    unsafe { texto(t, tamano, true) }.unwrap_or_default()
}

/// Dibuja el texto cuatro veces más grande y lo reduce: queda más limpio que el suavizado de Windows.
unsafe fn texto(t: &str, tamano: f32, fuerte: bool) -> Result<Mascara> {
    const N: usize = 4;
    if t.is_empty() {
        return Ok(Mascara::default());
    }
    let letra = CreateFontW(
        -((tamano * N as f32).round() as i32),
        0,
        0,
        0,
        if fuerte { 700 } else { 500 },
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_TT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        ANTIALIASED_QUALITY,
        0,
        &HSTRING::from(if fuerte { "Bai Jamjuree" } else { "Bai Jamjuree Medium" }),
    );
    let texto: Vec<u16> = t.encode_utf16().collect();
    let medidor = Lienzo::nuevo(1, 1)?;
    let antes = SelectObject(medidor.dc, letra.into());
    let mut s = SIZE::default();
    let _ = GetTextExtentPoint32W(medidor.dc, &texto, &mut s);
    SelectObject(medidor.dc, antes);

    let (ancho, alto) = ((s.cx as usize).div_ceil(N), (s.cy as usize).div_ceil(N));
    let l = Lienzo::nuevo((ancho * N).max(1), (alto * N).max(1))?;
    let antes = SelectObject(l.dc, letra.into());
    SetTextColor(l.dc, COLORREF(0xFFFFFF));
    SetBkMode(l.dc, TRANSPARENT);
    let _ = TextOutW(l.dc, 0, 0, &texto);
    let p = l.puntos();
    let datos = (0..ancho * alto)
        .map(|i| {
            let (x, y) = (i % ancho * N, i / ancho * N);
            let suma: u32 = (0..N * N).map(|k| p[(y + k / N) * ancho * N + x + k % N] & 255).sum();
            // Claro sobre oscuro se ve más delgado de lo que es.
            ((suma as f32 / (N * N * 255) as f32).powf(0.82) * 255.0) as u8
        })
        .collect();
    SelectObject(l.dc, antes);
    let _ = DeleteObject(letra.into());
    Ok(Mascara { ancho, alto, datos })
}

/// Si el jugador está mirando el juego y no otra ventana.
pub fn a_la_vista(ventana: isize) -> bool {
    ventanas::esta_al_frente(HWND(ventana as *mut c_void))
}
