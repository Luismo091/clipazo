//! Crea edits y exporta clips con ffmpeg, en prioridad baja.

use anyhow::{bail, Context, Result};
use clipazo_nucleo::ajustes::Edicion;
use clipazo_nucleo::biblioteca::{escribir_ficha, leer_ficha, Ficha};
use clipazo_nucleo::edicion::{argumentos, planear, Entrada, Formato, Opciones};
use clipazo_nucleo::exportar::{self, Pedido};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

/// Se prueban en orden; el último funciona en cualquier Windows.
const CALIDAD: &[&[&str]] = &[
    &["-c:v", "h264_nvenc", "-preset", "p5", "-rc", "vbr", "-cq", "21", "-b:v", "0"],
    &["-c:v", "h264_amf", "-quality", "quality", "-b:v", "16M"],
    &["-c:v", "h264_qsv", "-global_quality", "21"],
    &["-c:v", "h264_mf", "-b:v", "16M"],
];
const PESO: &[&[&str]] = &[
    &["-c:v", "h264_nvenc", "-preset", "p6", "-rc", "vbr"],
    &["-c:v", "h264_amf", "-quality", "quality"],
    &["-c:v", "h264_qsv"],
    &["-c:v", "h264_mf"],
];

fn ffmpeg(args: &[String], trabajo: Option<&Path>) -> Result<()> {
    let mut c = Command::new("ffmpeg");
    c.args(args).creation_flags(BELOW_NORMAL_PRIORITY_CLASS.0 | CREATE_NO_WINDOW.0);
    if let Some(d) = trabajo {
        c.current_dir(d);
    }
    let r = c.output().context("No encontré ffmpeg. Instálalo para crear edits y exportar")?;
    if !r.status.success() {
        bail!("ffmpeg: {}", String::from_utf8_lossy(&r.stderr).trim());
    }
    Ok(())
}

/// Prueba cada codificador hasta que uno funcione.
fn con_alguno(lista: &[&[&str]], trabajo: Option<&Path>, args: impl Fn(&[&str]) -> Vec<String>) -> Result<()> {
    let mut error = anyhow::anyhow!("sin codificadores");
    for c in lista {
        match ffmpeg(&args(c), trabajo) {
            Ok(()) => return Ok(()),
            Err(e) => error = e,
        }
    }
    Err(error)
}

fn texto(p: &Path) -> Result<&str> {
    p.to_str().context("la ruta tiene caracteres que ffmpeg no entiende")
}

fn entrada<'a>(clip: &'a Path, f: &Ficha) -> Result<Entrada<'a>> {
    Ok(Entrada { archivo: texto(clip)?, ancho: f.ancho, alto: f.alto, fps: f.fps, pistas: f.pistas })
}

/// Un nombre que todavía no existe: nunca se pisa un archivo.
fn libre(carpeta: &Path, nombre: &str) -> PathBuf {
    let mut ruta = carpeta.join(format!("{nombre}.mp4"));
    let mut n = 2;
    while ruta.exists() {
        ruta = carpeta.join(format!("{nombre} ({n}).mp4"));
        n += 1;
    }
    ruta
}

/// Corre `crear` sobre un archivo temporal y solo le pone el nombre final si salió bien.
fn terminar(salida: &Path, crear: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let parcial = salida.with_extension("parcial.mp4");
    let r = crear(&parcial).and_then(|_| Ok(std::fs::rename(&parcial, salida)?));
    if r.is_err() {
        let _ = std::fs::remove_file(&parcial);
    }
    r
}

/// Edit automático a partir de las reacciones.
pub fn editar(clip: &Path, a: &Edicion) -> Result<PathBuf> {
    let f = leer_ficha(clip).context("no pude leer la ficha de este clip")?;
    let momentos: Vec<(f64, f64)> = f.momentos.iter().map(|m| (m.t, m.fuerza)).collect();
    let o = Opciones {
        formato: a.formato,
        camara_lenta: a.camara_lenta,
        acercar: a.acercar,
        bajar_juego: a.bajar_juego,
        intensidad: a.intensidad.clamp(0.0, 1.0),
    };
    let plan = planear(f.segundos, &momentos, &o);
    let e = entrada(clip, &f)?;
    let nombre = clip.file_stem().and_then(|n| n.to_str()).context("clip sin nombre")?;
    let salida = libre(clip.parent().context("clip sin carpeta")?, &format!("{nombre} edit"));
    terminar(&salida, |p| {
        let p = texto(p)?;
        con_alguno(CALIDAD, None, |c| argumentos(&plan, &e, &o, p, c))
    })?;
    let (ancho, alto) = match a.formato {
        Formato::Completo => (f.ancho, f.alto),
        Formato::Vertical => (1080, 1920),
        Formato::Cuadrado => (1080, 1080),
    };
    let titulo = if f.titulo.is_empty() { "Edit".into() } else { format!("{} (edit)", f.titulo) };
    let ficha = Ficha { titulo, fijado: false, segundos: plan.duracion(), ancho, alto, pistas: 1, momentos: vec![], ..f };
    escribir_ficha(&salida, &ficha)?;
    Ok(salida)
}

/// Exporta el recorte del editor a la carpeta indicada.
pub fn exportar(clip: &Path, pedido: Pedido, carpeta: &Path) -> Result<PathBuf> {
    let f = leer_ficha(clip).context("no pude leer la ficha de este clip")?;
    let p = pedido.revisar(f.segundos).map_err(anyhow::Error::msg)?;
    std::fs::create_dir_all(carpeta)?;
    let base = if f.titulo.is_empty() { clip.file_stem().and_then(|n| n.to_str()).unwrap_or("clip") } else { &f.titulo };
    let nombre: String = base.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).collect();
    let salida = libre(carpeta, nombre.trim().trim_end_matches('.'));

    // Carpeta propia para el texto, por si hay dos exportaciones a la vez.
    let trabajo = std::env::temp_dir().join(format!("clipazo-{}-{}", std::process::id(), crate::ventanas::ahora()));
    std::fs::create_dir_all(&trabajo)?;
    std::fs::write(trabajo.join("texto.txt"), p.texto.trim())?;
    let raiz = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let fuente = format!("{raiz}\\Fonts\\arialbd.ttf");

    let r = terminar(&salida, |parcial| {
        let destino = texto(parcial)?;
        if p.intacto() {
            return ffmpeg(&exportar::cortar(&p, texto(clip)?, destino), None);
        }
        let e = entrada(clip, &f)?;
        let Some(mut kbps) = p.kbps() else {
            return con_alguno(CALIDAD, Some(&trabajo), |c| exportar::argumentos(&p, &e, &fuente, destino, c, None));
        };
        let maximo = p.max_mb.unwrap_or(10.0) * 1e6;
        for _ in 0..4 {
            con_alguno(PESO, Some(&trabajo), |c| exportar::argumentos(&p, &e, &fuente, destino, c, Some(kbps)))?;
            let pesa = std::fs::metadata(parcial)?.len() as f64;
            if pesa <= maximo {
                return Ok(());
            }
            // El codificador se pasó: se repite pidiendo menos.
            kbps = ((kbps as f64 * maximo / pesa * 0.92) as u32).max(80);
        }
        bail!("Este recorte es muy largo para {} MB. Acórtalo un poco", p.max_mb.unwrap_or(10.0))
    });
    let _ = std::fs::remove_dir_all(&trabajo);
    r.map(|_| salida)
}
