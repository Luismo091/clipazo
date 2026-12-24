//! El logo de cada juego: el icono del programa instalado en este equipo.
//!
//! Clipazo no trae logos de nadie. Los lee del juego del jugador y los guarda junto a sus ajustes.

use crate::ventanas;
use anyhow::{bail, Context, Result};
use clipazo_nucleo::color::{acento, recortar};
use clipazo_nucleo::juegos::{reconocer, Reglas};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::{BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::System::LibraryLoader::{
    EnumResourceNamesW, FindResourceW, LoadLibraryExW, LoadResource, LockResource, SizeofResource, LOAD_LIBRARY_AS_DATAFILE,
    LOAD_LIBRARY_AS_IMAGE_RESOURCE,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, PrivateExtractIconsW, HICON, ICONINFO, RT_GROUP_ICON};

/// Carpetas que ya no son del juego sino de su tienda.
const TIENDAS: &[&str] = &["common", "epic games", "riot games", "xboxgames", "gog games", "ea games", "program files", "program files (x86)"];
const LADO: usize = 256;

pub struct Logo {
    pub png: Vec<u8>,
    pub rgba: Vec<u8>,
    pub lado: usize,
    pub color: Option<[u8; 3]>,
}

fn archivo(juego: &str) -> Result<PathBuf> {
    // El nombre ya sirve como carpeta de Windows; esto es solo por si llega otra cosa.
    if juego.is_empty() || juego.contains(['/', '\\', ':']) || juego.starts_with('.') {
        bail!("ese juego no tiene un nombre válido");
    }
    Ok(crate::ruta_ajustes()?.with_file_name("juegos").join(format!("{juego}.png")))
}

pub fn leer(juego: &str) -> Option<Logo> {
    let png = std::fs::read(archivo(juego).ok()?).ok()?;
    let mut l = png::Decoder::new(std::io::Cursor::new(&png)).read_info().ok()?;
    let mut rgba = vec![0; l.output_buffer_size()?];
    let i = l.next_frame(&mut rgba).ok()?;
    if i.color_type != png::ColorType::Rgba || i.width != i.height || i.bit_depth != png::BitDepth::Eight {
        return None;
    }
    rgba.truncate(i.buffer_size());
    Some(Logo { color: acento(&rgba), lado: i.width as usize, rgba, png })
}

/// Guarda el logo del programa si todavía no se tiene. Dice si es nuevo.
pub fn aprender(juego: &str, ruta: &str) -> Result<bool> {
    let destino = archivo(juego)?;
    // Java abre cualquier cosa: su icono no es el del juego.
    if destino.exists() || nombre(Path::new(ruta)) == "javaw" {
        return Ok(false);
    }
    let (rgba, lado) = recortar(&unsafe { icono(ruta)? }, LADO).context("el icono está vacío")?;
    std::fs::create_dir_all(destino.parent().context("ruta no válida")?)?;
    std::fs::write(destino, png(&rgba, lado, lado)?)?;
    Ok(true)
}

pub(crate) fn png(rgba: &[u8], ancho: usize, alto: usize) -> Result<Vec<u8>> {
    let mut png = Vec::new();
    let mut c = png::Encoder::new(&mut png, ancho as u32, alto as u32);
    c.set_color(png::ColorType::Rgba);
    c.set_depth(png::BitDepth::Eight);
    c.write_header()?.write_image_data(rgba)?;
    Ok(png)
}

/// Busca los logos que faltan entre los juegos que Windows ya conoce en este equipo.
pub fn buscar(faltan: &[String]) {
    if faltan.is_empty() {
        return;
    }
    ventanas::iniciar_com();
    let reglas = Reglas { agregados: &[], ignorados: &[], detectar: true };
    for ruta in ventanas::juegos_de_windows() {
        let Some(p) = reconocer(&ruta, &reglas, || true, || ventanas::titulo_de(&ruta)) else { continue };
        if faltan.contains(&p.nombre) && std::path::Path::new(&ruta).exists() {
            let _ = aprender(&p.nombre, &ruta);
        }
    }
}

/// El icono más grande del juego, en RGBA. Los motores suelen dejar uno diminuto en el programa que
/// corre y el bueno en el lanzador, unas carpetas más arriba.
unsafe fn icono(ruta: &str) -> Result<Vec<u8>> {
    let ruta = Path::new(ruta);
    let propio = nombre(ruta);
    let mut mejor = (mayor(ruta), ruta.to_path_buf());
    // Riot deja el icono bueno de cada juego junto a sus datos de instalación.
    if let Some(ico) = de_riot(ruta).filter(|_| mejor.0 < 256) {
        mejor = (256, ico);
    }
    for carpeta in ruta.ancestors().skip(1).take(5) {
        if mejor.0 >= 128 || TIENDAS.contains(&nombre(carpeta).as_str()) {
            break;
        }
        for e in std::fs::read_dir(carpeta).into_iter().flatten().flatten().take(400) {
            let otro = e.path();
            let es_exe = otro.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe"));
            // El lanzador se llama como el juego: VALORANT.exe y VALORANT-Win64-Shipping.exe.
            if es_exe && nombre(&otro).len() >= 3 && propio.starts_with(&nombre(&otro)) {
                mejor = mejor.max((mayor(&otro), otro));
            }
        }
    }
    let (lado, archivo) = mejor;
    if lado == 0 {
        bail!("el programa no trae icono");
    }
    let mut texto = [0u16; 260];
    let largo: Vec<u16> = archivo.as_os_str().encode_wide().collect();
    texto.get_mut(..largo.len()).filter(|_| largo.len() < 260).context("ruta demasiado larga")?.copy_from_slice(&largo);
    let mut i = [HICON::default()];
    if PrivateExtractIconsW(&texto, 0, LADO as i32, LADO as i32, Some(&mut i), None, 0) != 1 || i[0].is_invalid() {
        bail!("no pude abrir el icono");
    }
    let mut partes = ICONINFO::default();
    let r = GetIconInfo(i[0], &mut partes).map_err(Into::into).and_then(|_| puntos(partes.hbmColor));
    for b in [partes.hbmColor, partes.hbmMask] {
        let _ = DeleteObject(b.into());
    }
    let _ = DestroyIcon(i[0]);
    r
}

/// `C:\\Riot Games\\VALORANT\\live\\…` guarda su icono en `valorant.live.ico`.
fn de_riot(ruta: &Path) -> Option<PathBuf> {
    let texto = ruta.to_string_lossy().to_lowercase();
    let juego = texto.split_once("\\riot games\\")?.1.split('\\').next()?.replace(' ', "_") + ".live";
    let datos = PathBuf::from(std::env::var_os("ProgramData")?).join("Riot Games\\Metadata");
    Some(datos.join(&juego).join(juego + ".ico")).filter(|r| r.exists())
}

fn nombre(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()
}

/// El lado del icono más grande que trae un programa. Cero si no trae.
unsafe fn mayor(ruta: &Path) -> u32 {
    unsafe extern "system" fn cada(m: HMODULE, tipo: PCWSTR, nombre: PCWSTR, dato: isize) -> BOOL {
        let r = FindResourceW(Some(m), nombre, tipo);
        if let Ok(g) = LoadResource(Some(m), r) {
            let p = LockResource(g) as *const u8;
            let n = SizeofResource(Some(m), r) as usize;
            if !p.is_null() && n > 6 {
                // Seis bytes de cabecera y catorce por tamaño; el primero es el ancho y 0 significa 256.
                let filas = std::slice::from_raw_parts(p, n)[6..].chunks_exact(14);
                *(dato as *mut u32) = filas.map(|f| if f[0] == 0 { 256 } else { f[0] as u32 }).max().unwrap_or(0);
            }
        }
        // Windows usa el primer grupo como icono del programa.
        false.into()
    }
    let mut lado = 0u32;
    if let Ok(m) = LoadLibraryExW(&HSTRING::from(ruta), None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE) {
        let _ = EnumResourceNamesW(Some(m), RT_GROUP_ICON, Some(cada), &mut lado as *mut _ as isize);
        let _ = FreeLibrary(m);
    }
    lado
}

unsafe fn puntos(b: HBITMAP) -> Result<Vec<u8>> {
    let mut d = BITMAP::default();
    GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut d as *mut _ as *mut _));
    if (d.bmWidth, d.bmHeight, d.bmBitsPixel) != (LADO as i32, LADO as i32, 32) {
        bail!("icono en un formato raro");
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: LADO as i32,
            // Negativo: la primera fila es la de arriba.
            biHeight: -(LADO as i32),
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut p = vec![0u8; LADO * LADO * 4];
    let dc = GetDC(None);
    let filas = GetDIBits(dc, b, 0, LADO as u32, Some(p.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if filas != LADO as i32 {
        bail!("no pude leer el icono");
    }
    // Windows entrega los colores al revés.
    p.chunks_exact_mut(4).for_each(|c| c.swap(0, 2));
    Ok(p)
}
