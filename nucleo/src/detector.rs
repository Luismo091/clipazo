//! Reacciones: aprende cómo hablas normalmente y avisa cuando te emocionas.
//!
//! No alcanza con el volumen. Muchos micrófonos con reducción de ruido entregan casi el
//! mismo volumen al hablar y al gritar, así que también se mira el brillo de la voz:
//! al gritar suben los agudos. Todo se compara con lo habitual de esa misma persona.

use crate::audio::{nivel_db, Muestra};
use crate::emocion::{reconocer, tono, Eco, Emocion, VISTAZO};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    /// Un grito, una risa, una celebración en el micrófono.
    Voz,
    /// El juego subió de golpe de volumen.
    Juego,
    /// El jugador presionó la tecla de marcar.
    Marca,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Momento {
    pub pts: i64,
    pub tipo: Tipo,
    /// De 0 a 1.
    pub fuerza: f32,
    /// Qué fue, si lo hizo la voz.
    pub emocion: Option<Emocion>,
}

/// Mediciones por segundo: cuatro bloques de AAC cada una.
pub const POR_SEGUNDO: f32 = 48_000.0 / 4096.0;

/// Media y variación de algo que cambia despacio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Habitual {
    media: f32,
    varianza: f32,
    /// Mediciones vistas.
    vistas: f32,
}

impl Habitual {
    fn aprender(&mut self, x: f32, memoria: f32, peso: f32) {
        // Un grito no debe correr la idea de "normal": se recorta antes de sumarlo.
        let x = if self.vistas > 40.0 { x.clamp(self.media - 2.5 * self.desvio(1.0), self.media + 2.5 * self.desvio(1.0)) } else { x };
        self.vistas = (self.vistas + peso).min(memoria);
        let a = peso / self.vistas.max(1.0);
        let d = x - self.media;
        self.media += a * d;
        self.varianza = (1.0 - a) * (self.varianza + a * d * d);
    }

    fn desvio(&self, minimo: f32) -> f32 {
        self.varianza.max(0.0).sqrt().max(minimo)
    }

    /// Cuántas veces la variación normal se aleja `x` de lo habitual.
    fn lejos(&self, x: f32, minimo: f32) -> f32 {
        (x - self.media) / self.desvio(minimo)
    }
}

/// Lo que se sabe de la voz del jugador. Se conserva entre partidas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Perfil {
    volumen: Habitual,
    brillo: Habitual,
    /// En semitonos. Los perfiles anteriores no lo traen.
    #[serde(default)]
    tono: Habitual,
}

impl Perfil {
    /// Unos ocho segundos de voz alcanzan para empezar.
    const CONOCIDA: f32 = 8.0 * POR_SEGUNDO;
    /// Recuerda los últimos tres minutos de voz, sin contar los silencios.
    const MEMORIA: f32 = 180.0 * POR_SEGUNDO;

    /// De 0 a 1. Hasta llegar a 1 no se avisa ninguna reacción.
    pub fn conocida(&self) -> f32 {
        (self.volumen.vistas / Self::CONOCIDA).min(1.0)
    }

    /// El tono con el que habla, cuando ya se oyó unos segundos.
    pub fn tono(&self) -> Option<f32> {
        (self.tono.vistas > 3.0 * POR_SEGUNDO).then_some(self.tono.media)
    }
}

/// Mediciones que se miran juntas: casi un segundo.
const VENTANA: usize = 10;
/// De esas, cuántas deben tener voz. Descarta teclas, clics y golpes.
const CON_VOZ: usize = 6;
/// A partir de aquí una reacción se anota en la línea de tiempo.
const NOTORIO: f32 = 2.4;
/// Lo que separa una reacción notoria de la más fuerte.
const RECORRIDO: f32 = 3.2;

fn fuerza(puntos: f32) -> f32 {
    (0.3 + 0.7 * (puntos - NOTORIO) / RECORRIDO).clamp(0.3, 1.0)
}

pub struct Voz {
    pub perfil: Perfil,
    ruido: f32,
    ultimas: VecDeque<Option<(f32, f32)>>,
    /// Dónde empezó la reacción y su punto más alto.
    activa: Option<(i64, f32)>,
    seguidas: u8,
    calma: u8,
}

impl Voz {
    pub fn nueva(perfil: Perfil) -> Self {
        Self { perfil, ruido: -60.0, ultimas: VecDeque::new(), activa: None, seguidas: 0, calma: 0 }
    }

    /// Volumen y brillo de cada medición. Devuelve la reacción cuando termina, con su fuerza máxima.
    pub fn medir(&mut self, pts: i64, db: f32, brillo: f32) -> Option<Momento> {
        // El ruido de fondo se sigue aparte, para no confundirlo con hablar bajito.
        self.ruido = if db < self.ruido { db.max(-75.0) } else { (self.ruido + 0.4 / POR_SEGUNDO).min(-30.0) };
        let hay_voz = db > (self.ruido + 12.0).max(-52.0);
        self.ultimas.push_back(hay_voz.then_some((db, brillo)));
        if self.ultimas.len() > VENTANA {
            self.ultimas.pop_front();
        }
        let puntos = self.puntuar(hay_voz);

        if puntos > NOTORIO {
            self.seguidas += 1;
            self.calma = 0;
            if let Some((_, maximo)) = &mut self.activa {
                *maximo = maximo.max(puntos);
            } else if self.seguidas >= 2 {
                // La ventana ya lleva un rato oyendo el grito cuando se decide.
                self.activa = Some((pts - (CON_VOZ as f32 / POR_SEGUNDO * 1e7) as i64, puntos));
            }
        } else {
            self.seguidas = 0;
            self.calma = self.calma.saturating_add(1);
        }
        let (inicio, maximo) = self.activa?;
        let larga = pts - inicio > 4 * crate::SEGUNDO;
        if self.calma < 6 && !larga {
            return None;
        }
        self.activa = None;
        self.seguidas = 0;
        Some(Momento { pts: inicio, tipo: Tipo::Voz, fuerza: fuerza(maximo), emocion: None })
    }

    fn hay_voz(&self) -> bool {
        self.ultimas.back().is_some_and(Option::is_some)
    }

    fn puntuar(&mut self, hay_voz: bool) -> f32 {
        let voz: Vec<(f32, f32)> = self.ultimas.iter().flatten().copied().collect();
        if voz.len() < CON_VOZ {
            return 0.0;
        }
        let n = voz.len() as f32;
        let volumen = voz.iter().map(|v| v.0).sum::<f32>() / n;
        let brillo = voz.iter().map(|v| v.1).sum::<f32>() / n;
        let p = &mut self.perfil;
        let conocida = p.conocida() >= 1.0;
        let (v, b) = (p.volumen.lejos(volumen, 2.0), p.brillo.lejos(brillo, 1.5));
        // Agudos sin volumen es un soplido o una "s"; volumen sin agudos, un golpe al micrófono.
        let puntos = if v > 0.6 && b > -1.0 { (v + b.clamp(-1.0, 4.0)) / std::f32::consts::SQRT_2 } else { 0.0 };
        if hay_voz {
            let peso = if conocida && puntos > NOTORIO { 0.1 } else { 1.0 };
            p.volumen.aprender(volumen, Perfil::MEMORIA, peso);
            p.brillo.aprender(brillo, Perfil::MEMORIA, peso);
        }
        if conocida { puntos } else { 0.0 }
    }
}

/// La acción del juego: tiroteos, explosiones, finales de ronda.
pub struct Accion {
    normal: Habitual,
    cerca: VecDeque<f32>,
    calma: u8,
}

impl Default for Accion {
    fn default() -> Self {
        Self { normal: Habitual::default(), cerca: VecDeque::new(), calma: u8::MAX }
    }
}

impl Accion {
    pub fn medir(&mut self, pts: i64, db: f32) -> Option<Momento> {
        self.cerca.push_back(db.max(-70.0));
        if self.cerca.len() > 5 {
            self.cerca.pop_front();
        }
        let ahora = self.cerca.iter().sum::<f32>() / self.cerca.len() as f32;
        // Menús callados y pantallas de carga no cuentan como lo normal del juego.
        if ahora < -55.0 {
            self.calma = self.calma.saturating_add(1);
            return None;
        }
        let puntos = self.normal.lejos(ahora, 3.0);
        let listo = self.normal.vistas > 20.0 * POR_SEGUNDO;
        self.normal.aprender(ahora, 240.0 * POR_SEGUNDO, 1.0);
        if !listo || puntos < 1.6 || ahora < -34.0 {
            self.calma = self.calma.saturating_add(1);
            return None;
        }
        // Un tiroteo entero es un solo momento.
        let nuevo = self.calma > (3.0 * POR_SEGUNDO) as u8;
        self.calma = 0;
        nuevo.then(|| Momento { pts, tipo: Tipo::Juego, fuerza: (0.3 + 0.35 * (puntos - 1.6)).clamp(0.3, 1.0), emocion: None })
    }
}

/// Volumen de cada fuente en un instante, para dibujar la línea de tiempo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nivel {
    pub pts: i64,
    pub voz: f32,
    pub juego: f32,
}

/// Escucha las dos fuentes a la vez.
pub struct Oido {
    pub voz: Voz,
    accion: Accion,
    eco: Eco,
    frase: Option<Frase>,
    callado: u8,
}

struct Frase {
    inicio: i64,
    /// Lo más fuerte que sonó, en decibeles.
    tope: f32,
    /// Ya salió como reacción.
    contada: bool,
}

/// Una risa o un susto que no llegaron a gritos: se dibujan, pero solo guardan un clip junto a la acción.
const SUAVE: f32 = 0.45;

impl Oido {
    pub fn nuevo(perfil: Perfil) -> Self {
        Self { voz: Voz::nueva(perfil), accion: Accion::default(), eco: Eco::default(), frase: None, callado: 0 }
    }

    pub fn oir(&mut self, pts: i64, equipo: &[Muestra], micro: &[Muestra]) -> (Nivel, Vec<Momento>) {
        let nivel = Nivel { pts, voz: nivel_db(micro), juego: nivel_db(equipo) };
        self.eco.oir(micro);
        let fuerte = self.voz.medir(pts, nivel.voz, brillo(micro));
        let hay_voz = self.voz.hay_voz();
        if hay_voz {
            if let Some(t) = tono(&self.eco.ultimos(VISTAZO)) {
                let peso = if self.voz.activa.is_some() { 0.1 } else { 1.0 };
                self.voz.perfil.tono.aprender(t, Perfil::MEMORIA, peso);
            }
        }
        let suave = self.seguir_frase(&nivel, hay_voz, fuerte.is_some());
        let voz = fuerte.and_then(|m| Some(Momento { emocion: Some(self.que_fue(m.pts, pts)?), ..m })).or(suave);
        (nivel, voz.into_iter().chain(self.accion.medir(pts, nivel.juego)).collect())
    }

    /// Nada si lo que sonó no era una voz.
    fn que_fue(&self, desde: i64, hasta: i64) -> Option<Emocion> {
        let segundos = crate::a_segundos(hasta - desde) + 0.4;
        reconocer(&self.eco.ultimos((segundos * crate::emocion::HZ as f64) as usize), self.voz.perfil.tono())
    }

    /// Al terminar cada frase busca lo que el volumen y el brillo no alcanzaron a decir.
    fn seguir_frase(&mut self, n: &Nivel, hay_voz: bool, conto: bool) -> Option<Momento> {
        self.callado = if hay_voz { 0 } else { self.callado.saturating_add(1) };
        if hay_voz && self.frase.is_none() {
            self.frase = Some(Frase { inicio: n.pts, tope: n.voz, contada: false });
        }
        let f = self.frase.as_mut()?;
        f.tope = f.tope.max(n.voz);
        f.contada |= conto || self.voz.activa.is_some();
        if self.callado < 4 && n.pts - f.inicio < 4 * crate::SEGUNDO {
            return None;
        }
        let f = self.frase.take().filter(|f| !f.contada && self.voz.perfil.conocida() >= 1.0)?;
        // Las sílabas más fuertes pasan un poco del promedio aunque nadie grite.
        let alza = self.voz.perfil.volumen.lejos(f.tope - 3.0, 2.0);
        let emocion = self.que_fue(f.inicio, n.pts)?;
        let fuerza = match emocion {
            Emocion::Risa => fuerza(alza).min(SUAVE),
            Emocion::Sorpresa if alza > 0.5 => fuerza(alza).min(SUAVE),
            Emocion::Grito if alza > 2.0 => fuerza(alza),
            _ => return None,
        };
        Some(Momento { pts: f.inicio, tipo: Tipo::Voz, fuerza, emocion: Some(emocion) })
    }
}

/// Cuánta energía hay en los agudos, en decibeles frente al total.
pub fn brillo(m: &[Muestra]) -> f32 {
    let (mut total, mut agudos, mut antes) = (1e-9f64, 1e-12f64, 0.0f64);
    for x in m {
        let v = (x[0] + x[1]) as f64;
        total += v * v;
        agudos += (v - antes) * (v - antes);
        antes = v;
    }
    (10.0 * (agudos / total).log10()) as f32
}

/// Un clip que hay que guardar.
#[derive(Clone, Debug, PartialEq)]
pub struct Orden {
    pub desde: i64,
    pub hasta: i64,
}

/// Qué merece un clip y cuándo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Criterio {
    pub voz: bool,
    pub juego: bool,
    pub sensibilidad: f32,
}

/// Junta reacciones cercanas en un solo clip y espera a que la jugada termine.
pub struct Automatico {
    adelanto: i64,
    cola: i64,
    maximo: i64,
    pendientes: Vec<i64>,
    ultima_accion: Option<i64>,
}

impl Automatico {
    pub fn nuevo(adelanto: i64, cola: i64, maximo: i64) -> Self {
        Self { adelanto, cola, maximo, pendientes: Vec::new(), ultima_accion: None }
    }

    /// Las marcas del jugador siempre valen; lo demás, solo si es claro. Devuelve si va a haber clip.
    pub fn oir(&mut self, m: Momento, c: &Criterio) -> bool {
        let s = c.sensibilidad.clamp(0.0, 1.0);
        let vale = match m.tipo {
            Tipo::Marca => true,
            Tipo::Voz => {
                // Una reacción justo después de la acción convence con menos.
                let cerca = self.ultima_accion.is_some_and(|t| (m.pts - t).abs() < 8 * crate::SEGUNDO);
                c.voz && m.fuerza >= 0.74 - 0.38 * s - if cerca { 0.12 } else { 0.0 }
            }
            Tipo::Juego => {
                self.ultima_accion = Some(m.pts);
                c.juego && m.fuerza >= 1.0 - 0.4 * s
            }
        };
        // Una reacción cerca de otra que ya valió alarga el clip aunque sea suave.
        let sigue = m.tipo == Tipo::Voz && self.pendientes.last().is_some_and(|t| (m.pts - t).abs() < self.cola);
        if vale || sigue {
            self.pendientes.push(m.pts);
        }
        vale
    }

    pub fn revisar(&mut self, ahora: i64) -> Option<Orden> {
        let ultimo = self.pendientes.iter().max()?;
        let calmado = ahora >= ultimo + self.cola;
        let lleno = ahora - (self.pendientes.iter().min()? - self.adelanto) >= self.maximo;
        if calmado || lleno { self.cerrar(ahora) } else { None }
    }

    /// Lo que haya pendiente, sin esperar más: el juego se está cerrando.
    pub fn cerrar(&mut self, ahora: i64) -> Option<Orden> {
        let (primero, ultimo) = (*self.pendientes.iter().min()?, *self.pendientes.iter().max()?);
        self.pendientes.clear();
        Some(Orden { desde: primero - self.adelanto, hasta: (ultimo + self.cola).min(ahora) })
    }

    /// El jugador ya guardó ese tramo con su tecla: no hace falta otro clip igual.
    pub fn ya_guardado(&mut self, desde: i64, hasta: i64) {
        self.pendientes.retain(|t| !(desde..=hasta).contains(t));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::SEGUNDO;

    const PASO: i64 = 4096 * SEGUNDO / 48_000;

    /// Azar repetible.
    struct Dado(u64);

    impl Dado {
        fn parejo(&mut self) -> f32 {
            self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }

        fn normal(&mut self) -> f32 {
            (0..12).map(|_| self.parejo()).sum::<f32>() - 6.0
        }
    }

    struct Escena {
        voz: Voz,
        dado: Dado,
        t: i64,
        hubo: Vec<Momento>,
    }

    impl Escena {
        fn nueva(perfil: Perfil) -> Self {
            Self { voz: Voz::nueva(perfil), dado: Dado(7), t: 0, hubo: vec![] }
        }

        fn callar(&mut self, segundos: f32, ruido: f32) -> &mut Self {
            for _ in 0..(segundos * POR_SEGUNDO) as i64 {
                self.t += PASO;
                let r = ruido + self.dado.normal();
                self.hubo.extend(self.voz.medir(self.t, r, -6.0));
            }
            self
        }

        /// Frases con sílabas, y una emoción que cambia de una frase a otra.
        fn hablar(&mut self, segundos: f32, db: f32, brillo: f32, ruido: f32) -> &mut Self {
            let mut falta = segundos;
            while falta > 0.0 {
                let (dura, animo) = (1.0 + 2.0 * self.dado.parejo(), 1.5 * self.dado.normal());
                for i in 0..(dura * POR_SEGUNDO) as i64 {
                    self.t += PASO;
                    let silaba = if i % 4 == 3 { -7.0 } else { 0.0 };
                    let v = db + animo + silaba + 2.0 * self.dado.normal();
                    let b = brillo + 1.8 * self.dado.normal();
                    self.hubo.extend(self.voz.medir(self.t, v.min(-2.0), b));
                }
                self.callar(0.6, ruido);
                falta -= dura;
            }
            self
        }

        fn claras(&self) -> usize {
            let c = Criterio { voz: true, juego: false, sensibilidad: 0.5 };
            self.hubo.iter().filter(|m| Automatico::nuevo(0, 0, 0).oir(**m, &c)).count()
        }
    }

    #[test]
    fn las_primeras_frases_no_son_gritos() {
        // Micrófono con reducción de ruido: silencio total y de pronto voz a -14 dB.
        let mut e = Escena::nueva(Perfil::default());
        for _ in 0..12 {
            e.callar(20.0, -91.0).hablar(3.0, -14.0, -20.0, -91.0);
        }
        assert_eq!(e.claras(), 0, "{:?}", e.hubo);
    }

    #[test]
    fn el_ruido_de_fondo_no_borra_lo_aprendido() {
        for ruido in [-60.0, -48.0, -42.0] {
            let mut e = Escena::nueva(Perfil::default());
            e.hablar(40.0, -24.0, -18.0, ruido);
            e.hubo.clear();
            for _ in 0..40 {
                e.callar(20.0, ruido).hablar(4.0, -24.0, -18.0, ruido);
            }
            assert!(e.claras() <= 1, "ruido {ruido}: {:?}", e.hubo);
        }
    }

    #[test]
    fn oye_un_grito_aunque_el_microfono_comprima() {
        // Al gritar solo sube 5 dB, pero la voz se vuelve mucho más brillante.
        let mut e = Escena::nueva(Perfil::default());
        e.hablar(60.0, -14.0, -20.0, -91.0);
        e.hubo.clear();
        for _ in 0..10 {
            e.callar(8.0, -91.0).hablar(6.0, -14.0, -20.0, -91.0).hablar(1.0, -8.0, -12.0, -91.0);
        }
        assert!((9..=12).contains(&e.claras()), "{} de 10", e.claras());
    }

    #[test]
    fn oye_un_grito_de_volumen_en_un_microfono_normal() {
        let mut e = Escena::nueva(Perfil::default());
        e.hablar(60.0, -32.0, -20.0, -60.0);
        e.hubo.clear();
        for _ in 0..10 {
            e.callar(8.0, -60.0).hablar(6.0, -32.0, -20.0, -60.0).hablar(1.0, -17.0, -17.0, -60.0);
        }
        assert!((9..=12).contains(&e.claras()), "{} de 10", e.claras());
    }

    #[test]
    fn teclas_y_golpes_no_cuentan() {
        let mut e = Escena::nueva(Perfil::default());
        e.hablar(60.0, -30.0, -20.0, -60.0);
        e.hubo.clear();
        for i in 0..3000i64 {
            e.t += PASO;
            let db = if i % 5 == 0 { -10.0 } else { -60.0 };
            e.hubo.extend(e.voz.medir(e.t, db, -3.0));
        }
        assert!(e.hubo.is_empty());
    }

    #[test]
    fn la_fuerza_es_la_del_punto_mas_alto() {
        let mut e = Escena::nueva(Perfil::default());
        e.hablar(60.0, -30.0, -20.0, -60.0);
        e.hubo.clear();
        for i in 0..24 {
            e.t += PASO;
            e.hubo.extend(e.voz.medir(e.t, -22.0 + i as f32 * 0.7, -17.0 + i as f32 * 0.3));
        }
        e.callar(2.0, -60.0);
        assert_eq!(e.hubo.len(), 1);
        assert!(e.hubo[0].fuerza > 0.8, "{:?}", e.hubo);
    }

    /// Sonido de verdad a 48 kHz: armónicos con ese tono, o ruido si es cero.
    fn sonido(segundos: f32, hz: f32, db: f32, volumen: impl Fn(f32) -> f32) -> Vec<Muestra> {
        let mut dado = Dado(5);
        (0..(segundos * 48_000.0) as usize)
            .map(|i| {
                let t = i as f32 / 48_000.0;
                let v = if hz == 0.0 { 2.0 * dado.parejo() - 1.0 } else { (1..=8).map(|k| (std::f32::consts::TAU * hz * k as f32 * t).sin() / k as f32).sum() };
                [v * volumen(t) * 10f32.powf(db / 20.0); 2]
            })
            .collect()
    }

    /// Oye varios sonidos seguidos con un segundo de silencio entre ellos.
    fn reacciones(oido: &mut Oido, sonidos: &[Vec<Muestra>]) -> Vec<Momento> {
        let todo: Vec<Muestra> = sonidos.iter().flat_map(|s| s.iter().copied().chain(vec![[0.0; 2]; 96_000])).collect();
        todo.chunks(4096).enumerate().flat_map(|(i, c)| oido.oir(i as i64 * PASO, &[], c).1).collect()
    }

    #[test]
    fn dice_que_fue_cada_reaccion() {
        let silabas = |t: f32| if t % 0.31 < 0.2 { 1.0 } else { 0.15 };
        let risa = |t: f32| if t % 0.2 < 0.09 { 1.0 } else { 0.0 };
        let mut o = Oido::nuevo(Perfil::default());
        assert!(reacciones(&mut o, &[sonido(20.0, 120.0, -26.0, silabas)]).is_empty());
        assert!((o.voz.perfil.tono().unwrap() - 13.5).abs() < 1.0);
        let r = reacciones(&mut o, &[sonido(1.5, 0.0, -6.0, |_| 1.0), sonido(1.4, 260.0, -12.0, |_| 1.0), sonido(1.6, 250.0, -27.0, risa)]);
        let r: Vec<_> = r.iter().map(|m| (m.emocion, m.fuerza > SUAVE)).collect();
        // El soplido no cuenta, el grito vale un clip y la risa normal solo se dibuja.
        assert_eq!(r, [(Some(Emocion::Grito), true), (Some(Emocion::Risa), false)]);
    }

    #[test]
    #[ignore = "mide tiempo"]
    fn oir_cuesta_microsegundos() {
        let x = sonido(60.0, 150.0, -26.0, |t| if t % 0.3 < 0.2 && t % 4.0 < 3.0 { 1.0 } else { 0.05 });
        let (mut o, reloj) = (Oido::nuevo(Perfil::default()), std::time::Instant::now());
        x.chunks(4096).enumerate().for_each(|(i, c)| drop(o.oir(i as i64 * PASO, c, c)));
        let cada = reloj.elapsed().as_micros() as f32 / (60.0 * POR_SEGUNDO);
        println!("{cada:.1} µs por medición, {:.3} % de un núcleo", cada * POR_SEGUNDO / 1e4);
        assert!(cada < 3000.0);
    }

    #[test]
    fn un_tiroteo_es_un_solo_momento() {
        let (mut a, mut d, mut hubo) = (Accion::default(), Dado(3), vec![]);
        for i in 0..1200i64 {
            let tiros = (800..860).contains(&i);
            hubo.extend(a.medir(i * PASO, if tiros { -12.0 } else { -33.0 } + 2.0 * d.normal()));
        }
        assert_eq!(hubo.len(), 1, "{hubo:?}");
        assert!((hubo[0].pts / PASO - 800).abs() < 8);
    }

    fn grito(t: i64, fuerza: f32) -> Momento {
        Momento { pts: t * SEGUNDO, tipo: Tipo::Voz, fuerza, emocion: None }
    }

    const NORMAL: Criterio = Criterio { voz: true, juego: false, sensibilidad: 0.5 };

    #[test]
    fn junta_reacciones_cercanas_en_un_clip() {
        let s = SEGUNDO;
        let mut a = Automatico::nuevo(12 * s, 5 * s, 90 * s);
        assert!(a.oir(grito(100, 1.0), &NORMAL));
        assert!(a.revisar(103 * s).is_none());
        // Suave, pero pegada a la anterior.
        assert!(!a.oir(grito(104, 0.3), &NORMAL));
        assert!(a.revisar(106 * s).is_none());
        assert_eq!(a.revisar(109 * s), Some(Orden { desde: 88 * s, hasta: 109 * s }));
        assert!(a.revisar(200 * s).is_none());
    }

    #[test]
    fn la_accion_del_juego_ayuda_a_decidir() {
        let mut a = Automatico::nuevo(0, SEGUNDO, 90 * SEGUNDO);
        assert!(!a.oir(grito(100, 0.48), &NORMAL));
        a.oir(Momento { pts: 197 * SEGUNDO, tipo: Tipo::Juego, fuerza: 0.6, emocion: None }, &NORMAL);
        assert!(a.oir(grito(200, 0.48), &NORMAL));
        assert!(!a.oir(grito(300, 1.0), &Criterio { voz: false, ..NORMAL }));
    }

    #[test]
    fn no_repite_lo_que_ya_guardaste() {
        let mut a = Automatico::nuevo(12 * SEGUNDO, 5 * SEGUNDO, 90 * SEGUNDO);
        a.oir(grito(100, 1.0), &NORMAL);
        a.ya_guardado(72 * SEGUNDO, 102 * SEGUNDO);
        assert!(a.revisar(200 * SEGUNDO).is_none());
    }

    #[test]
    fn nunca_pasa_del_maximo() {
        let s = SEGUNDO;
        let mut a = Automatico::nuevo(10 * s, 5 * s, 60 * s);
        for t in (100..200).step_by(3) {
            a.oir(grito(t, 1.0), &NORMAL);
            if let Some(o) = a.revisar(t * s) {
                assert!(o.hasta - o.desde <= 63 * s);
                return;
            }
        }
        panic!("nunca cerró el clip");
    }
}
