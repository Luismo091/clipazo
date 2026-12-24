//! Crea edits y exporta clips con ffmpeg, en prioridad baja.

use crate::marca::Sello;
use anyhow::{bail, Context, Result};
use clipazo_nucleo::ajustes::{Edicion, MarcaDeAgua};
use clipazo_nucleo::audio::{de_muestras, Muestra};
use clipazo_nucleo::biblioteca::{escribir_ficha, leer_ficha, Ficha, Marca, Onda};
use clipazo_nucleo::detector::{Oido, Perfil, Tipo};
use clipazo_nucleo::edicion::{argumentos, planear, Entrada, Opciones};
use clipazo_nucleo::exportar::{self, Pedido};
use clipazo_nucleo::{a_segundos, emocion};
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, CREATE_NO_WINDOW};

/// Más que esto solo hace el edit más lento y pesado.
const FPS: u32 = 60;

/// La gráfica descomprime, así que más hilos solo gastarían memoria.
const CON_LA_GRAFICA: &[&str] = &["-threads", "2", "-hwaccel", "d3d11va"];

/// Se prueban en orden; el último funciona en cualquier Windows.
const CALIDAD: &[&[&str]] = &[
    &["-c:v", "h264_nvenc", "-preset", "p4", "-rc", "vbr", "-cq", "21", "-b:v", "0"],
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
    Ok(Entrada { archivo: texto(clip)?, ancho: f.ancho, alto: f.alto, fps: f.fps, pistas: f.pistas, leer: &[] })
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

/// Los emojis de un edit, en una carpeta temporal que se borra sola.
struct Dibujos(PathBuf);

impl Dibujos {
    fn hacer(&self, e: emocion::Emocion) -> Result<()> {
        std::fs::create_dir_all(&self.0)?;
        Ok(std::fs::write(self.0.join(format!("{e:?}.bgra")), crate::emoji::dibujar(e)?)?)
    }
}

impl Drop for Dibujos {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Edit automático a partir de las reacciones.
pub fn editar(clip: &Path, a: &Edicion, marca: &MarcaDeAgua) -> Result<PathBuf> {
    let f = leer_ficha(clip).context("no pude leer la ficha de este clip")?;
    let dibujos = Dibujos(std::env::temp_dir().join(format!("clipazo-emojis-{}-{}", std::process::id(), crate::ventanas::ahora())));
    let o = Opciones {
        formato: a.formato,
        camara_lenta: a.camara_lenta,
        acercar: a.acercar,
        bajar_juego: a.bajar_juego,
        emojis: a.emojis.then(|| dibujos.0.to_string_lossy().into()),
        intensidad: a.intensidad.clamp(0.0, 1.0),
    };
    let plan = planear(f.segundos, &f.momentos, &o);
    for (_, e) in &plan.emojis {
        dibujos.hacer(*e)?;
    }
    let e = Entrada { fps: f.fps.min(FPS), ..entrada(clip, &f)? };
    let nombre = clip.file_stem().and_then(|n| n.to_str()).context("clip sin nombre")?;
    let salida = libre(clip.parent().context("clip sin carpeta")?, &format!("{nombre} edit"));
    let (ancho, alto) = exportar::tamano(a.formato, &e, None);
    let sello = marca.activa.then(|| Sello::nuevo(marca, (ancho, alto))).transpose()?;
    terminar(&salida, |p| {
        let p = texto(p)?;
        con_alguno(CALIDAD, None, |c| {
            // El último intento no le pide nada a la gráfica.
            let leer = if CALIDAD.last() == Some(&c) { &[] } else { CON_LA_GRAFICA };
            let args = argumentos(&plan, &Entrada { leer, ..e }, &o, p, c);
            match &sello {
                Some(s) => s.poner(args, Some((plan.duracion() - 0.35).max(0.0))),
                None => args,
            }
        })
    })?;
    let titulo = if f.titulo.is_empty() { "Edit".into() } else { format!("{} (edit)", f.titulo) };
    let momentos = f.momentos.iter().filter_map(|m| Some(Marca { t: plan.salida(m.t)?, ..m.clone() })).collect();
    let fps = f.fps.min(FPS);
    let ficha = Ficha { titulo, fijado: false, segundos: plan.duracion(), ancho, alto, fps, pistas: 1, momentos, onda: None, marcado: marca.activa, ..f };
    escribir_ficha(&salida, &ficha)?;
    Ok(salida)
}

/// Mediciones de cuatro bloques, igual que al grabar.
const PASO: usize = 4096;

fn decodificar(clip: &Path, pista: u32, canales: &str, hz: &str) -> Result<Child> {
    Command::new("ffmpeg")
        .args(["-loglevel", "error", "-i", texto(clip)?, "-map", &format!("0:a:{pista}"), "-ac", canales, "-ar", hz, "-f", "f32le", "-"])
        .creation_flags(BELOW_NORMAL_PRIORITY_CLASS.0 | CREATE_NO_WINDOW.0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("No encontré ffmpeg. Instálalo para buscar reacciones en este clip")
}

/// Las siguientes mediciones de una pista. Vacío al terminar.
fn leer(c: &mut Child, bytes: &mut Vec<u8>) -> Result<Vec<Muestra>> {
    bytes.clear();
    c.stdout.as_mut().context("ffmpeg no respondió")?.take(PASO as u64 * 8).read_to_end(bytes)?;
    let f = |b: &[u8]| f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    Ok(bytes.chunks_exact(8).map(|b| [f(&b[..4]), f(&b[4..])]).collect())
}

/// Busca reacciones en un clip ya guardado. `pistas` como en su ficha.
pub fn escuchar(clip: &Path, pistas: u32, perfil: Perfil) -> Result<(Vec<Marca>, Vec<(f64, f32, f32)>)> {
    let (equipo, micro) = if pistas >= 3 { (1, 2) } else { (0, 0) };
    let mut perfil = perfil;
    // Si todavía no conoce la voz, primero la aprende de este mismo clip.
    for vuelta in 0..2 {
        let conocida = perfil.conocida() >= 1.0;
        let (mut a, mut b) = (decodificar(clip, equipo, "2", "48000")?, decodificar(clip, micro, "2", "48000")?);
        let mut oido = Oido::nuevo(perfil);
        let (mut marcas, mut niveles, mut n, mut bytes) = (vec![], vec![], 0i64, Vec::with_capacity(PASO * 8));
        loop {
            let (e, m) = (leer(&mut a, &mut bytes)?, leer(&mut b, &mut bytes)?);
            if e.is_empty() && m.is_empty() {
                break;
            }
            let (nivel, hallados) = oido.oir(de_muestras(n), &e, &m);
            n += PASO as i64;
            niveles.push((a_segundos(nivel.pts), nivel.juego, if pistas >= 3 { nivel.voz } else { -100.0 }));
            marcas.extend(hallados.iter().map(|m| Marca { t: a_segundos(m.pts).max(0.0), tipo: m.tipo, fuerza: m.fuerza as f64, emocion: m.emocion }));
        }
        let _ = (a.wait(), b.wait());
        perfil = oido.voz.perfil;
        if conocida || vuelta == 1 || perfil.conocida() < 1.0 {
            // Sin pista propia, la voz y el juego no se distinguen.
            marcas.retain(|m| pistas >= 3 || m.tipo == Tipo::Juego);
            return Ok((marcas, niveles));
        }
    }
    unreachable!("la segunda vuelta siempre devuelve")
}

/// Dice qué fue cada reacción guardada antes de que existieran las emociones.
fn sentir(clip: &Path, momentos: &mut [Marca], tono: Option<f32>) -> Result<()> {
    let mut bytes = vec![];
    let mut c = decodificar(clip, 2, "1", "8000")?;
    c.stdout.take().context("ffmpeg no respondió")?.read_to_end(&mut bytes)?;
    c.wait()?;
    let voz: Vec<f32> = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    // Un perfil anterior no trae el tono: se saca de este mismo clip.
    let tono = tono.or_else(|| emocion::habitual(&voz));
    let punto = |t: f64| ((t.max(0.0) * emocion::HZ as f64) as usize).min(voz.len());
    for m in momentos.iter_mut().filter(|m| sin_emocion(m)) {
        let fue = emocion::reconocer(&voz[punto(m.t - 0.4)..punto(m.t + 4.5)], tono);
        m.emocion = Some(fue.unwrap_or(emocion::Emocion::Otra));
    }
    Ok(())
}

fn sin_emocion(m: &Marca) -> bool {
    m.tipo == Tipo::Voz && m.emocion.is_none()
}

/// Completa la ficha de un clip anterior a la línea de tiempo con sonido, o a las emociones.
pub fn analizar(clip: &Path, perfil: Perfil) -> Result<Ficha> {
    let mut f = leer_ficha(clip).context("no pude leer la ficha de este clip")?;
    if f.onda.is_some() {
        if f.pistas >= 3 && f.momentos.iter().any(sin_emocion) {
            sentir(clip, &mut f.momentos, perfil.tono())?;
            emocion::juntar(&mut f.momentos);
            escribir_ficha(clip, &f)?;
        }
        return Ok(f);
    }
    let (mut nuevos, niveles) = escuchar(clip, f.pistas, perfil)?;
    nuevos.sort_by(|a, b| b.fuerza.total_cmp(&a.fuerza));
    let (mut juego, mut momentos): (Vec<_>, Vec<_>) = nuevos.into_iter().partition(|m| m.tipo == Tipo::Juego);
    juego.truncate(5);
    momentos.append(&mut juego);
    // Las marcas las puso el jugador: se conservan.
    momentos.extend(f.momentos.iter().filter(|m| m.tipo == Tipo::Marca).cloned());
    momentos.sort_by(|a, b| a.t.total_cmp(&b.t));
    emocion::juntar(&mut momentos);
    (f.momentos, f.onda) = (momentos, Some(Onda::dibujar(f.segundos, niveles.into_iter())));
    escribir_ficha(clip, &f)?;
    Ok(f)
}

/// Exporta el recorte del editor a la carpeta indicada.
pub fn exportar(clip: &Path, pedido: Pedido, carpeta: &Path, marca: &MarcaDeAgua) -> Result<PathBuf> {
    let f = leer_ficha(clip).context("no pude leer la ficha de este clip")?;
    let mut p = pedido.revisar(f.segundos).map_err(anyhow::Error::msg)?;
    // Un edit entero ya la trae; al recortarle los lados la pierde y hay que volver a ponerla.
    let (ancho, alto) = exportar::tamano(p.formato, &entrada(clip, &f)?, None);
    p.marca &= marca.activa && !(f.marcado && ancho * f.alto == alto * f.ancho);
    std::fs::create_dir_all(carpeta)?;
    let base = if f.titulo.is_empty() { clip.file_stem().and_then(|n| n.to_str()).unwrap_or("clip") } else { &f.titulo };
    let nombre: String = base.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '-' } else { c }).collect();
    let salida = libre(carpeta, nombre.trim().trim_end_matches('.'));

    // Carpeta propia para el texto, por si hay dos exportaciones a la vez.
    let trabajo = std::env::temp_dir().join(format!("clipazo-{}-{}", std::process::id(), crate::ventanas::ahora()));
    std::fs::create_dir_all(&trabajo)?;
    let (lineas, _) = exportar::renglones(&p.texto, (ancho, alto));
    for (i, l) in lineas.iter().enumerate() {
        std::fs::write(trabajo.join(format!("texto{i}.txt")), l)?;
    }
    let raiz = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let fuente = format!("{raiz}\\Fonts\\arialbd.ttf");

    let r = terminar(&salida, |parcial| {
        let destino = texto(parcial)?;
        if p.intacto() {
            return ffmpeg(&exportar::cortar(&p, texto(clip)?, destino), None);
        }
        let e = entrada(clip, &f)?;
        let crear = |con: &[&[&str]], kbps| {
            let sello = p.marca.then(|| Sello::nuevo(marca, exportar::tamano(p.formato, &e, kbps))).transpose()?;
            con_alguno(con, Some(&trabajo), |c| {
                let args = exportar::argumentos(&p, &e, &fuente, destino, c, kbps);
                match &sello {
                    Some(s) => s.poner(args, None),
                    None => args,
                }
            })
        };
        let Some(mut kbps) = p.kbps() else { return crear(CALIDAD, None) };
        // Si el límite es muy amplio, no hace falta gastar más de lo que trae el original.
        let trae = std::fs::metadata(clip)?.len() as f64 / 125.0 / f.segundos;
        kbps = kbps.min(trae.max(8000.0) as u32);
        let maximo = p.max_mb.unwrap_or(10.0) * 1e6;
        for _ in 0..4 {
            crear(PESO, Some(kbps))?;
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

#[cfg(test)]
mod pruebas {
    use super::*;
    use clipazo_nucleo::edicion::Formato;

    fn dato(archivo: &Path, campo: &str) -> String {
        let r = Command::new("ffprobe")
            .args(["-v", "error", "-select_streams", "v", "-show_entries", &format!("stream={campo}"), "-of", "csv=p=0"])
            .arg(archivo)
            .output()
            .unwrap();
        String::from_utf8(r.stdout).unwrap().trim().into()
    }

    /// Un clip con micrófono: habla, un grito y una risa, hechos de tonos.
    #[test]
    #[ignore = "necesita ffmpeg"]
    fn escucha_emociones_en_clips_guardados() {
        let d = std::env::temp_dir().join(format!("clipazo-prueba-voz-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let clip = d.join("Voz.mp4");
        let tonos = |hz: u32| (1..6).map(|k| format!("sin(2*PI*{}*t)/{k}", hz * k)).collect::<Vec<_>>().join("+");
        let voz = format!(
            "aevalsrc='0.06*({})*lt(t,14)*lt(mod(t,0.31),0.2)+0.4*({})*between(t,17,18.4)+0.4*({})*between(t,26,27.6)*lt(mod(t,0.2),0.09)':s=48000:d=30",
            tonos(120), tonos(260), tonos(250)
        );
        let a = ["-loglevel", "error", "-y", "-f", "lavfi", "-i", "color=s=320x240:r=30:d=30", "-f", "lavfi", "-i", "anoisesrc=a=0.01:d=30", "-f", "lavfi", "-i", &voz];
        let b = ["-map", "0", "-map", "1", "-map", "1", "-map", "2", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac", texto(&clip).unwrap()];
        ffmpeg(&a.iter().chain(&b).map(|x| x.to_string()).collect::<Vec<_>>(), None).unwrap();
        escribir_ficha(&clip, &Ficha { segundos: 30.0, ancho: 320, alto: 240, fps: 30, pistas: 3, ..Default::default() }).unwrap();

        use emocion::Emocion::{Grito, Risa};
        let que = |f: &Ficha| f.momentos.iter().filter(|m| m.tipo == Tipo::Voz).filter_map(|m| m.emocion).collect::<Vec<_>>();
        let mut f = analizar(&clip, Perfil::default()).unwrap();
        assert_eq!(que(&f), [Grito, Risa]);
        // Con la onda ya hecha solo falta decir qué fue cada una.
        f.momentos.iter_mut().for_each(|m| m.emocion = None);
        escribir_ficha(&clip, &f).unwrap();
        let reloj = std::time::Instant::now();
        assert_eq!(que(&analizar(&clip, Perfil::default()).unwrap()), [Grito, Risa]);
        println!("poner emociones a un clip de 30 s: {:?}", reloj.elapsed());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Los botones Discord y Vertical, de punta a punta con un clip de 120 fps.
    #[test]
    #[ignore = "necesita ffmpeg"]
    fn comparte_liviano_y_vertical() {
        let d = std::env::temp_dir().join(format!("clipazo-prueba-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let clip = d.join("Jugada.mp4");
        let sonidos = ["-f", "lavfi", "-i", "sine=300", "-f", "lavfi", "-i", "sine=500", "-f", "lavfi", "-i", "sine=700"];
        let mut a: Vec<String> = ["-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=120"].map(String::from).to_vec();
        a.extend(sonidos.map(String::from));
        a.extend(["-t", "8", "-map", "0", "-map", "1", "-map", "2", "-map", "3", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac"].map(String::from));
        a.push(clip.to_str().unwrap().into());
        ffmpeg(&a, None).unwrap();
        let ficha = Ficha { titulo: "Jugada: 5/5".into(), segundos: 8.0, ancho: 1920, alto: 1080, fps: 120, pistas: 3, ..Default::default() };
        escribir_ficha(&clip, &ficha).unwrap();
        let pedido = |formato, max_mb| Pedido { ini: 0.0, fin: 8.0, formato, texto: String::new(), equipo: 1.0, microfono: 1.0, max_mb, marca: false };

        let liviano = exportar(&clip, pedido(Formato::Completo, Some(3.0)), &d, &MarcaDeAgua::default()).unwrap();
        assert!(std::fs::metadata(&liviano).unwrap().len() <= 3_000_000);
        assert_eq!(dato(&liviano, "width,height,r_frame_rate"), "1280,720,60/1");
        let vertical = exportar(&clip, pedido(Formato::Vertical, None), &d, &MarcaDeAgua::default()).unwrap();
        assert_eq!(dato(&vertical, "width,height,r_frame_rate"), "1080,1920,60/1");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
