//! Clips automáticos: aprende cómo hablas normalmente y avisa cuando reaccionas.

use serde::{Deserialize, Serialize};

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
}

/// Compara el volumen con lo habitual de esa misma fuente, no con un número fijo:
/// así sirve igual para quien habla bajito y para quien siempre habla fuerte.
pub struct Reaccion {
    tipo: Tipo,
    habitual: f32,
    margen: f32,
    minimo: f32,
    seguidos: u8,
    calma: u8,
    activa: bool,
}

impl Reaccion {
    /// `sensibilidad` va de 0 (solo gritos) a 1 (casi cualquier reacción).
    pub fn voz(sensibilidad: f32) -> Self {
        Self::con(Tipo::Voz, -34.0, 13.0 - 7.0 * sensibilidad.clamp(0.0, 1.0), -30.0)
    }

    pub fn juego(sensibilidad: f32) -> Self {
        Self::con(Tipo::Juego, -28.0, 17.0 - 6.0 * sensibilidad.clamp(0.0, 1.0), -18.0)
    }

    fn con(tipo: Tipo, habitual: f32, margen: f32, minimo: f32) -> Self {
        Self { tipo, habitual, margen, minimo, seguidos: 0, calma: 0, activa: false }
    }

    /// Se llama unas 12 veces por segundo con el volumen en dBFS.
    pub fn medir(&mut self, pts: i64, db: f32) -> Option<Momento> {
        let umbral = (self.habitual + self.margen).max(self.minimo);
        if db > -50.0 {
            // Aprende despacio, y más despacio aún durante una reacción.
            let paso = if db > umbral { 0.002 } else { 0.012 };
            self.habitual += (db - self.habitual) * paso;
        }
        if self.activa {
            self.calma = if db < umbral - self.margen / 2.0 { self.calma + 1 } else { 0 };
            if self.calma >= 4 {
                self.activa = false;
                self.seguidos = 0;
            }
            return None;
        }
        self.seguidos = if db >= umbral { self.seguidos + 1 } else { 0 };
        // Dos mediciones seguidas descartan golpes de tecla y clics.
        if self.seguidos < 2 {
            return None;
        }
        self.activa = true;
        self.calma = 0;
        let fuerza = (0.4 + (db - umbral) / 15.0).clamp(0.4, 1.0);
        Some(Momento { pts, tipo: self.tipo, fuerza })
    }
}

/// Un clip que hay que guardar.
#[derive(Clone, Debug, PartialEq)]
pub struct Orden {
    pub desde: i64,
    pub hasta: i64,
    pub momentos: Vec<Momento>,
}

/// Junta reacciones cercanas en un solo clip y espera a que la jugada termine.
pub struct Automatico {
    adelanto: i64,
    cola: i64,
    maximo: i64,
    pendientes: Vec<Momento>,
}

impl Automatico {
    pub fn nuevo(adelanto: i64, cola: i64, maximo: i64) -> Self {
        Self { adelanto, cola, maximo, pendientes: Vec::new() }
    }

    pub fn sumar(&mut self, m: Momento) {
        self.pendientes.push(m);
    }

    pub fn revisar(&mut self, ahora: i64) -> Option<Orden> {
        let primero = self.pendientes.first()?.pts;
        let ultimo = self.pendientes.last()?.pts;
        let desde = primero - self.adelanto;
        let calmado = ahora >= ultimo + self.cola;
        let lleno = ahora - desde >= self.maximo;
        if !calmado && !lleno {
            return None;
        }
        let hasta = (ultimo + self.cola).min(ahora);
        Some(Orden { desde, hasta, momentos: std::mem::take(&mut self.pendientes) })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::SEGUNDO;

    const PASO: i64 = SEGUNDO / 12;

    fn hablar(r: &mut Reaccion, desde: i64, veces: i64, db: f32) -> Vec<Momento> {
        (0..veces).filter_map(|i| r.medir(desde + i * PASO, db + (i % 3) as f32 - 1.0)).collect()
    }

    #[test]
    fn hablar_normal_no_dispara() {
        let mut r = Reaccion::voz(0.5);
        assert!(hablar(&mut r, 0, 2000, -32.0).is_empty());
    }

    #[test]
    fn un_grito_dispara_una_sola_vez() {
        let mut r = Reaccion::voz(0.5);
        hablar(&mut r, 0, 600, -32.0);
        let m = hablar(&mut r, 600 * PASO, 15, -12.0);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].tipo, Tipo::Voz);
        assert!(m[0].fuerza > 0.6);
        hablar(&mut r, 615 * PASO, 30, -40.0);
        assert_eq!(hablar(&mut r, 645 * PASO, 15, -12.0).len(), 1);
    }

    #[test]
    fn se_adapta_a_quien_habla_fuerte() {
        let mut r = Reaccion::voz(0.5);
        hablar(&mut r, 0, 3000, -20.0);
        assert!(hablar(&mut r, 3000 * PASO, 600, -19.0).is_empty());
        assert_eq!(hablar(&mut r, 3600 * PASO, 10, -4.0).len(), 1);
    }

    #[test]
    fn un_golpe_de_tecla_no_dispara() {
        let mut r = Reaccion::voz(0.5);
        hablar(&mut r, 0, 200, -45.0);
        assert!(r.medir(0, -8.0).is_none());
        assert!(r.medir(PASO, -60.0).is_none());
    }

    #[test]
    fn junta_reacciones_cercanas_en_un_clip() {
        let s = SEGUNDO;
        let mut a = Automatico::nuevo(12 * s, 5 * s, 90 * s);
        let m = |t| Momento { pts: t, tipo: Tipo::Voz, fuerza: 1.0 };
        a.sumar(m(100 * s));
        assert!(a.revisar(103 * s).is_none());
        a.sumar(m(104 * s));
        assert!(a.revisar(106 * s).is_none());
        let o = a.revisar(109 * s).unwrap();
        assert_eq!((o.desde, o.hasta, o.momentos.len()), (88 * s, 109 * s, 2));
        assert!(a.revisar(200 * s).is_none());
    }

    #[test]
    fn nunca_pasa_del_maximo() {
        let s = SEGUNDO;
        let mut a = Automatico::nuevo(10 * s, 5 * s, 60 * s);
        for t in (100..).step_by(3) {
            a.sumar(Momento { pts: t * s, tipo: Tipo::Voz, fuerza: 1.0 });
            if let Some(o) = a.revisar(t * s) {
                assert!(o.hasta - o.desde <= 63 * s);
                return;
            }
            assert!(t < 200);
        }
    }
}
