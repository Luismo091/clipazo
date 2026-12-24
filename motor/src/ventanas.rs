//! Reloj, ventanas y carpetas de Windows.

use clipazo_nucleo::SEGUNDO;
use std::path::PathBuf;
use std::sync::OnceLock;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// Permite pasar un objeto COM a otro hilo. Solo se usa con objetos de D3D11
/// (con protección multihilo activa) y de Media Foundation, que lo admiten.
pub struct Movil<T>(T);

unsafe impl<T> Send for Movil<T> {}

impl<T> Movil<T> {
    pub fn nuevo(t: T) -> Self {
        Self(t)
    }

    pub fn abrir(self) -> T {
        self.0
    }
}

pub fn iniciar_com() {
    // Si el hilo ya estaba iniciado no pasa nada.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

/// Reloj común de video y audio, en unidades de 100 ns.
pub fn ahora() -> i64 {
    static FRECUENCIA: OnceLock<i64> = OnceLock::new();
    let f = *FRECUENCIA.get_or_init(|| {
        let mut f = 0;
        let _ = unsafe { QueryPerformanceFrequency(&mut f) };
        f.max(1)
    });
    let mut t = 0;
    let _ = unsafe { QueryPerformanceCounter(&mut t) };
    (t as i128 * SEGUNDO as i128 / f as i128) as i64
}

/// Ventana activa y nombre de su ejecutable. No abre ni lee la memoria del juego.
pub fn al_frente() -> Option<(HWND, String)> {
    unsafe {
        let v = GetForegroundWindow();
        if v.is_invalid() {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(v, Some(&mut pid));
        let proceso = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut nombre = [0u16; 1024];
        let mut n = nombre.len() as u32;
        let r = QueryFullProcessImageNameW(proceso, PROCESS_NAME_WIN32, PWSTR(nombre.as_mut_ptr()), &mut n);
        let _ = CloseHandle(proceso);
        r.ok()?;
        let ruta = String::from_utf16_lossy(&nombre[..n as usize]);
        Some((v, ruta.rsplit('\\').next()?.to_string()))
    }
}

pub fn fecha() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

pub fn carpeta_videos() -> PathBuf {
    unsafe {
        match SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None) {
            Ok(p) => {
                let ruta = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                PathBuf::from(ruta)
            }
            Err(_) => PathBuf::from("."),
        }
    }
}
