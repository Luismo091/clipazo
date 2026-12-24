//! Qué fue cada reacción: un grito, una risa, un susto…
//!
//! Se decide por la forma del sonido: el ritmo de las ráfagas, el tono frente al habitual y
//! cuánto se sostiene. Eso separa bien una risa de un grito, pero no la euforia de la rabia:
//! suenan igual, así que la rabia solo la pone el jugador a mano.

use crate::audio::Muestra;
use crate::biblioteca::Marca;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Emocion {
    /// La voz sube mucho y se sostiene, o se grita una frase.
    Grito,
    /// Ráfagas parejas, unas cinco por segundo.
    Risa,
    /// Un grito con una risa pegada.
    Felicidad,
    /// Un grito corto que rompe el silencio.
    Sorpresa,
    /// Solo a mano: el sonido no alcanza para saberlo.
    Rabia,
    /// Reaccionó, pero no está claro cómo.
    Otra,
}

/// Con 8 kHz alcanza para el tono y el ritmo, y se revisa seis veces más rápido.
pub const HZ: usize = 8000;
/// Muestras por punto del contorno de volumen: diez milisegundos.
const PUNTO: usize = HZ / 100;
/// Sin conocer la voz se supone un tono alto, para no llamar grito a cualquier cosa.
const TONO_SUPUESTO: f32 = 25.0;

/// Los últimos segundos del micrófono, en un solo canal.
pub struct Eco {
    muestras: Vec<f32>,
    sigue: usize,
}

impl Default for Eco {
    fn default() -> Self {
        Self { muestras: vec![0.0; HZ * 5], sigue: 0 }
    }
}

impl Eco {
    /// De 48 kHz en estéreo a 8 kHz.
    pub fn oir(&mut self, m: &[Muestra]) {
        for grupo in m.chunks_exact(6) {
            self.muestras[self.sigue] = grupo.iter().map(|x| x[0] + x[1]).sum::<f32>() / 12.0;
            self.sigue = (self.sigue + 1) % self.muestras.len();
        }
    }

    pub fn ultimos(&self, muestras: usize) -> Vec<f32> {
        let n = muestras.min(self.muestras.len());
        let (viejas, nuevas) = (&self.muestras[self.sigue..], &self.muestras[..self.sigue]);
        viejas.iter().chain(nuevas).skip(self.muestras.len() - n).copied().collect()
    }
}

/// Suma de productos en ocho carriles, para que el procesador los haga a la vez.
fn producto(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0f32; 8];
    for (x, y) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for i in 0..8 {
            s[i] += x[i] * y[i];
        }
    }
    s.iter().sum()
}

/// Las muestras que necesita `tono`: 44 ms.
pub const VISTAZO: usize = LARGO + MAS_GRAVE;
const LARGO: usize = 240;
const MAS_AGUDO: usize = HZ / 800;
const MAS_GRAVE: usize = HZ / 70;

/// Tono de la voz, en semitonos sobre 55 Hz. Nada si es ruido, un golpe o silencio.
pub fn tono(x: &[f32]) -> Option<f32> {
    let x = x.get(..VISTAZO)?;
    let propia = producto(&x[..LARGO], &x[..LARGO]) + 1e-7;
    let mut otra = propia;
    let mut r = [0f32; MAS_GRAVE + 1];
    for l in 1..=MAS_GRAVE {
        otra += x[l + LARGO - 1].powi(2) - x[l - 1].powi(2);
        if l >= MAS_AGUDO {
            r[l] = producto(&x[..LARGO], &x[l..l + LARGO]) / (propia * otra.max(1e-7)).sqrt();
        }
    }
    let mejor = r.iter().copied().fold(0.0, f32::max);
    // El primer pico casi tan alto como el mejor: los siguientes son el mismo tono repetido.
    let l = (MAS_AGUDO + 1..MAS_GRAVE).find(|&l| r[l] >= 0.88 * mejor && r[l] >= r[l - 1] && r[l] >= r[l + 1])?;
    (mejor > 0.6).then(|| 12.0 * (HZ as f32 / l as f32 / 55.0).log2())
}

/// El tono de siempre, buscado en un clip entero. Nada si casi no se habla.
pub fn habitual(voz: &[f32]) -> Option<f32> {
    let tonos: Vec<f32> = voz.windows(VISTAZO).step_by(HZ / 20).filter(|x| producto(x, x) > 1e-4 * VISTAZO as f32).filter_map(tono).collect();
    (tonos.len() > 60).then(|| mediana(tonos))?
}

/// Qué tan parecido es un contorno a sí mismo `l` puntos después, de -1 a 1.
fn parecido(s: &[f32], l: usize) -> f32 {
    let (a, b) = (&s[..s.len() - l], &s[l..]);
    let n = a.len() as f32;
    let (ma, mb) = (a.iter().sum::<f32>() / n, b.iter().sum::<f32>() / n);
    let (mut ab, mut aa, mut bb) = (0.0, 1e-3, 1e-3);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (x - ma, y - mb);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    ab / f32::sqrt(aa * bb)
}

fn mediana(mut v: Vec<f32>) -> Option<f32> {
    v.sort_by(f32::total_cmp);
    v.get(v.len() / 2).copied()
}

/// Ráfagas de un contorno y cuánto baja el volumen entre ellas.
fn rafagas(s: &[f32]) -> (usize, f32) {
    let (mut n, mut hondo, mut tope, mut fondo, mut sube) = (0, vec![], s[0], s[0], true);
    for &v in s {
        if sube {
            tope = tope.max(v);
            if v < tope - 6.0 {
                (n, sube, fondo) = (n + 1, false, v);
            }
        } else {
            fondo = fondo.min(v);
            if v > fondo + 6.0 {
                hondo.push(tope - fondo);
                (sube, tope) = (true, v);
            }
        }
    }
    (n + sube as usize, mediana(hondo).unwrap_or(0.0))
}

/// Lo que se mide de un pedazo de voz, desde que empieza hasta que calla.
struct Rasgos {
    dura: f32,
    /// Qué parte de lo fuerte es voz y no soplidos, teclas o golpes.
    sonora: f32,
    /// Semitonos por encima de lo habitual en su parte más fuerte.
    sube: f32,
    /// Segundos seguidos sin aflojar: al hablar, cada sílaba baja el volumen.
    sostenida: f32,
    /// Cuánto silencio había justo antes, en decibeles bajo el punto más alto.
    silencio: f32,
    /// Ritmo, ráfagas, profundidad y tono del segundo que más parece una risa.
    risa: (f32, usize, f32, f32),
}

fn medir(voz: &[f32], habitual: Option<f32>) -> Option<Rasgos> {
    let nivel: Vec<f32> = voz.chunks_exact(PUNTO).map(|c| 10.0 * (producto(c, c) / PUNTO as f32 + 1e-9).log10()).collect();
    let mut orden = nivel.clone();
    orden.sort_by(f32::total_cmp);
    let tope = *orden.get(orden.len() * 97 / 100)?;
    let suena = |v: &f32| *v > tope - 20.0;
    let ini = nivel.windows(3).position(|v| v.iter().all(suena))?;
    // Termina en el primer silencio más largo que la pausa entre dos carcajadas.
    let mut fin = ini;
    for (i, _) in nivel.iter().enumerate().skip(ini).filter(|(_, v)| suena(v)) {
        if i - fin > 40 {
            break;
        }
        fin = i;
    }
    let habitual = habitual.unwrap_or(TONO_SUPUESTO);
    let tonos: Vec<Option<f32>> = (ini..=fin).step_by(2).map(|i| tono(&voz[i * PUNTO..]).map(|t| t - habitual)).collect();
    let fuerte = |i: usize, cuanto: f32| nivel[ini + i * 2] > tope - cuanto;
    let fuertes = (0..tonos.len()).filter(|&i| fuerte(i, 14.0)).count().max(1);
    let sonoras = (0..tonos.len()).filter(|&i| fuerte(i, 14.0) && tonos[i].is_some()).count();

    // El ritmo se busca de a segundo: una risa puede venir pegada a una frase.
    let contorno: Vec<f32> = nivel[ini..=fin].windows(3).map(|v| (v.iter().sum::<f32>() / 3.0).max(tope - 24.0)).collect();
    let sostenida = contorno.split(|v| *v <= tope - 7.0).map(<[f32]>::len).max().unwrap_or(0);
    let mut risa = (0.0, 0, 0.0, 0.0);
    const SEGUNDO: usize = 110;
    for a in (0..contorno.len().saturating_sub(SEGUNDO) + 1).step_by(15) {
        let s = &contorno[a..contorno.len().min(a + SEGUNDO)];
        if s.len() < 65 {
            break;
        }
        // De tres a siete por segundo, y que la ráfaga siguiente también caiga a tiempo.
        let Some((r, l)) = (14..=31).map(|l| (parecido(s, l), l)).max_by(|a, b| a.0.total_cmp(&b.0)) else { break };
        let otra = (2 * l - 3..=2 * l + 3).filter(|l| l + 15 < s.len()).map(|l| parecido(s, l)).fold(-1.0, f32::max);
        let ritmo = r.min(otra + 0.15);
        if ritmo > risa.0 {
            let t = mediana((a / 2..((a + s.len()) / 2).min(tonos.len())).filter(|&i| fuerte(i, 12.0)).filter_map(|i| tonos[i]).collect());
            let (n, hondo) = rafagas(s);
            risa = (ritmo, n, hondo, t.unwrap_or(-99.0));
        }
    }
    let previo = &nivel[..ini.saturating_sub(3)];
    Some(Rasgos {
        dura: (fin + 1 - ini) as f32 / 100.0,
        sonora: sonoras as f32 / fuertes as f32,
        sube: mediana((0..tonos.len()).filter(|&i| fuerte(i, 10.0)).filter_map(|i| tonos[i]).collect()).unwrap_or(-99.0),
        sostenida: sostenida as f32 / 100.0,
        silencio: if previo.len() < 20 { 0.0 } else { tope - previo.iter().sum::<f32>() / previo.len() as f32 },
        risa,
    })
}

/// Lo que fue un pedazo de voz a 8 kHz, con el tono habitual de esa persona. Nada si no era una voz.
///
/// Todo pasa por aquí, en vivo y al abrir un clip: un modelo entrenado iría en lugar de estas reglas.
pub fn reconocer(voz: &[f32], habitual: Option<f32>) -> Option<Emocion> {
    let r = medir(voz, habitual)?;
    // Soplidos, tecleo, ventiladores: suben el volumen pero no tienen tono.
    if r.sonora < 0.08 {
        return None;
    }
    let (ritmo, rafagas, hondo, tono) = r.risa;
    Some(if ritmo > 0.5 && rafagas >= 4 && hondo > 9.0 && tono > 4.5 {
        Emocion::Risa
    } else if r.dura < 0.65 && r.silencio > 25.0 && r.sube > 5.5 && r.sostenida > 0.12 {
        Emocion::Sorpresa
    } else if r.sube > 5.0 || r.sostenida > 0.6 {
        Emocion::Grito
    } else {
        Emocion::Otra
    })
}

/// Un grito con una risa cerca fue de alegría.
pub fn juntar(marcas: &mut [Marca]) {
    let risas: Vec<f64> = marcas.iter().filter(|m| m.emocion == Some(Emocion::Risa)).map(|m| m.t).collect();
    for m in marcas.iter_mut().filter(|m| m.emocion == Some(Emocion::Grito)) {
        if risas.iter().any(|t| (t - m.t).abs() < 4.0) {
            m.emocion = Some(Emocion::Felicidad);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::detector::Tipo;
    use std::f32::consts::TAU;

    /// Una voz de juguete a 8 kHz: armónicos con el tono (Hz) y el volumen (0 a 1) de cada instante.
    fn voz(segundos: f32, tono: impl Fn(f32) -> f32, volumen: impl Fn(f32) -> f32) -> Vec<f32> {
        let mut fase = 0.0f32;
        (0..(segundos * HZ as f32) as usize)
            .map(|i| {
                let t = i as f32 / HZ as f32;
                fase += tono(t) / HZ as f32;
                let armonicos = (3500.0 / tono(t)) as usize;
                let v: f32 = (1..=armonicos).map(|k| (TAU * fase * k as f32).sin() / k as f32).sum();
                0.2 * volumen(t) * v
            })
            .collect()
    }

    fn ruido(segundos: f32, volumen: impl Fn(f32) -> f32) -> Vec<f32> {
        let mut s = 9u32;
        (0..(segundos * HZ as f32) as usize)
            .map(|i| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                0.2 * volumen(i as f32 / HZ as f32) * ((s >> 16) as f32 / 32768.0 - 1.0)
            })
            .collect()
    }

    fn con_silencio(x: Vec<f32>) -> Vec<f32> {
        let mut v = vec![0.0; HZ / 2];
        v.extend(x);
        v.extend(vec![0.0; HZ / 3]);
        v
    }

    /// Sílabas o carcajadas: suena una parte de cada vuelta.
    fn cada(periodo: f32, parte: f32) -> impl Fn(f32) -> f32 {
        move |t| (TAU / 2.0 * (t % periodo) / (periodo * parte)).sin().max(0.0) * f32::from(t % periodo < periodo * parte)
    }

    const GRAVE: f32 = 110.0;
    const AGUDA: f32 = 210.0;

    fn oir(x: Vec<f32>, normal: f32) -> Option<Emocion> {
        reconocer(&con_silencio(x), Some(12.0 * (normal / 55.0).log2()))
    }

    #[test]
    fn mide_el_tono() {
        for hz in [90.0, 140.0, 220.0, 350.0, 520.0] {
            let t = tono(&voz(0.05, |_| hz, |_| 1.0)).unwrap();
            assert!((t - 12.0 * (hz / 55.0).log2()).abs() < 0.8, "{hz} Hz dio {t}");
        }
        assert_eq!(tono(&ruido(0.05, |_| 1.0)), None);
        assert_eq!(tono(&[0.0; VISTAZO]), None);
    }

    #[test]
    fn distingue_risas_gritos_y_sustos() {
        for n in [GRAVE, AGUDA] {
            for (periodo, parte) in [(0.18, 0.5), (0.22, 0.45), (0.26, 0.55)] {
                assert_eq!(oir(voz(1.4, |t| n * (2.1 - 0.4 * t), cada(periodo, parte)), n), Some(Emocion::Risa), "{n} Hz cada {periodo} s");
            }
            assert_eq!(oir(voz(1.2, |t| n * (2.0 + 0.4 * (3.0 * t).sin()), |_| 1.0), n), Some(Emocion::Grito));
            assert_eq!(oir(voz(0.4, |t| n * (1.6 + t), |_| 1.0), n), Some(Emocion::Sorpresa));
        }
    }

    #[test]
    fn hablar_no_es_ninguna_emocion() {
        for n in [GRAVE, AGUDA] {
            // Sílabas disparejas, y después "dale, dale, dale" con ritmo perfecto pero sin subir el tono.
            let largo = |t: f32| 0.14 + 0.1 * ((t * 1.7).sin().abs());
            assert_eq!(oir(voz(2.0, |t| n * (1.0 + 0.12 * (4.0 * t).sin()), |t| cada(largo(t), 0.75)(t)), n), Some(Emocion::Otra));
            assert_eq!(oir(voz(1.5, |_| n * 1.1, cada(0.22, 0.5)), n), Some(Emocion::Otra));
        }
    }

    #[test]
    fn soplidos_teclas_y_silencio_no_son_voz() {
        assert_eq!(oir(ruido(1.0, |_| 1.0), GRAVE), None);
        assert_eq!(oir(ruido(2.0, |t| if t % 0.15 < 0.02 { 1.0 } else { 0.0 }), GRAVE), None);
        assert_eq!(oir(vec![0.0; HZ], GRAVE), None);
        assert_eq!(reconocer(&[], None), None);
    }

    #[test]
    fn el_eco_devuelve_lo_ultimo_en_orden() {
        let mut e = Eco::default();
        for i in 0..HZ * 5 + 100 {
            e.oir(&[[i as f32; 2]; 6]);
        }
        assert_eq!(e.ultimos(3), [40_097.0, 40_098.0, 40_099.0]);
        assert_eq!((e.ultimos(HZ * 9).len(), e.ultimos(HZ * 9)[0]), (HZ * 5, 100.0));
    }

    #[test]
    fn un_grito_con_risa_es_felicidad() {
        let m = |t, e| Marca { t, tipo: Tipo::Voz, fuerza: 1.0, emocion: Some(e) };
        let mut l = [m(2.0, Emocion::Grito), m(9.0, Emocion::Grito), m(11.5, Emocion::Risa)];
        juntar(&mut l);
        assert_eq!(l.map(|m| m.emocion.unwrap()), [Emocion::Grito, Emocion::Felicidad, Emocion::Risa]);
    }
}
