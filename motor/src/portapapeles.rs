//! Copia un archivo como lo hace el Explorador, para pegarlo en un chat.

use anyhow::{Context, Result};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::core::w;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT};
use windows::Win32::System::Ole::CF_HDROP;
use windows::Win32::UI::Shell::DROPFILES;
use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE};

/// Windows exige que una ventana sea dueña del portapapeles: se usa una invisible.
pub fn copiar_archivo(ruta: &Path) -> Result<()> {
    unsafe {
        let v = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None)?;
        let r = copiar(ruta, v);
        let _ = DestroyWindow(v);
        r
    }
}

unsafe fn copiar(ruta: &Path, ventana: HWND) -> Result<()> {
    // La lista de archivos termina con dos ceros.
    let texto: Vec<u16> = ruta.as_os_str().encode_wide().chain([0, 0]).collect();
    let cabeza = size_of::<DROPFILES>();
    let m = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, cabeza + texto.len() * 2)?;
    let p = GlobalLock(m) as *mut u8;
    if p.is_null() {
        let _ = GlobalFree(Some(m));
        anyhow::bail!("sin memoria para copiar");
    }
    let datos = DROPFILES { pFiles: cabeza as u32, fWide: true.into(), ..Default::default() };
    std::ptr::write_unaligned(p as *mut DROPFILES, datos);
    std::ptr::copy_nonoverlapping(texto.as_ptr() as *const u8, p.add(cabeza), texto.len() * 2);
    let _ = GlobalUnlock(m);

    // Otro programa puede tenerlo abierto un instante.
    let mut abierto = OpenClipboard(Some(ventana));
    for _ in 0..10 {
        if abierto.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(30));
        abierto = OpenClipboard(Some(ventana));
    }
    if let Err(e) = abierto {
        let _ = GlobalFree(Some(m));
        return Err(e).context("otro programa está usando el portapapeles");
    }
    let _ = EmptyClipboard();
    let r = SetClipboardData(CF_HDROP.0 as u32, Some(HANDLE(m.0)));
    let _ = CloseClipboard();
    if r.is_err() {
        // Si Windows lo aceptó, la memoria ya es suya.
        let _ = GlobalFree(Some(m));
    }
    r?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use windows::Win32::System::DataExchange::GetClipboardData;
    use windows::Win32::System::StationsAndDesktops::*;
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};

    /// Cada estación de Windows tiene su propio portapapeles: el tuyo no se toca.
    #[test]
    #[ignore = "necesita Windows con sesión"]
    fn queda_como_archivo_para_pegar() {
        const TODO: u32 = 0x1000_0000;
        unsafe {
            let propia = CreateWindowStationW(None, 0, TODO, None).unwrap();
            let antes = GetProcessWindowStation().unwrap();
            SetProcessWindowStation(propia).unwrap();
            let r = std::thread::spawn(|| {
                let mesa = CreateDesktopW(w!("prueba"), None, None, DESKTOP_CONTROL_FLAGS(0), TODO, None).unwrap();
                SetThreadDesktop(mesa).unwrap();
                let ruta = Path::new("C:\\Videos\\Clipazo\\Acción ñ.mp4");
                copiar_archivo(ruta).unwrap();
                OpenClipboard(None).unwrap();
                let d = GetClipboardData(CF_HDROP.0 as u32).unwrap();
                let mut leido = [0u16; 260];
                let n = DragQueryFileW(HDROP(d.0), 0, Some(&mut leido)) as usize;
                CloseClipboard().unwrap();
                assert_eq!(String::from_utf16_lossy(&leido[..n]), ruta.to_str().unwrap());
            })
            .join();
            SetProcessWindowStation(antes).unwrap();
            r.unwrap();
        }
    }
}
