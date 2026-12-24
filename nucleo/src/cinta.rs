//! La cinta: los últimos minutos ya comprimidos, en RAM.

use std::collections::VecDeque;
use std::sync::Arc;

/// Un cuadro de video o un bloque de audio ya comprimido.
/// `Arc` permite guardar un clip sin copiar los datos ni frenar la grabación.
#[derive(Clone, Debug)]
pub struct Paquete {
    pub datos: Arc<[u8]>,
    pub pts: i64,
    pub clave: bool,
}

pub struct Cinta {
    paquetes: VecDeque<Paquete>,
    largo: i64,
    bytes: usize,
}

impl Cinta {
    pub fn nueva(largo: i64) -> Self {
        Self { paquetes: VecDeque::new(), largo, bytes: 0 }
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// Tiempo cubierto por la cinta.
    pub fn cubre(&self) -> i64 {
        match (self.paquetes.front(), self.paquetes.back()) {
            (Some(a), Some(b)) => b.pts - a.pts,
            _ => 0,
        }
    }

    pub fn fin(&self) -> Option<i64> {
        self.paquetes.back().map(|p| p.pts)
    }

    pub fn meter(&mut self, p: Paquete) {
        // Sin un cuadro clave al comienzo no se podría reproducir nada.
        if self.paquetes.is_empty() && !p.clave {
            return;
        }
        self.bytes += p.datos.len();
        self.paquetes.push_back(p);
        self.podar();
    }

    /// Suelta grupos enteros, y solo cuando el siguiente cuadro clave ya cubre el largo pedido.
    fn podar(&mut self) {
        let Some(fin) = self.fin() else { return };
        let limite = fin - self.largo;
        loop {
            let siguiente = self
                .paquetes
                .iter()
                .enumerate()
                .skip(1)
                .find(|(_, p)| p.clave)
                .map(|(i, p)| (i, p.pts));
            match siguiente {
                Some((i, pts)) if pts <= limite => {
                    for viejo in self.paquetes.drain(..i) {
                        self.bytes -= viejo.datos.len();
                    }
                }
                _ => break,
            }
        }
    }

    /// Paquetes entre `desde` y `hasta`, empezando en el cuadro clave anterior más cercano.
    pub fn tramo(&self, desde: i64, hasta: i64) -> Vec<Paquete> {
        let inicio = self
            .paquetes
            .iter()
            .enumerate()
            .take_while(|(i, p)| *i == 0 || p.pts <= desde)
            .filter(|(_, p)| p.clave)
            .map(|(i, _)| i)
            .last()
            .unwrap_or(0);
        self.paquetes
            .iter()
            .skip(inicio)
            .take_while(|p| p.pts <= hasta)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::SEGUNDO;

    fn llena(segundos: i64, largo: i64) -> Cinta {
        let mut c = Cinta::nueva(largo * SEGUNDO);
        for i in 0..segundos * 60 {
            c.meter(Paquete { datos: vec![0u8; 100].into(), pts: i * SEGUNDO / 60, clave: i % 60 == 0 });
        }
        c
    }

    #[test]
    fn no_crece_sin_limite() {
        let c = llena(600, 30);
        assert!(c.cubre() >= 30 * SEGUNDO);
        assert!(c.cubre() <= 32 * SEGUNDO);
        assert_eq!(c.bytes(), c.paquetes.len() * 100);
    }

    #[test]
    fn el_tramo_empieza_en_cuadro_clave() {
        let c = llena(60, 30);
        let fin = c.fin().unwrap();
        let t = c.tramo(fin - 10 * SEGUNDO, fin);
        assert!(t[0].clave);
        let dura = t.last().unwrap().pts - t[0].pts;
        assert!((10 * SEGUNDO..=11 * SEGUNDO).contains(&dura));
    }

    #[test]
    fn pedir_mas_de_lo_que_hay_da_todo() {
        let c = llena(5, 30);
        assert_eq!(c.tramo(-100 * SEGUNDO, 100 * SEGUNDO).len(), 300);
    }

    #[test]
    fn ignora_lo_que_llega_antes_del_primer_cuadro_clave() {
        let mut c = Cinta::nueva(SEGUNDO);
        c.meter(Paquete { datos: vec![1].into(), pts: 0, clave: false });
        assert_eq!(c.bytes(), 0);
        assert!(c.tramo(0, SEGUNDO).is_empty());
    }
}
