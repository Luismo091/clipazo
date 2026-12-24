//! Motor de Clipazo para Windows.

pub mod aviso;
pub mod banco;
mod captura;
mod codificador;
pub mod editor;
pub mod emoji;
pub mod logos;
pub mod marca;
mod nvidia;
pub mod placa;
pub mod portapapeles;
pub mod servicio;
mod sesion;
mod sonido;
pub mod tarjetas;
pub mod uso;
pub mod ventanas;

pub use captura::Destino;
pub use sesion::{guardar, Guardado, Sesion};

use anyhow::{anyhow, Context, Result};
use clipazo_nucleo::ajustes::Ajustes;
use clipazo_nucleo::detector::Perfil;
use std::path::PathBuf;
use windows::Win32::Media::MediaFoundation::{MFStartup, MFSTARTUP_FULL, MF_VERSION};

/// Prepara el hilo actual para grabar.
pub fn preparar() -> Result<()> {
    ventanas::iniciar_com();
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.context("Media Foundation no está disponible en este Windows")
}

fn ruta_ajustes() -> Result<PathBuf> {
    let base = std::env::var_os("APPDATA").context("Windows no informó la carpeta de datos")?;
    Ok(PathBuf::from(base).join("Clipazo").join("clipazo.toml"))
}

/// Se crean la primera vez.
pub fn leer_ajustes() -> Result<Ajustes> {
    let ruta = ruta_ajustes()?;
    match std::fs::read_to_string(&ruta) {
        Ok(t) => Ajustes::leer(&t).map_err(|e| anyhow!("Hay un error en {}:\n{e}", ruta.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let a = Ajustes::default();
            escribir_ajustes(&a)?;
            Ok(a)
        }
        Err(e) => Err(e).with_context(|| format!("no pude leer {}", ruta.display())),
    }
}

/// Aparta unos ajustes que no se pudieron leer, para no perderlos.
pub fn preservar_ajustes() -> Option<PathBuf> {
    let ruta = ruta_ajustes().ok()?;
    let copia = ruta.with_extension("con-error.toml");
    std::fs::copy(&ruta, &copia).ok()?;
    Some(copia)
}

/// Lo que ya se sabe de la voz del jugador. Son cuatro promedios, no una grabación.
pub fn leer_voz() -> Perfil {
    let leer = || serde_json::from_slice(&std::fs::read(ruta_ajustes().ok()?.with_file_name("voz.json")).ok()?).ok();
    leer().unwrap_or_default()
}

pub fn escribir_voz(p: &Perfil) {
    if let (Ok(ruta), Ok(texto)) = (ruta_ajustes(), serde_json::to_vec(p)) {
        let _ = std::fs::write(ruta.with_file_name("voz.json"), texto);
    }
}

pub fn escribir_ajustes(a: &Ajustes) -> Result<()> {
    let ruta = ruta_ajustes()?;
    std::fs::create_dir_all(ruta.parent().context("ruta no válida")?)?;
    // Primero a un archivo aparte: un corte de luz no deja los ajustes a medias.
    let nueva = ruta.with_extension("nuevo");
    std::fs::write(&nueva, a.escribir())?;
    std::fs::rename(&nueva, &ruta)?;
    Ok(())
}

pub fn carpeta(a: &Ajustes) -> PathBuf {
    if a.captura.carpeta.is_empty() {
        ventanas::carpeta_videos().join("Clipazo")
    } else {
        PathBuf::from(&a.captura.carpeta)
    }
}
