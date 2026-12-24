//! Clipazo sin ventana, para probar el motor.
//!
//!   clipazo-consola                  espera un juego y lo graba
//!   clipazo-consola probar [seg]     graba la pantalla unos segundos, sin micrófono
//!   clipazo-consola medir [seg]      graba solo en RAM, sin guardar nada, y muestra cuánto gasta
//!   clipazo-consola editar <clip>    crea el edit de un clip guardado
//!   clipazo-consola oir <clip>       muestra las reacciones que encuentra en un clip, sin cambiarlo
//!   clipazo-consola juegos           dice qué programas abiertos contarían como juego

use anyhow::{bail, Context, Result};
use clipazo_motor::servicio::Servicio;
use clipazo_motor::uso::Uso;
use clipazo_motor::{carpeta, editor, guardar, leer_ajustes, preparar, ventanas, Destino, Sesion};
use clipazo_nucleo::ajustes::Ajustes;
use clipazo_nucleo::juegos::{ejecutable, reconocer, Reglas};
use clipazo_nucleo::SEGUNDO;
use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ajustes = leer_ajustes()?;
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => {
            println!("Esperando un juego. {} guarda y {} marca.", ajustes.atajos.guardar, ajustes.atajos.marcar);
            let _motor = Servicio::iniciar(ajustes, |e| println!("{e:?}"))?;
            loop {
                std::thread::park();
            }
        }
        ["probar"] => probar(ajustes, 10),
        ["probar", s] => probar(ajustes, s.parse().context("los segundos deben ser un número")?),
        ["medir"] => medir(ajustes, 20),
        ["medir", s] => medir(ajustes, s.parse().context("los segundos deben ser un número")?),
        ["editar", clip] => {
            println!("Edit listo: {}", editor::editar(Path::new(clip), &ajustes.edicion)?.display());
            Ok(())
        }
        ["oir", clip] => {
            let (momentos, _) = editor::escuchar(Path::new(clip), 3, clipazo_motor::leer_voz())?;
            momentos.iter().for_each(|m| println!("{:6.1} s  {:?}  {:.2}", m.t, m.tipo, m.fuerza));
            println!("{} momentos", momentos.len());
            Ok(())
        }
        ["juegos"] => {
            let c = &ajustes.captura;
            for (ruta, titulo) in ventanas::abiertos() {
                let reglas = Reglas { agregados: &c.juegos, ignorados: &c.ignorados, detectar: c.detectar };
                let p = reconocer(&ruta, &reglas, || ventanas::windows_dice_juego(&ruta), || ventanas::titulo_de(&ruta));
                println!("{} | {titulo} | {}", ejecutable(&ruta), p.map_or("no".into(), |p| format!("juego: {}", p.nombre)));
            }
            Ok(())
        }
        _ => bail!("Uso: clipazo-consola [probar [segundos] | medir [segundos] | editar <clip> | oir <clip> | juegos]"),
    }
}

fn medir(mut a: Ajustes, segundos: u64) -> Result<()> {
    preparar()?;
    a.captura.microfono = false;
    a.automatico.activo = false;
    let (tx, _rx) = channel();
    let s = Sesion::iniciar(Destino::Pantalla, &a, Default::default(), tx)?;
    let mut uso = Uso::default();
    std::thread::sleep(Duration::from_secs(4));
    uso.medir();
    std::thread::sleep(Duration::from_secs(segundos));
    let (cpu, ram) = uso.medir();
    if let Some(e) = s.fallo() {
        bail!("{e}");
    }
    let c = s.cintas.lock().unwrap();
    let cinta = (c.video.bytes() + c.audio.iter().map(|x| x.bytes()).sum::<usize>()) as f64 / 1e6;
    let sonido = c.niveles.iter().map(|n| n.juego).fold(-100.0, f32::max);
    println!("{}: {}x{} a {} fps, {} Mbps: {} cuadros, {} perdidos", c.codificador, c.ancho, c.alto, c.fps, a.captura.mbps, c.cuadros, c.perdidos);
    println!("CPU {cpu:.2} % del total; RAM {ram:.0} MB, de los que la cinta usa {cinta:.0} MB");
    println!("Sonido del equipo: hasta {sonido:.0} dB en {} mediciones", c.niveles.len());
    Ok(())
}

fn probar(mut a: Ajustes, segundos: u64) -> Result<()> {
    preparar()?;
    a.captura.microfono = false;
    a.automatico.activo = false;
    let segundos = segundos.clamp(2, a.captura.memoria as u64);
    let (tx, _rx) = channel();
    let s = Sesion::iniciar(Destino::Pantalla, &a, Default::default(), tx)?;
    std::thread::sleep(Duration::from_secs(segundos));
    if let Some(e) = s.fallo() {
        bail!("{e}");
    }
    let hasta = ventanas::ahora();
    let g = guardar(&s.cintas, &carpeta(&a), "Prueba", (hasta - segundos as i64 * SEGUNDO, hasta), false)?;
    let c = s.cintas.lock().unwrap();
    println!("Codificador: {}", c.codificador);
    println!("Imagen: {}x{} a {} fps, {} cuadros, {} perdidos", c.ancho, c.alto, c.fps, c.cuadros, c.perdidos);
    println!("Cinta: {:.1} MB en RAM", c.video.bytes() as f64 / 1e6);
    drop(c);
    println!("Clip de {:.1} s y {:.1} MB guardado en {} ms: {}", g.segundos, g.bytes as f64 / 1e6, g.tardo_ms, g.ruta.display());
    Ok(())
}
