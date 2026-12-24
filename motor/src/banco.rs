//! La prueba de rendimiento: siempre el mismo trabajo, para comparar un día con otro.
//!
//! Graba en la RAM unas imágenes propias que se mueven como un juego. No mira la pantalla
//! ni deja nada en el disco.

use crate::placa::{self, Noticia};
use crate::servicio::Servicio;
use crate::sesion::{guardar, Cintas, Sesion};
use crate::uso::{costo, Medidor, Parte, PorHilo};
use crate::{preparar, ruta_ajustes, tarjetas, Destino};
use anyhow::{bail, Context, Result};
use clipazo_nucleo::ajustes::Ajustes;
use clipazo_nucleo::audio::{Muestra, HZ};
use clipazo_nucleo::detector::{Oido, Perfil};
use clipazo_nucleo::placa::Signo;
use clipazo_nucleo::SEGUNDO;
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

/// Lo que se graba en la prueba: cuadros por segundo y Mbps.
const RITMOS: [(u32, u32); 2] = [(60, 20), (120, 30)];
/// Cuántas mediciones se recuerdan.
const RECUERDA: usize = 20;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Equipo {
    pub procesador: String,
    pub hilos: usize,
    pub ram_gb: f64,
    pub graficas: Vec<String>,
    pub windows: String,
    pub enchufado: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tramo {
    pub fps: u32,
    pub mbps: u32,
    pub codificador: String,
    pub motor: Parte,
    pub cinta_mb: f64,
    pub cuadros: u64,
    pub perdidos: u64,
    /// Porcentaje del procesador de cada hilo.
    pub hilos: Vec<(String, f32)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Medicion {
    /// Milisegundos desde 1970.
    pub fecha: u64,
    pub version: String,
    pub equipo: Equipo,
    /// Lo que gastaban los demás programas mientras tanto: con mucho, las cifras tiemblan.
    pub ajeno: f32,
    /// Clipazo abierto y sin ningún juego.
    pub reposo: Parte,
    pub grabando: Vec<Tramo>,
    /// Unos segundos después de dejar de grabar.
    pub despues: Parte,
    /// Milisegundos en guardar un clip de 30 segundos, y lo que pesa.
    pub guardar_ms: f64,
    pub guardar_mb: f64,
    /// Segundos de procesador por cada hora de sonido en la que se buscan reacciones.
    pub detector: f64,
    /// Milisegundos de procesador que cuesta el aviso sobre el juego. No siempre se mide.
    pub aviso: Option<f64>,
}

/// En qué va la prueba, de 0 a 1.
#[derive(Clone, Debug, Serialize)]
pub struct Paso {
    pub titulo: String,
    pub avance: f32,
}

pub struct Plan {
    /// Lo que dura cada tramo grabando.
    pub segundos: u64,
    /// Abre un letrero en la pantalla un par de segundos.
    pub aviso: bool,
}

impl Plan {
    pub const CORTO: Self = Self { segundos: 5, aviso: false };
    pub const COMPLETO: Self = Self { segundos: 10, aviso: false };
}

/// Corre toda la prueba. Se detiene si empieza un juego: jugar va primero.
pub fn correr(motor: &Servicio, ajustes: &Ajustes, plan: &Plan, mut avisar: impl FnMut(Paso)) -> Result<Medicion> {
    static UNA: Mutex<()> = Mutex::new(());
    let Ok(_una) = UNA.try_lock() else { bail!("Ya hay una prueba en marcha") };
    preparar()?;
    let total = (plan.segundos + 3) * RITMOS.len() as u64 + plan.segundos + 9;
    let mut van = 0;
    let mut esperar = |titulo: &str, segundos: u64| {
        for _ in 0..segundos {
            avisar(Paso { titulo: titulo.into(), avance: van as f32 / total as f32 });
            if motor.grabando() {
                bail!("Se abrió un juego, así que la prueba se detuvo. Ciérralo y mide otra vez");
            }
            std::thread::sleep(Duration::from_secs(1));
            van += 1;
        }
        Ok(())
    };
    let mut m = Medicion {
        fecha: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64),
        version: env!("CARGO_PKG_VERSION").into(),
        equipo: equipo(),
        ..Default::default()
    };
    let ocupado = carga();
    let mut medidor = Medidor::default();
    // Una muestra por segundo: el resumen aguanta un dato suelto que salga mal.
    let mut medir = |titulo: &str, segundos: u64| -> Result<Parte> {
        medidor.medir();
        let muestras = (0..segundos).map(|_| esperar(titulo, 1).map(|_| medidor.medir().motor)).collect::<Result<Vec<_>>>()?;
        Ok(resumir(&muestras))
    };
    m.reposo = medir("Sin grabar", plan.segundos)?;

    let mut a = ajustes.clone();
    a.captura.microfono = false;
    a.captura.alto = 1080;
    for (fps, mbps) in RITMOS {
        (a.captura.fps, a.captura.mbps) = (fps, mbps);
        let titulo = format!("Grabando a {fps} cuadros por segundo");
        let (tx, _rx) = channel();
        let s = Sesion::iniciar(Destino::Prueba, &a, Default::default(), tx)?;
        // Lo que tarda en despertar la tarjeta no cuenta.
        medir(&titulo, 3)?;
        let cuenta = |c: &Cintas| (c.cuadros, c.perdidos);
        let antes = cuenta(&s.cintas.lock().unwrap());
        let hilos = PorHilo::default();
        let (motor, hilos) = (medir(&titulo, plan.segundos)?, hilos.repartir());
        if let Some(e) = s.fallo() {
            bail!("{e}");
        }
        let c = s.cintas.lock().unwrap();
        m.grabando.push(Tramo {
            fps: c.fps,
            mbps,
            codificador: c.codificador.clone(),
            motor,
            cinta_mb: c.bytes() as f64 / 1e6,
            cuadros: c.cuadros - antes.0,
            perdidos: c.perdidos - antes.1,
            hilos: hilos.into_iter().filter(|(_, p)| *p >= 0.001).collect(),
        });
    }
    // El controlador de la tarjeta suelta su memoria unos segundos después.
    medir("Al dejar de grabar", 6)?;
    m.despues = medir("Al dejar de grabar", 2)?;

    medir("Guardando un clip de prueba", 1)?;
    (m.guardar_ms, m.guardar_mb) = guardado()?;
    m.detector = detector();
    if plan.aviso {
        m.aviso = Some(aviso(&ajustes.captura.juegos.first().cloned().unwrap_or("VALORANT".into()), ajustes));
    }
    m.ajeno = (carga_desde(ocupado) - m.grabando.iter().map(|t| t.motor.cpu).fold(0.0, f32::max)).max(0.0);
    Ok(m)
}

/// El promedio del procesador, la mediana de la gráfica y la memoria del final.
fn resumir(muestras: &[Parte]) -> Parte {
    let mediana = |f: fn(&Parte) -> f32| {
        let mut v: Vec<f32> = muestras.iter().map(f).collect();
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or_default()
    };
    let mut p = muestras.last().copied().unwrap_or_default();
    p.cpu = muestras.iter().map(|m| m.cpu).sum::<f32>() / muestras.len().max(1) as f32;
    (p.grafica.dibujo, p.grafica.copia, p.grafica.video) = (mediana(|m| m.grafica.dibujo), mediana(|m| m.grafica.copia), mediana(|m| m.grafica.video));
    p
}

/// Guarda tres veces un clip inventado de 30 segundos y se queda con la del medio.
fn guardado() -> Result<(f64, f64)> {
    let (fps, segundos, mbps) = (60i64, 30i64, 20);
    let mut c = Cintas::nuevas(segundos as u32, fps as u32);
    (c.ancho, c.alto, c.config_aac) = (1920, 1080, vec![0x11, 0x90]);
    (c.sps, c.pps) = (vec![0x67, 100, 0, 42, 0], vec![0x68, 0]);
    let cuadro = vec![0x5A; mbps * 1_000_000 / 8 / fps as usize];
    for i in 0..segundos * fps {
        c.video.meter(&cuadro, i * SEGUNDO / fps, i % fps == 0);
    }
    for i in 0..segundos * HZ / 1024 {
        c.audio.iter_mut().for_each(|a| a.meter(&[0x21; 430], i * 1024 * SEGUNDO / HZ, true));
    }
    let carpeta = std::env::temp_dir().join(format!("clipazo-banco-{}", std::process::id()));
    let c = Mutex::new(c);
    let hechos = (0..3).map(|_| guardar(&c, &carpeta, "Prueba", (0, segundos * SEGUNDO), false)).collect::<Result<Vec<_>>>();
    let _ = std::fs::remove_dir_all(&carpeta);
    let mut hechos = hechos?;
    hechos.sort_by_key(|g| g.tardo_ms);
    Ok((hechos[1].tardo_ms as f64, hechos[1].bytes as f64 / 1e6))
}

/// Segundos de procesador por hora de sonido: hablar, gritar y callar sobre el ruido de un juego.
fn detector() -> f64 {
    let largo = 4096;
    let mut semilla = 7u32;
    let mut azar = || {
        semilla = semilla.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (semilla >> 16) as f32 / 32768.0 - 1.0
    };
    let trozos: Vec<Vec<Muestra>> = [0.02, 0.1, 0.6, 0.0]
        .into_iter()
        .map(|fuerza| {
            (0..largo)
                .map(|i| {
                    let x = fuerza * ((i as f32 * 0.021).sin() + 0.3 * azar());
                    [x, x]
                })
                .collect()
        })
        .collect();
    // Dos minutos alcanzan para que el costo sea parejo.
    let vueltas = 120 * HZ / largo as i64;
    let mut oido = Oido::nuevo(Perfil::default());
    let gasto = costo(|| {
        for i in 0..vueltas {
            let (juego, voz) = (&trozos[i as usize % 3], &trozos[i as usize / 16 % 4]);
            std::hint::black_box(oido.oir(i * largo as i64 * SEGUNDO / HZ, juego, voz));
        }
    });
    gasto * 3600.0 / 120.0
}

/// Muestra el aviso y dice cuántos milisegundos de procesador costó.
pub fn aviso(juego: &str, a: &Ajustes) -> f64 {
    let n = Noticia { titulo: "Clip guardado".into(), detalle: format!("30 s · {juego}"), juego: juego.into(), acento: a.apariencia.color(), signo: Signo::Visto };
    let mut medidor = Medidor::default();
    let empezo = std::time::Instant::now();
    placa::mostrar(n, a.en_juego.lugar, None);
    std::thread::sleep(Duration::from_millis(2600));
    let hilos = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    medidor.medir().motor.cpu as f64 / 100.0 * hilos * empezo.elapsed().as_secs_f64() * 1000.0
}

/// Cuánto ha trabajado y cuánto ha descansado todo el procesador.
fn carga() -> (u64, u64) {
    let [mut libre, mut nucleo, mut usuario] = [FILETIME::default(); 3];
    let _ = unsafe { GetSystemTimes(Some(&mut libre), Some(&mut nucleo), Some(&mut usuario)) };
    let t = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    // El tiempo del núcleo ya incluye el que pasó sin hacer nada.
    (t(libre), t(nucleo) + t(usuario))
}

fn carga_desde((libre, total): (u64, u64)) -> f32 {
    let (l, t) = carga();
    100.0 - (l - libre) as f32 / (t - total).max(1) as f32 * 100.0
}

fn equipo() -> Equipo {
    let registro = |ruta: PCWSTR, valor: PCWSTR| {
        let (mut texto, mut bytes) = ([0u16; 256], 512);
        let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, ruta, valor, RRF_RT_REG_SZ, None, Some(texto.as_mut_ptr() as *mut _), Some(&mut bytes)) };
        let n = if r.is_ok() { (bytes as usize / 2).saturating_sub(1) } else { 0 };
        String::from_utf16_lossy(&texto[..n]).trim().to_string()
    };
    let mut ram = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let mut corriente = SYSTEM_POWER_STATUS::default();
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut ram);
        let _ = GetSystemPowerStatus(&mut corriente);
    }
    let version = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    Equipo {
        procesador: registro(w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"), w!("ProcessorNameString")),
        hilos: std::thread::available_parallelism().map_or(1, |n| n.get()),
        ram_gb: (ram.ullTotalPhys as f64 / 1e9).round(),
        graficas: tarjetas::opciones().into_iter().filter(|o| o.id != tarjetas::PROCESADOR).map(|o| o.nombre).collect(),
        windows: format!("{} ({})", registro(version, w!("DisplayVersion")), registro(version, w!("CurrentBuildNumber"))),
        enchufado: corriente.ACLineStatus != 0,
    }
}

fn ruta() -> Result<PathBuf> {
    Ok(ruta_ajustes()?.with_file_name("rendimiento.json"))
}

/// Las mediciones guardadas, de la más vieja a la más nueva.
pub fn historial() -> Vec<Medicion> {
    let leer = || serde_json::from_slice(&std::fs::read(ruta().ok()?).ok()?).ok();
    leer().unwrap_or_default()
}

/// Guarda una más y olvida las que sobran.
pub fn anotar(m: &Medicion) -> Result<Vec<Medicion>> {
    let mut lista = historial();
    lista.push(m.clone());
    lista.drain(..lista.len().saturating_sub(RECUERDA));
    let ruta = ruta()?;
    std::fs::create_dir_all(ruta.parent().context("ruta no válida")?)?;
    let nueva = ruta.with_extension("nuevo");
    std::fs::write(&nueva, serde_json::to_vec(&lista)?)?;
    std::fs::rename(&nueva, &ruta)?;
    Ok(lista)
}

/// Título, valor, unidad y decimales. Sin valor es un encabezado.
type Fila = (String, Option<f64>, &'static str, usize);

fn filas(m: &Medicion) -> Vec<Fila> {
    let mut v: Vec<Fila> = Vec::new();
    let parte = |v: &mut Vec<Fila>, titulo: String, p: &Parte| {
        v.push((titulo, None, "", 0));
        v.push(("Procesador".into(), Some(p.cpu as f64), "%", 3));
        v.push(("RAM".into(), Some(p.ram_mb), "MB", 0));
        v.push(("RAM reservada".into(), Some(p.reservada_mb), "MB", 0));
    };
    parte(&mut v, "Sin grabar".into(), &m.reposo);
    for t in &m.grabando {
        parte(&mut v, format!("Grabando a {} fps y {} Mbps", t.fps, t.mbps), &t.motor);
        let g = t.motor.grafica;
        v.push(("Cinta".into(), Some(t.cinta_mb), "MB", 0));
        v.push(("Gráfica, dibujo".into(), Some(g.dibujo as f64), "%", 1));
        v.push(("Gráfica, copia".into(), Some(g.copia as f64), "%", 1));
        v.push(("Gráfica, video".into(), Some(g.video as f64), "%", 1));
        v.push(("Gráfica, memoria".into(), Some(g.memoria_mb), "MB", 0));
        v.push(("Cuadros perdidos".into(), Some(t.perdidos as f64), "", 0));
    }
    parte(&mut v, "Al dejar de grabar".into(), &m.despues);
    v.push(("Lo demás".into(), None, "", 0));
    v.push((format!("Guardar un clip de {:.0} MB", m.guardar_mb), Some(m.guardar_ms), "ms", 0));
    v.push(("Oír una hora de sonido".into(), Some(m.detector), "s", 2));
    if let Some(a) = m.aviso {
        v.push(("Aviso sobre el juego".into(), Some(a), "ms", 0));
    }
    v
}

/// La medición en texto, al lado de otra si se quiere comparar.
pub fn tabla(m: &Medicion, antes: Option<&Medicion>) -> String {
    let num = |v: f64, d: usize| format!("{v:.d$}").replace('.', ",");
    let e = &m.equipo;
    let mut t = format!("{} ({} hilos), {:.0} GB, Windows {}\n", e.procesador, e.hilos, e.ram_gb, e.windows);
    let _ = writeln!(t, "{}\nClipazo {}, {}. Los demás programas usaban {} % del procesador.", e.graficas.join(" y "), m.version, if e.enchufado { "enchufado" } else { "con batería" }, num(m.ajeno as f64, 0));
    let _ = writeln!(t, "{:34}{:>14}{}", "", "Ahora", if antes.is_some() { format!("{:>14}{:>14}", "Antes", "Diferencia") } else { String::new() });
    let viejas = antes.map(filas).unwrap_or_default();
    let mut grupo = String::new();
    for (titulo, valor, unidad, d) in filas(m) {
        let Some(v) = valor else {
            let _ = writeln!(t, "{titulo}");
            grupo = titulo;
            continue;
        };
        let _ = write!(t, "  {titulo:32}{:>14}", format!("{} {unidad:2}", num(v, d)));
        // La misma fila del mismo grupo, aunque la otra corrida tenga más o menos.
        let mut suyo = "";
        let igual = viejas.iter().find_map(|(ti, va, ..)| match va {
            None => {
                suyo = ti;
                None
            }
            Some(x) => (suyo == grupo && *ti == titulo).then_some(*x),
        });
        if let Some(x) = igual {
            let cambio = if x.abs() > 1e-9 { format!(" ({:+.0} %)", (v - x) / x * 100.0) } else { String::new() };
            let _ = write!(t, "{:>14}  {:+}{cambio}", format!("{} {unidad:2}", num(x, d)), Coma(v - x, d));
        }
        let _ = writeln!(t);
    }
    for tramo in &m.grabando {
        let _ = writeln!(t, "A {} fps con {}: {}", tramo.fps, tramo.codificador, tramo.hilos.iter().map(|(n, p)| format!("{n} {} %", num(*p as f64, 3))).collect::<Vec<_>>().join(", "));
    }
    t
}

struct Coma(f64, usize);

impl std::fmt::Display for Coma {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&format!("{:+.*}", self.1, self.0).replace('.', ","))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn una(cpu: f32) -> Medicion {
        let motor = Parte { cpu, ram_mb: 100.0, ..Default::default() };
        Medicion { grabando: vec![Tramo { fps: 60, mbps: 20, motor, ..Default::default() }], ..Default::default() }
    }

    #[test]
    fn compara_la_misma_fila_de_dos_corridas() {
        let t = tabla(&una(0.25), Some(&una(0.5)));
        let fila = t.lines().skip_while(|l| !l.starts_with("Grabando a 60")).nth(1).unwrap();
        assert!(fila.contains("0,250 %") && fila.contains("0,500 %") && fila.contains("-0,250 (-50 %)"), "{fila}");
    }

    #[test]
    fn una_muestra_mala_no_arruina_el_resumen() {
        let muestra = |video| Parte { cpu: 1.0, ram_mb: video as f64, grafica: crate::uso::Grafica { video, ..Default::default() }, ..Default::default() };
        let r = resumir(&[muestra(0.0), muestra(40.0), muestra(42.0)]);
        assert_eq!((r.cpu, r.grafica.video, r.ram_mb), (1.0, 40.0, 42.0));
    }

    #[test]
    fn una_medicion_vieja_sin_campos_nuevos_se_puede_leer() {
        let m: Medicion = serde_json::from_str(r#"{"fecha": 5, "grabando": [{"fps": 60}]}"#).unwrap();
        assert_eq!((m.fecha, m.grabando[0].fps, m.aviso), (5, 60, None));
    }

    #[test]
    fn guardar_el_clip_de_prueba_no_deja_nada() {
        let (ms, mb) = guardado().unwrap();
        assert!(ms > 0.0 && (74.0..80.0).contains(&mb), "{ms} {mb}");
        assert!(!std::env::temp_dir().join(format!("clipazo-banco-{}", std::process::id())).exists());
    }

    #[test]
    fn oir_una_hora_cuesta_segundos() {
        let s = detector();
        assert!(s > 0.0 && s < 60.0, "{s}");
    }
}
