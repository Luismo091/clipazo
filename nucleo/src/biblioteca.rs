//! Los clips guardados: cada MP4 tiene al lado una ficha .json con sus datos.

use crate::detector::Tipo;
use crate::emocion::Emocion;
use serde::{Deserialize, Serialize};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

const PAPELERA: &str = ".papelera";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marca {
    pub t: f64,
    pub tipo: Tipo,
    pub fuerza: f64,
    /// Qué fue. Nada en los clips que todavía no se han escuchado con ese fin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emocion: Option<Emocion>,
}

/// Volumen a lo largo del clip: un carácter por punto, de `0` a `z`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Onda {
    pub juego: String,
    pub voz: String,
}

impl Onda {
    pub const PUNTOS: usize = 240;

    /// `niveles` trae el segundo dentro del clip y el volumen en dB del juego y de la voz.
    pub fn dibujar(segundos: f64, niveles: impl Iterator<Item = (f64, f32, f32)>) -> Self {
        let mut puntos = [[0u8; 2]; Self::PUNTOS];
        for (t, juego, voz) in niveles {
            let i = (t / segundos * Self::PUNTOS as f64).floor();
            if (0.0..Self::PUNTOS as f64).contains(&i) {
                for (p, db) in puntos[i as usize].iter_mut().zip([juego, voz]) {
                    *p = (*p).max(((db + 60.0) / 60.0 * 35.0).clamp(0.0, 35.0) as u8);
                }
            }
        }
        // Los clips cortos tienen menos mediciones que puntos: se repite la anterior.
        let mut antes = [0; 2];
        let mut texto = |c: usize| {
            puntos.iter().map(|p| {
                if p != &[0; 2] { antes[c] = p[c] }
                char::from_digit(antes[c] as u32, 36).unwrap_or('0')
            }).collect()
        };
        Self { juego: texto(0), voz: texto(1) }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ficha {
    pub juego: String,
    #[serde(default)]
    pub titulo: String,
    #[serde(default)]
    pub automatico: bool,
    #[serde(default)]
    pub fijado: bool,
    pub segundos: f64,
    pub ancho: u32,
    pub alto: u32,
    pub fps: u32,
    /// 3 = mezcla, equipo y micrófono; 1 = solo mezcla.
    #[serde(default = "tres")]
    pub pistas: u32,
    #[serde(default)]
    pub momentos: Vec<Marca>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub onda: Option<Onda>,
    /// Ya lleva la marca de agua en la imagen: no se le pone otra encima.
    #[serde(default)]
    pub marcado: bool,
}

fn tres() -> u32 {
    3
}

#[derive(Clone, Debug, Serialize)]
pub struct Clip {
    pub ruta: PathBuf,
    /// Milisegundos desde 1970.
    pub fecha: u64,
    pub bytes: u64,
    /// Ya tiene su imagen .jpg al lado.
    pub miniatura: bool,
    #[serde(flatten)]
    pub ficha: Ficha,
}

pub fn leer_ficha(clip: &Path) -> io::Result<Ficha> {
    let texto = std::fs::read(clip.with_extension("json"))?;
    serde_json::from_slice(&texto).map_err(|e| io::Error::new(ErrorKind::InvalidData, e))
}

pub fn escribir_ficha(clip: &Path, f: &Ficha) -> io::Result<()> {
    std::fs::write(clip.with_extension("json"), serde_json::to_vec_pretty(f)?)
}

/// Del más nuevo al más viejo. Un archivo dañado no impide ver los demás.
pub fn listar(carpeta: &Path) -> Vec<Clip> {
    let mut clips = Vec::new();
    for juego in std::fs::read_dir(carpeta).into_iter().flatten().flatten() {
        if juego.file_name() == PAPELERA {
            continue;
        }
        for a in std::fs::read_dir(juego.path()).into_iter().flatten().flatten() {
            let ruta = a.path();
            if ruta.extension().is_none_or(|e| e != "mp4") {
                continue;
            }
            let (Ok(ficha), Ok(datos)) = (leer_ficha(&ruta), a.metadata()) else { continue };
            let fecha = datos.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
            let miniatura = ruta.with_extension("jpg").exists();
            clips.push(Clip { ruta, miniatura, fecha: fecha.map_or(0, |d| d.as_millis() as u64), bytes: datos.len(), ficha });
        }
    }
    clips.sort_by(|a, b| b.fecha.cmp(&a.fecha).then_with(|| b.ruta.cmp(&a.ruta)));
    clips
}

/// Archivos temporales que quedaron de una edición interrumpida.
pub fn a_medias(carpeta: &Path) -> Vec<PathBuf> {
    let carpetas = std::fs::read_dir(carpeta).into_iter().flatten().flatten().filter(|c| c.file_name() != PAPELERA);
    let archivos = carpetas.flat_map(|c| std::fs::read_dir(c.path()).into_iter().flatten().flatten());
    archivos.map(|a| a.path()).filter(|r| r.to_string_lossy().ends_with(".parcial.mp4")).collect()
}

/// Comprueba que la ruta sea un clip de la biblioteca (`carpeta/juego/clip.mp4`) y nada más.
fn dentro<'a>(carpeta: &Path, clip: &'a Path) -> io::Result<&'a Path> {
    let malo = || io::Error::new(ErrorKind::PermissionDenied, "ese archivo no es un clip de la biblioteca");
    let relativa = clip.strip_prefix(carpeta).map_err(|_| malo())?;
    let normal = relativa.components().all(|c| matches!(c, Component::Normal(_)));
    if normal && relativa.components().count() == 2 && relativa.extension().is_some_and(|e| e == "mp4") {
        Ok(relativa)
    } else {
        Err(malo())
    }
}

pub fn validar(carpeta: &Path, clip: &Path) -> io::Result<()> {
    dentro(carpeta, clip).map(|_| ())
}

pub fn cambiar(carpeta: &Path, clip: &Path, titulo: Option<String>, fijado: Option<bool>) -> io::Result<()> {
    dentro(carpeta, clip)?;
    let mut f = leer_ficha(clip)?;
    if let Some(t) = titulo {
        f.titulo = t.trim().chars().take(120).collect();
    }
    if let Some(v) = fijado {
        f.fijado = v;
    }
    escribir_ficha(clip, &f)
}

/// Corrige lo que se creyó de un momento. Sin emoción, lo quita.
pub fn corregir(carpeta: &Path, clip: &Path, t: f64, emocion: Option<Emocion>) -> io::Result<Ficha> {
    dentro(carpeta, clip)?;
    let mut f = leer_ficha(clip)?;
    let lugar = f.momentos.iter().position(|m| (m.t - t).abs() < 0.001);
    let i = lugar.ok_or_else(|| io::Error::new(ErrorKind::NotFound, "ese momento ya no está en el clip"))?;
    match emocion {
        Some(e) => {
            let m = &mut f.momentos[i];
            m.emocion = Some(e);
            // Si le pones una emoción a un ruido del juego, ahora es cosa tuya.
            m.tipo = if m.tipo == Tipo::Juego { Tipo::Marca } else { m.tipo };
        }
        None => drop(f.momentos.remove(i)),
    }
    escribir_ficha(clip, &f)?;
    Ok(f)
}

pub fn papelera(carpeta: &Path) -> PathBuf {
    carpeta.join(PAPELERA)
}

/// La imagen la dibuja la ventana una sola vez; así la biblioteca no abre un video por clip.
pub fn poner_miniatura(carpeta: &Path, clip: &Path, jpeg: &[u8]) -> io::Result<()> {
    dentro(carpeta, clip)?;
    if !clip.exists() || jpeg.len() > 2_000_000 || !jpeg.starts_with(&[0xFF, 0xD8]) {
        return Err(io::Error::new(ErrorKind::InvalidData, "la miniatura no es válida"));
    }
    std::fs::write(clip.with_extension("jpg"), jpeg)
}

/// Aparta el clip sin borrarlo, para poder deshacer.
pub fn tirar(carpeta: &Path, clip: &Path) -> io::Result<()> {
    let destino = papelera(carpeta).join(dentro(carpeta, clip)?);
    mover(clip, &destino)
}

pub fn recuperar(carpeta: &Path, clip: &Path) -> io::Result<()> {
    let origen = papelera(carpeta).join(dentro(carpeta, clip)?);
    mover(&origen, clip)
}

fn mover(de: &Path, a: &Path) -> io::Result<()> {
    if a.exists() {
        return Err(io::Error::new(ErrorKind::AlreadyExists, "ya hay un clip con ese nombre"));
    }
    if let Some(p) = a.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::rename(de, a)?;
    let _ = std::fs::rename(de.with_extension("jpg"), a.with_extension("jpg"));
    std::fs::rename(de.with_extension("json"), a.with_extension("json"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn preparar(nombre: &str) -> (PathBuf, PathBuf) {
        let d = std::env::temp_dir().join(format!("clipazo-bib-{nombre}-{}", std::process::id()));
        let clip = d.join("VALORANT").join("2026-12-23 21-42-10.mp4");
        std::fs::create_dir_all(clip.parent().unwrap()).unwrap();
        std::fs::write(&clip, b"video").unwrap();
        let ficha = r#"{"juego":"VALORANT","segundos":30.0,"ancho":1920,"alto":1080,"fps":60,
            "momentos":[{"t":9.5,"tipo":"voz","fuerza":0.8}]}"#;
        std::fs::write(clip.with_extension("json"), ficha).unwrap();
        (d, clip)
    }

    #[test]
    fn lista_cambia_tira_y_recupera() {
        let (d, clip) = preparar("ciclo");
        std::fs::write(d.join("VALORANT").join("sin ficha.mp4"), b"x").unwrap();
        cambiar(&d, &clip, Some("  Clutch ".into()), Some(true)).unwrap();
        let parcial = d.join("VALORANT").join("x edit.parcial.mp4");
        std::fs::write(&parcial, b"x").unwrap();
        assert_eq!(a_medias(&d), [parcial]);
        let l = listar(&d);
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].ficha.titulo.as_str(), l[0].ficha.fijado, l[0].ficha.pistas), ("Clutch", true, 3));
        assert!(poner_miniatura(&d, &clip, b"no es jpeg").is_err());
        poner_miniatura(&d, &clip, &[0xFF, 0xD8, 1]).unwrap();
        assert!(listar(&d)[0].miniatura);
        tirar(&d, &clip).unwrap();
        assert!(!clip.with_extension("jpg").exists());
        assert!(listar(&d).is_empty());
        recuperar(&d, &clip).unwrap();
        assert_eq!(listar(&d).len(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn corrige_y_quita_momentos() {
        let (d, clip) = preparar("corregir");
        // Una ficha anterior a las emociones.
        let vieja = r#"{"juego":"VALORANT","segundos":30,"ancho":1920,"alto":1080,"fps":60,"momentos":[{"t":4.25,"tipo":"voz","fuerza":0.7},{"t":9.1,"tipo":"juego","fuerza":0.4}]}"#;
        std::fs::write(clip.with_extension("json"), vieja).unwrap();
        assert!(leer_ficha(&clip).unwrap().momentos.iter().all(|m| m.emocion.is_none()));
        corregir(&d, &clip, 4.25, Some(Emocion::Rabia)).unwrap();
        corregir(&d, &clip, 9.1, Some(Emocion::Risa)).unwrap();
        assert!(std::fs::read_to_string(clip.with_extension("json")).unwrap().contains(r#""emocion": "rabia""#));
        let m = leer_ficha(&clip).unwrap().momentos;
        assert_eq!((m[0].tipo, m[0].emocion), (Tipo::Voz, Some(Emocion::Rabia)));
        assert_eq!((m[1].tipo, m[1].emocion), (Tipo::Marca, Some(Emocion::Risa)));
        assert_eq!(corregir(&d, &clip, 4.25, None).unwrap().momentos.len(), 1);
        assert!(corregir(&d, &clip, 4.25, None).is_err());
        assert!(corregir(&d, &d.join("..").join("x").join("a.mp4"), 9.1, None).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn dibuja_la_onda() {
        let o = Onda::dibujar(24.0, (0..240).map(|i| (i as f64 / 10.0, if i < 120 { 0.0 } else { -60.0 }, -30.0)));
        assert_eq!((o.juego.len(), &o.juego[..2], &o.juego[238..]), (240, "zz", "00"));
        assert!(o.voz.chars().all(|c| c == 'h'));
        // Diez mediciones para 240 puntos no dejan huecos.
        let o = Onda::dibujar(1.0, (0..10).map(|i| (i as f64 / 10.0, -30.0, -90.0)));
        assert!(o.juego.chars().all(|c| c == 'h'));
    }

    #[test]
    fn no_toca_archivos_de_afuera() {
        let (d, clip) = preparar("afuera");
        for mala in [d.join("..").join("x").join("a.mp4"), d.join("a.mp4"), clip.with_extension("json"), "/otro/a.mp4".into()] {
            assert!(tirar(&d, &mala).is_err(), "{}", mala.display());
        }
        std::fs::remove_dir_all(d).unwrap();
    }
}
