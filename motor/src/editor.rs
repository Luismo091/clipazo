//! Ejecuta el plan de edición con ffmpeg, en prioridad baja.

use anyhow::{bail, Context, Result};
use clipazo_nucleo::ajustes::Edicion;
use clipazo_nucleo::edicion::{argumentos, planear, Entrada, Opciones};
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

/// Se prueban en orden; el último funciona en cualquier Windows.
const CODIFICADORES: &[&[&str]] = &[
    &["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "vbr", "-cq", "21", "-b:v", "0"],
    &["-c:v", "h264_amf", "-quality", "quality", "-b:v", "16M"],
    &["-c:v", "h264_qsv", "-global_quality", "21"],
    &["-c:v", "h264_mf", "-b:v", "16M"],
];

pub fn editar(clip: &Path, a: &Edicion) -> Result<PathBuf> {
    let texto = std::fs::read_to_string(clip.with_extension("json")).context("este clip no tiene su ficha .json")?;
    let ficha: Value = serde_json::from_str(&texto)?;
    let numero = |c: &str| ficha[c].as_f64().with_context(|| format!("a la ficha le falta «{c}»"));
    let momentos: Vec<(f64, f64)> = ficha["momentos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| Some((m["t"].as_f64()?, m["fuerza"].as_f64()?)))
        .collect();

    let o = Opciones {
        formato: a.formato,
        camara_lenta: a.camara_lenta,
        acercar: a.acercar,
        bajar_juego: a.bajar_juego,
        intensidad: a.intensidad.clamp(0.0, 1.0),
    };
    let plan = planear(numero("segundos")?, &momentos, &o);
    let e = Entrada {
        archivo: clip.to_str().context("la ruta tiene caracteres que ffmpeg no entiende")?,
        ancho: numero("ancho")? as u32,
        alto: numero("alto")? as u32,
        fps: numero("fps")? as u32,
        pistas: 3,
    };
    let nombre = clip.file_stem().and_then(|n| n.to_str()).context("clip sin nombre")?;
    let salida = clip.with_file_name(format!("{nombre} edit.mp4"));
    // Se escribe aparte: un edit a medias nunca queda con el nombre final.
    let parcial = clip.with_file_name(format!("{nombre} edit.parcial.mp4"));

    let mut errores = String::new();
    for c in CODIFICADORES {
        let args = argumentos(&plan, &e, &o, parcial.to_str().context("ruta no válida")?, c);
        let r = Command::new("ffmpeg")
            .args(&args)
            .creation_flags(BELOW_NORMAL_PRIORITY_CLASS.0 | CREATE_NO_WINDOW.0)
            .output()
            .context("no encontré ffmpeg; instálalo para crear edits")?;
        if r.status.success() {
            std::fs::rename(&parcial, &salida)?;
            return Ok(salida);
        }
        errores = String::from_utf8_lossy(&r.stderr).trim().to_string();
    }
    let _ = std::fs::remove_file(&parcial);
    bail!("ffmpeg no pudo crear el edit: {errores}")
}
