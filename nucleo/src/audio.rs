//! Alinea el juego y el micrófono en una misma línea de tiempo.

use crate::SEGUNDO;
use std::collections::VecDeque;

pub const HZ: i64 = 48_000;
/// Muestras por bloque de AAC.
pub const BLOQUE: usize = 1024;
/// Diferencias de reloj menores a 20 ms se ignoran para no meter chasquidos.
const TOLERANCIA: i64 = HZ / 50;

pub type Muestra = [f32; 2];

/// Un desfase mayor entre la marca y el momento en que llegó el sonido no es creíble.
const CREIBLE: i64 = SEGUNDO / 2;

/// Corrige controladores que marcan el sonido con un reloj propio.
///
/// Algunos audífonos USB lo fechan años en el futuro. Sus marcas avanzan parejas,
/// así que alcanza con descubrir la diferencia una vez y restarla siempre.
#[derive(Default)]
pub struct Marcas {
    ajuste: Option<i64>,
}

impl Marcas {
    /// `dura` es el largo del trozo recibido; todo en unidades de 100 ns.
    pub fn corregir(&mut self, marca: i64, ahora: i64, dura: i64) -> i64 {
        let llegada = ahora - dura;
        if marca == 0 {
            return llegada;
        }
        let pts = marca.saturating_add(self.ajuste.unwrap_or(0));
        if llegada.saturating_sub(pts).saturating_abs() <= CREIBLE {
            return pts;
        }
        self.ajuste = Some(llegada - marca);
        llegada
    }
}

/// Baja cualquier cantidad de canales a estéreo sin perder volumen.
/// Windows, al convertir de 7.1, resta unos 13 dB aunque solo suenen los dos frontales.
pub fn a_estereo(datos: &[f32], canales: usize, mascara: u32) -> Vec<Muestra> {
    if canales == 1 {
        return datos.iter().map(|x| [*x, *x]).collect();
    }
    // Cuánto aporta cada canal a cada oído, según el orden que define Windows.
    const APORTES: [[f32; 2]; 11] = [
        [1.0, 0.0],
        [0.0, 1.0],
        [0.7, 0.7],
        [0.0, 0.0],
        [0.7, 0.0],
        [0.0, 0.7],
        [0.7, 0.0],
        [0.0, 0.7],
        [0.5, 0.5],
        [0.7, 0.0],
        [0.0, 0.7],
    ];
    let mut aporte: Vec<[f32; 2]> = (0..11).filter(|b| mascara & (1 << b) != 0).map(|b| APORTES[b]).collect();
    if aporte.len() < canales {
        aporte = APORTES[..2].to_vec();
    }
    datos
        .chunks_exact(canales)
        .map(|c| {
            let s = c.iter().zip(&aporte).fold([0.0, 0.0], |s, (x, a)| [s[0] + x * a[0], s[1] + x * a[1]]);
            [suave(s[0]), suave(s[1])]
        })
        .collect()
}

pub fn a_muestras(t: i64) -> i64 {
    (t as i128 * HZ as i128 / SEGUNDO as i128) as i64
}

pub fn de_muestras(n: i64) -> i64 {
    (n as i128 * SEGUNDO as i128 / HZ as i128) as i64
}

/// Una fuente de sonido. Los huecos se rellenan con silencio.
pub struct Fuente {
    origen: i64,
    inicio: i64,
    cola: VecDeque<Muestra>,
}

impl Fuente {
    pub fn nueva(origen: i64) -> Self {
        Self { origen, inicio: 0, cola: VecDeque::new() }
    }

    pub fn meter(&mut self, pts: i64, mut datos: &[Muestra]) {
        let fin = self.inicio + self.cola.len() as i64;
        let salto = a_muestras(pts - self.origen) - fin;
        if self.cola.is_empty() && salto > 0 {
            self.inicio += salto;
        } else if salto > TOLERANCIA {
            // Un hueco enorme es un dispositivo que se reconectó: no vale la pena guardarlo entero.
            let relleno = salto.min(HZ * 5) as usize;
            self.cola.extend(std::iter::repeat_n([0.0, 0.0], relleno));
        } else if salto < -TOLERANCIA {
            let sobra = (-salto as usize).min(datos.len());
            datos = &datos[sobra..];
        }
        self.cola.extend(datos.iter().copied());
    }

    /// Saca exactamente `n` muestras a partir de `desde`, con ceros donde no hubo sonido.
    pub fn sacar(&mut self, desde: i64, n: usize) -> Vec<Muestra> {
        while self.inicio < desde && self.cola.pop_front().is_some() {
            self.inicio += 1;
        }
        let mut salida = Vec::with_capacity(n);
        for i in 0..n as i64 {
            if self.inicio == desde + i {
                if let Some(m) = self.cola.pop_front() {
                    self.inicio += 1;
                    salida.push(m);
                    continue;
                }
            }
            salida.push([0.0, 0.0]);
        }
        if self.cola.is_empty() {
            self.inicio = self.inicio.max(desde + n as i64);
        }
        salida
    }
}

/// Suma dos fuentes y suaviza los picos en lugar de recortarlos.
pub fn mezclar(a: &[Muestra], b: &[Muestra]) -> Vec<Muestra> {
    a.iter().zip(b).map(|(x, y)| [suave(x[0] + y[0]), suave(x[1] + y[1])]).collect()
}

fn suave(x: f32) -> f32 {
    let m = x.abs();
    if m <= 0.8 {
        x
    } else {
        x.signum() * (0.8 + 0.2 * ((m - 0.8) / 0.2).tanh())
    }
}

/// Volumen medio en dBFS.
pub fn nivel_db(m: &[Muestra]) -> f32 {
    if m.is_empty() {
        return -100.0;
    }
    let suma: f64 = m.iter().map(|x| (x[0] as f64).powi(2) + (x[1] as f64).powi(2)).sum();
    let rms = (suma / (m.len() as f64 * 2.0)).sqrt();
    (20.0 * rms.max(1e-5).log10()) as f32
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn corrige_un_reloj_36_anos_adelantado() {
        let (mut m, mut f) = (Marcas::default(), Fuente::nueva(0));
        let absurdo = 11_596_516_787_722_224;
        for i in 0..100i64 {
            let ahora = (i + 1) * SEGUNDO / 100 + (i % 3) * 20_000;
            let pts = m.corregir(absurdo + i * SEGUNDO / 100, ahora, SEGUNDO / 100);
            f.meter(pts, &[[0.5, 0.5]; 480]);
        }
        assert!(f.sacar(1000, 40_000).iter().all(|x| *x == [0.5, 0.5]));
    }

    #[test]
    fn un_reloj_correcto_no_se_toca() {
        let mut m = Marcas::default();
        assert_eq!(m.corregir(5 * SEGUNDO, 5 * SEGUNDO + 300_000, 100_000), 5 * SEGUNDO);
        // Tras suspender el equipo el reloj puede saltar: se vuelve a calcular.
        assert_eq!(m.corregir(6 * SEGUNDO, 90 * SEGUNDO, 0), 90 * SEGUNDO);
        assert_eq!(m.corregir(7 * SEGUNDO, 91 * SEGUNDO, 0), 91 * SEGUNDO);
    }

    #[test]
    fn de_siete_uno_a_estereo_conserva_el_volumen() {
        let mut c = [0.0f32; 8];
        (c[0], c[1]) = (0.5, -0.25);
        assert_eq!(a_estereo(&c, 8, 0x63f), [[0.5, -0.25]]);
        c = [0.0; 8];
        c[2] = 0.5;
        assert_eq!(a_estereo(&c, 8, 0x63f), [[0.35, 0.35]]);
        assert_eq!(a_estereo(&[0.5, 0.1], 2, 3), [[0.5, 0.1]]);
        assert_eq!(a_estereo(&[0.5], 1, 4), [[0.5, 0.5]]);
        assert_eq!(a_estereo(&[0.5, 0.1, 0.9, 0.9], 4, 0), [[0.5, 0.1]]);
    }

    #[test]
    fn rellena_los_huecos_con_silencio() {
        let mut f = Fuente::nueva(0);
        f.meter(0, &[[1.0, 1.0]; 4800]);
        f.meter(SEGUNDO / 2, &[[1.0, 1.0]; 4800]);
        let t = f.sacar(0, 48_000);
        assert_eq!(t[100], [1.0, 1.0]);
        assert_eq!(t[10_000], [0.0, 0.0]);
        assert_eq!(t[24_100], [1.0, 1.0]);
        assert_eq!(t[40_000], [0.0, 0.0]);
    }

    #[test]
    fn el_temblor_del_reloj_no_corta_el_sonido() {
        let mut f = Fuente::nueva(0);
        for i in 0..100i64 {
            let temblor = if i % 2 == 0 { 30_000 } else { -30_000 };
            f.meter(i * SEGUNDO / 100 + temblor, &[[0.5, 0.5]; 480]);
        }
        let t = f.sacar(1000, 40_000);
        assert!(t.iter().all(|m| *m == [0.5, 0.5]));
    }

    #[test]
    fn lo_que_llega_tarde_se_descarta() {
        let mut f = Fuente::nueva(0);
        f.sacar(0, 48_000);
        f.meter(0, &[[1.0, 1.0]; 480]);
        assert_eq!(f.sacar(48_000, 480), vec![[0.0, 0.0]; 480]);
    }

    #[test]
    fn la_mezcla_nunca_satura() {
        let m = mezclar(&[[0.9, -0.9]; 8], &[[0.9, -0.9]; 8]);
        assert!(m.iter().all(|x| x[0] <= 1.0 && x[1] >= -1.0));
    }

    #[test]
    fn mide_el_volumen() {
        assert!((nivel_db(&[[1.0, 1.0]; 100])).abs() < 0.01);
        assert!((nivel_db(&[[0.1, 0.1]; 100]) + 20.0).abs() < 0.01);
        assert_eq!(nivel_db(&[]), -100.0);
    }
}
