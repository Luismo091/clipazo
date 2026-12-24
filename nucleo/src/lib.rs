//! Todo lo que no depende de Windows: se puede probar en cualquier máquina.

pub mod ajustes;
pub mod audio;
pub mod aviso;
pub mod biblioteca;
pub mod cinta;
pub mod color;
pub mod detector;
pub mod edicion;
pub mod emocion;
pub mod exportar;
pub mod juegos;
pub mod marca;
pub mod mp4;
pub mod placa;
pub mod teclas;

/// El tiempo se mide en unidades de 100 ns, igual que en Windows.
pub const SEGUNDO: i64 = 10_000_000;

pub fn a_segundos(t: i64) -> f64 {
    t as f64 / SEGUNDO as f64
}

pub fn de_segundos(s: f64) -> i64 {
    (s * SEGUNDO as f64).round() as i64
}
