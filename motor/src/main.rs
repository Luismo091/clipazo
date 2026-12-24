//! Clipazo sin ventana, para probar el motor.
//!
//!   clipazo-consola                  espera un juego y lo graba
//!   clipazo-consola probar [seg]     graba la pantalla unos segundos, sin micrófono
//!   clipazo-consola editar <clip>    crea el edit de un clip guardado

use anyhow::{bail, Context, Result};
use clipazo_motor::servicio::Servicio;
use clipazo_motor::{carpeta, editor, guardar, leer_ajustes, preparar, ventanas, Destino, Sesion};
use clipazo_nucleo::ajustes::Ajustes;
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
        ["editar", clip] => {
            println!("Edit listo: {}", editor::editar(Path::new(clip), &ajustes.edicion)?.display());
            Ok(())
        }
        _ => bail!("Uso: clipazo-consola | clipazo-consola probar [segundos] | clipazo-consola editar <clip.mp4>"),
    }
}

fn probar(mut a: Ajustes, segundos: u64) -> Result<()> {
    preparar()?;
    a.captura.microfono = false;
    a.automatico.activo = false;
    let segundos = segundos.clamp(2, a.captura.memoria as u64);
    let (tx, _rx) = channel();
    let s = Sesion::iniciar(Destino::Pantalla, &a, tx)?;
    std::thread::sleep(Duration::from_secs(segundos));
    if let Some(e) = s.fallo() {
        bail!("{e}");
    }
    let hasta = ventanas::ahora();
    let g = guardar(&s.cintas, &carpeta(&a), "Prueba", (hasta - segundos as i64 * SEGUNDO, hasta), &[], false)?;
    let c = s.cintas.lock().unwrap();
    println!("Codificador: {}", c.codificador);
    println!("Imagen: {}x{} a {} fps, {} cuadros, {} perdidos", c.ancho, c.alto, c.fps, c.cuadros, c.perdidos);
    println!("Cinta: {:.1} MB en RAM", c.video.bytes() as f64 / 1e6);
    drop(c);
    println!("Clip de {:.1} s y {:.1} MB guardado en {} ms: {}", g.segundos, g.bytes as f64 / 1e6, g.tardo_ms, g.ruta.display());
    Ok(())
}
