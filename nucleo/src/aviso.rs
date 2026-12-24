//! Los sonidos de Clipazo, calculados en vez de grabados: pesan cero y son propios.

use std::f32::consts::TAU;

const HZ: f32 = 48_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aviso {
    /// Golpe grave y dos notas que suben: el clip quedó guardado.
    Clip,
    /// Lo mismo, más discreto: lo guardó Clipazo por su cuenta.
    Automatico,
    /// Un toque corto: momento marcado.
    Marca,
    /// Dos notas graves que bajan.
    Error,
}

/// Sonido listo para reproducir. `volumen` va de 0 a 1.
pub fn wav(aviso: Aviso, volumen: f32) -> Vec<u8> {
    let m = crear(aviso);
    let v = volumen.clamp(0.0, 1.0).powi(2) * if aviso == Aviso::Clip { 0.8 } else { 0.5 };
    let datos = m.len() as u32 * 4;
    let mut w = Vec::with_capacity(44 + datos as usize);
    w.extend(b"RIFF");
    w.extend((36 + datos).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend((HZ as u32).to_le_bytes());
    w.extend((HZ as u32 * 4).to_le_bytes());
    w.extend(4u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend(datos.to_le_bytes());
    for x in m.iter().flatten() {
        w.extend((((x * v).clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    w
}

fn crear(aviso: Aviso) -> Vec<[f32; 2]> {
    let largo = match aviso {
        Aviso::Clip | Aviso::Automatico => 1.7,
        Aviso::Marca => 0.5,
        Aviso::Error => 0.8,
    };
    let mut m = vec![[0.0f32; 2]; (largo * HZ) as usize];
    match aviso {
        Aviso::Clip | Aviso::Automatico => {
            golpe(&mut m, 0.0, 128.0, 49.0, 0.34, 1.0);
            // Cuerpo cálido: sol, re, sol.
            for (hz, a) in [(98.0, 0.30), (146.83, 0.20), (196.0, 0.15)] {
                cuerda(&mut m, 0.012, hz, 0.42, a);
            }
            campana(&mut m, 0.075, 587.33, 0.30, 0.13);
            campana(&mut m, 0.165, 783.99, 0.46, 0.15);
        }
        Aviso::Marca => {
            golpe(&mut m, 0.0, 180.0, 82.0, 0.07, 0.7);
            campana(&mut m, 0.0, 783.99, 0.14, 0.20);
        }
        Aviso::Error => {
            golpe(&mut m, 0.0, 120.0, 73.4, 0.14, 0.8);
            golpe(&mut m, 0.17, 95.0, 55.0, 0.22, 0.9);
        }
    }
    if aviso != Aviso::Error {
        sala(&mut m, if aviso == Aviso::Marca { 0.10 } else { 0.24 });
    }
    // Sin cortes al final, y todos parten del mismo pico.
    let n = m.len();
    let cola = (0.12 * HZ) as usize;
    for (i, x) in m[n - cola..].iter_mut().enumerate() {
        let k = 1.0 - i as f32 / cola as f32;
        *x = [x[0] * k, x[1] * k];
    }
    let pico = m.iter().flatten().fold(1e-6f32, |a, x| a.max(x.abs()));
    m.iter_mut().flatten().for_each(|x| *x /= pico);
    m
}

fn desde(m: &mut [[f32; 2]], t: f32) -> impl Iterator<Item = (f32, &mut [f32; 2])> {
    m.iter_mut().skip((t * HZ) as usize).enumerate().map(|(i, x)| (i as f32 / HZ, x))
}

/// Un grave que cae de `alto` a `bajo`. La saturación suave lo deja oír en parlantes chicos.
fn golpe(m: &mut [[f32; 2]], t0: f32, alto: f32, bajo: f32, dura: f32, a: f32) {
    let mut fase = 0.0;
    for (t, x) in desde(m, t0) {
        fase += (bajo + (alto - bajo) * (-t / 0.028).exp()) / HZ;
        let env = (t / 0.003).min(1.0) * (-t / dura).exp();
        let s = ((TAU * fase).sin() * 1.7 * env).tanh() * a;
        x[0] += s;
        x[1] += s;
    }
}

/// Tono con armónicos que se apagan antes que la nota, apenas desafinado entre oídos.
fn cuerda(m: &mut [[f32; 2]], t0: f32, hz: f32, dura: f32, a: f32) {
    for (t, x) in desde(m, t0) {
        let ataque = (t / 0.014).min(1.0);
        for (lado, giro) in [(0, 0.9985), (1, 1.0015)] {
            let s: f32 = (1..=4)
                .map(|k| (TAU * hz * giro * k as f32 * t).sin() * (-t * k as f32 / dura).exp() / (k * k) as f32)
                .sum();
            x[lado] += s * ataque * a;
        }
    }
}

/// Campana suave por modulación de frecuencia.
fn campana(m: &mut [[f32; 2]], t0: f32, hz: f32, dura: f32, a: f32) {
    for (t, x) in desde(m, t0) {
        let env = (t / 0.004).min(1.0) * (-t / dura).exp();
        let brillo = 1.1 * (-t / 0.07).exp();
        for (lado, giro) in [(0, 1.001), (1, 0.999)] {
            let f = TAU * hz * giro * t;
            x[lado] += (f + brillo * (f * 2.0).sin()).sin() * env * a;
        }
    }
}

/// Reverberación corta de Schroeder: cuatro ecos realimentados y dos difusores por oído.
fn sala(m: &mut [[f32; 2]], cuanto: f32) {
    for lado in 0..2 {
        let seco: Vec<f32> = m.iter().map(|x| x[lado]).collect();
        let mut mojado = vec![0.0f32; seco.len()];
        for ms in [29.7f32, 37.1, 41.1, 43.7] {
            let n = ((ms + lado as f32 * 0.9) / 1000.0 * HZ) as usize;
            let (mut eco, mut tibio) = (vec![0.0f32; n], 0.0f32);
            for (i, s) in seco.iter().enumerate() {
                let y = eco[i % n];
                // El rebote pierde agudos, como en una habitación de verdad.
                tibio += (y - tibio) * 0.35;
                eco[i % n] = s + tibio * 0.80;
                mojado[i] += y * 0.25;
            }
        }
        for ms in [5.0f32, 1.7] {
            let n = (ms / 1000.0 * HZ) as usize;
            let mut linea = vec![0.0f32; n];
            for (i, y) in mojado.iter_mut().enumerate() {
                let viejo = linea[i % n];
                let e = *y + viejo * 0.7;
                linea[i % n] = e;
                *y = viejo - e * 0.7;
            }
        }
        for (x, y) in m.iter_mut().zip(mojado) {
            x[lado] += y * cuanto;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn suenan_sin_saturar_y_terminan_en_silencio() {
        for a in [Aviso::Clip, Aviso::Automatico, Aviso::Marca, Aviso::Error] {
            let w = wav(a, 1.0);
            let m: Vec<i16> = w[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
            let pico = m.iter().map(|x| x.unsigned_abs()).max().unwrap();
            assert!((10_000..30_000).contains(&pico), "{a:?} {pico}");
            assert!(m[m.len() - 20..].iter().all(|x| x.abs() < 60), "{a:?}");
            assert_eq!(u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize, w.len() - 44);
        }
    }

    #[test]
    fn en_cero_no_suena() {
        assert!(wav(Aviso::Clip, 0.0)[44..].iter().all(|b| *b == 0));
    }

    /// `cargo test -p clipazo-nucleo escuchar -- --ignored` los deja en la carpeta temporal.
    #[test]
    #[ignore]
    fn escuchar() {
        for (n, a) in [("clip", Aviso::Clip), ("automatico", Aviso::Automatico), ("marca", Aviso::Marca), ("error", Aviso::Error)] {
            std::fs::write(std::env::temp_dir().join(format!("clipazo-aviso-{n}.wav")), wav(a, 0.8)).unwrap();
        }
    }
}
