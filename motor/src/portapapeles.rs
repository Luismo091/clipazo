//! Copia un archivo como lo hace el Explorador, para pegarlo en un chat.

use anyhow::{Context, Result};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT};
use windows::Win32::System::Ole::CF_HDROP;
use windows::Win32::UI::Shell::DROPFILES;

/// `ventana` queda como dueña del portapapeles; Windows la exige para aceptar datos.
pub fn copiar_archivo(ruta: &Path, ventana: isize) -> Result<()> {
    // La lista de archivos termina con dos ceros.
    let texto: Vec<u16> = ruta.as_os_str().encode_wide().chain([0, 0]).collect();
    let cabeza = size_of::<DROPFILES>();
    unsafe {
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

        if let Err(e) = OpenClipboard(Some(HWND(ventana as *mut _))) {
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
    }
    Ok(())
}
