//! Reloj, ventanas y carpetas de Windows.

use clipazo_nucleo::SEGUNDO;
use std::path::PathBuf;
use std::sync::OnceLock;
use windows::core::{h, w, BOOL, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplaySettingsW, DEVMODEW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, ENUM_CURRENT_SETTINGS,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, COINIT_MULTITHREADED};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_SZ,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{FOLDERID_Videos, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
};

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

/// Ventana activa y la ruta de su programa. No abre ni lee la memoria del juego.
pub fn al_frente() -> Option<(HWND, String)> {
    let v = unsafe { GetForegroundWindow() };
    Some((v, programa(v)?))
}

/// Si esa ventana, u otra del mismo programa, es la que el jugador está usando.
pub fn esta_al_frente(ventana: HWND) -> bool {
    let (mut a, mut b) = (0, 0);
    unsafe {
        GetWindowThreadProcessId(ventana, Some(&mut a));
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut b));
    }
    a != 0 && a == b
}

fn programa(v: HWND) -> Option<String> {
    unsafe {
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
        Some(String::from_utf16_lossy(&nombre[..n as usize]))
    }
}

/// Un juego ocupa bastante pantalla; una ventanita de carga no.
pub fn es_grande(v: HWND) -> bool {
    let mut r = RECT::default();
    unsafe { GetClientRect(v, &mut r) }.is_ok() && r.right >= 640 && r.bottom >= 480
}

/// Los programas que ahora mismo tienen una ventana abierta: (ruta, título).
pub fn abiertos() -> Vec<(String, String)> {
    unsafe extern "system" fn cada(v: HWND, lista: LPARAM) -> BOOL {
        let lista = &mut *(lista.0 as *mut Vec<(String, String)>);
        let mut oculta = 0u32;
        let _ = DwmGetWindowAttribute(v, DWMWA_CLOAKED, &mut oculta as *mut _ as *mut _, 4);
        let mut titulo = [0u16; 256];
        let n = GetWindowTextW(v, &mut titulo) as usize;
        if n > 0 && oculta == 0 && IsWindowVisible(v).as_bool() && es_grande(v) {
            if let Some(ruta) = programa(v).filter(|r| !lista.iter().any(|(otra, _)| otra == r)) {
                lista.push((ruta, String::from_utf16_lossy(&titulo[..n])));
            }
        }
        true.into()
    }
    let mut lista = Vec::new();
    let _ = unsafe { EnumWindows(Some(cada), LPARAM(&mut lista as *mut _ as isize)) };
    lista
}

/// Windows anota los programas que reconoce como juegos para su Modo de juego. Solo se lee.
pub fn juegos_de_windows() -> Vec<String> {
    let mut lista = Vec::new();
    unsafe {
        let mut raiz = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("System\\GameConfigStore\\Children"), None, KEY_READ, &mut raiz).is_err() {
            return lista;
        }
        for i in 0.. {
            let (mut nombre, mut n) = ([0u16; 256], 256u32);
            if RegEnumKeyExW(raiz, i, Some(PWSTR(nombre.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let mut texto = [0u16; 1024];
            let mut bytes = size_of_val(&texto) as u32;
            let leyo = RegGetValueW(
                raiz,
                PCWSTR(nombre.as_ptr()),
                w!("MatchedExeFullPath"),
                RRF_RT_REG_SZ,
                None,
                Some(texto.as_mut_ptr() as *mut _),
                Some(&mut bytes),
            );
            if leyo.is_ok() {
                let n = (bytes as usize / 2).saturating_sub(1).min(texto.len());
                lista.push(String::from_utf16_lossy(&texto[..n]));
            }
        }
        let _ = RegCloseKey(raiz);
    }
    lista
}

pub fn windows_dice_juego(ruta: &str) -> bool {
    juegos_de_windows().iter().any(|j| j.eq_ignore_ascii_case(ruta))
}

/// El nombre que el programa declara en sus propiedades.
pub fn titulo_de(ruta: &str) -> Option<String> {
    unsafe {
        let archivo = HSTRING::from(ruta);
        let n = GetFileVersionInfoSizeW(&archivo, None);
        if n == 0 {
            return None;
        }
        let mut datos = vec![0u8; n as usize];
        GetFileVersionInfoW(&archivo, None, n, datos.as_mut_ptr() as *mut _).ok()?;
        let leer = |clave: &HSTRING| {
            let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
            let ok = VerQueryValueW(datos.as_ptr() as *const _, clave, &mut p, &mut n).as_bool();
            (ok && n > 0).then_some((p, n as usize))
        };
        let (idioma, bytes) = leer(h!("\\VarFileInfo\\Translation"))?;
        if bytes < 4 {
            return None;
        }
        let [a, b] = std::ptr::read_unaligned(idioma as *const [u16; 2]);
        ["ProductName", "FileDescription"].iter().find_map(|campo| {
            let (p, n) = leer(&HSTRING::from(format!("\\StringFileInfo\\{a:04x}{b:04x}\\{campo}")))?;
            let texto = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, n));
            let texto = texto.trim_end_matches('\0').trim();
            (!texto.is_empty()).then(|| texto.to_string())
        })
    }
}

/// Alto y ritmo de la mejor pantalla conectada.
pub fn pantalla() -> (u32, u32) {
    let (mut alto, mut hz) = (0, 0);
    for i in 0.. {
        let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(None, i, &mut d, 0) }.as_bool() {
            break;
        }
        let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        let nombre = PCWSTR(d.DeviceName.as_ptr());
        if d.StateFlags.contains(DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) && unsafe { EnumDisplaySettingsW(nombre, ENUM_CURRENT_SETTINGS, &mut m) }.as_bool() {
            (alto, hz) = (alto.max(m.dmPelsHeight), hz.max(m.dmDisplayFrequency));
        }
    }
    (alto, hz)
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
