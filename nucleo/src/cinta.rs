//! La cinta: los últimos minutos ya comprimidos, en RAM.
//!
//! Los datos viven en bloques grandes que se reciclan. Pedir memoria por cada cuadro
//! (120 por segundo, de tamaños distintos) la fragmenta y termina ocupando casi el doble.

use std::collections::VecDeque;
use std::ops::Deref;
use std::sync::Arc;

/// Un pedazo de un bloque compartido. Copiarlo no copia los datos.
#[derive(Clone, Debug)]
pub struct Datos {
    bloque: Arc<Vec<u8>>,
    desde: usize,
    hasta: usize,
}

impl Deref for Datos {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        &self.bloque[self.desde..self.hasta]
    }
}

impl From<Vec<u8>> for Datos {
    fn from(v: Vec<u8>) -> Self {
        Self { desde: 0, hasta: v.len(), bloque: Arc::new(v) }
    }
}

/// Un cuadro de video o un bloque de audio ya comprimido.
#[derive(Clone, Debug)]
pub struct Paquete {
    pub datos: Datos,
    pub pts: i64,
    pub clave: bool,
}

struct Entrada {
    bloque: u64,
    desde: usize,
    hasta: usize,
    pts: i64,
    clave: bool,
}

pub struct Cinta {
    entradas: VecDeque<Entrada>,
    /// Bloques llenos. El primero lleva el número `primero`.
    cerrados: VecDeque<Arc<Vec<u8>>>,
    primero: u64,
    abierto: Vec<u8>,
    libre: Option<Vec<u8>>,
    bloque: usize,
    largo: i64,
}

impl Cinta {
    /// `bloque` es cuánta memoria se pide de una vez.
    pub fn nueva(largo: i64, bloque: usize) -> Self {
        Self {
            entradas: VecDeque::new(),
            cerrados: VecDeque::new(),
            primero: 0,
            abierto: Vec::with_capacity(bloque),
            libre: None,
            bloque,
            largo,
        }
    }

    /// Memoria ocupada de verdad, incluido lo reservado sin usar.
    pub fn bytes(&self) -> usize {
        self.cerrados.iter().map(|b| b.capacity()).sum::<usize>()
            + self.abierto.capacity()
            + self.libre.as_ref().map_or(0, Vec::capacity)
    }

    /// Tiempo cubierto por la cinta.
    pub fn cubre(&self) -> i64 {
        match (self.entradas.front(), self.entradas.back()) {
            (Some(a), Some(b)) => b.pts - a.pts,
            _ => 0,
        }
    }

    pub fn fin(&self) -> Option<i64> {
        self.entradas.back().map(|p| p.pts)
    }

    pub fn meter(&mut self, datos: &[u8], pts: i64, clave: bool) {
        // Sin un cuadro clave al comienzo no se podría reproducir nada.
        if self.entradas.is_empty() && !clave {
            return;
        }
        if self.abierto.len() + datos.len() > self.abierto.capacity() {
            let nuevo = self.libre.take().filter(|b| b.capacity() >= datos.len());
            let nuevo = nuevo.unwrap_or_else(|| Vec::with_capacity(self.bloque.max(datos.len())));
            self.cerrados.push_back(Arc::new(std::mem::replace(&mut self.abierto, nuevo)));
        }
        let desde = self.abierto.len();
        self.abierto.extend_from_slice(datos);
        let bloque = self.primero + self.cerrados.len() as u64;
        self.entradas.push_back(Entrada { bloque, desde, hasta: self.abierto.len(), pts, clave });
        self.podar(pts - self.largo);
    }

    /// Olvida todo lo grabado. Un clip que se esté escribiendo no se entera.
    pub fn vaciar(&mut self) {
        *self = Self::nueva(self.largo, self.bloque);
    }

    /// Suelta grupos enteros, y solo cuando el siguiente cuadro clave ya cubre el largo pedido.
    fn podar(&mut self, limite: i64) {
        while let Some(i) = self.entradas.iter().skip(1).position(|e| e.clave) {
            if self.entradas[i + 1].pts > limite {
                break;
            }
            self.entradas.drain(..=i);
        }
        let Some(usado) = self.entradas.front().map(|e| e.bloque) else { return };
        while self.primero < usado {
            let Some(viejo) = self.cerrados.pop_front() else { break };
            self.primero += 1;
            // Si un clip todavía lo está escribiendo, se libera solo cuando termine.
            if let Ok(mut b) = Arc::try_unwrap(viejo) {
                if b.capacity() == self.bloque {
                    b.clear();
                    self.libre = Some(b);
                }
            }
        }
    }

    /// Paquetes entre `desde` y `hasta`, empezando en el cuadro clave anterior más cercano.
    /// Solo se copia el bloque que se está llenando.
    pub fn tramo(&self, desde: i64, hasta: i64) -> Vec<Paquete> {
        let antes = self.entradas.partition_point(|e| e.pts <= desde).max(1);
        let inicio = self.entradas.iter().take(antes).rposition(|e| e.clave).unwrap_or(0);
        let mut abierto = None;
        self.entradas
            .iter()
            .skip(inicio)
            .take_while(|e| e.pts <= hasta)
            .map(|e| {
                let bloque = match self.cerrados.get((e.bloque - self.primero) as usize) {
                    Some(b) => b.clone(),
                    None => abierto.get_or_insert_with(|| Arc::new(self.abierto.clone())).clone(),
                };
                Paquete { datos: Datos { bloque, desde: e.desde, hasta: e.hasta }, pts: e.pts, clave: e.clave }
            })
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::SEGUNDO;

    /// Cada cuadro lleva su número, para comprobar que nada se mezcla.
    fn llena(segundos: i64, largo: i64) -> Cinta {
        let mut c = Cinta::nueva(largo * SEGUNDO, 4096);
        for i in 0..segundos * 60 {
            let datos = vec![i as u8; 80 + (i % 40) as usize];
            c.meter(&datos, i * SEGUNDO / 60, i % 60 == 0);
        }
        c
    }

    #[test]
    fn no_crece_sin_limite() {
        let c = llena(600, 30);
        assert!(c.cubre() >= 30 * SEGUNDO);
        assert!(c.cubre() <= 32 * SEGUNDO);
        // 31 s de 100 bytes por cuadro, más unos bloques de margen.
        assert!(c.bytes() < 31 * 60 * 100 + 5 * 4096, "{}", c.bytes());
    }

    #[test]
    fn el_tramo_empieza_en_cuadro_clave_y_trae_los_datos_correctos() {
        let c = llena(60, 30);
        let fin = c.fin().unwrap();
        let t = c.tramo(fin - 10 * SEGUNDO, fin);
        assert!(t[0].clave);
        let dura = t.last().unwrap().pts - t[0].pts;
        assert!((10 * SEGUNDO..=11 * SEGUNDO).contains(&dura));
        for p in &t {
            let i = (p.pts * 60 + SEGUNDO / 2) / SEGUNDO;
            assert_eq!(p.datos.len(), 80 + (i % 40) as usize);
            assert!(p.datos.iter().all(|b| *b == i as u8));
        }
    }

    #[test]
    fn un_clip_sigue_intacto_aunque_la_cinta_avance() {
        let mut c = llena(40, 10);
        let fin = c.fin().unwrap();
        let t = c.tramo(fin - 5 * SEGUNDO, fin);
        let copia: Vec<Vec<u8>> = t.iter().map(|p| p.datos.to_vec()).collect();
        for i in 0..6000 {
            c.meter(&[0xEE; 100], fin + i * SEGUNDO / 60, i % 60 == 0);
        }
        assert!(t.iter().zip(&copia).all(|(p, v)| p.datos[..] == v[..]));
    }

    #[test]
    fn acepta_un_cuadro_mas_grande_que_el_bloque() {
        let mut c = Cinta::nueva(SEGUNDO, 1024);
        c.meter(&[1; 10], 0, true);
        c.meter(&[2; 5000], 1, false);
        c.meter(&[3; 10], 2, false);
        let t = c.tramo(0, 2);
        assert_eq!(t.iter().map(|p| p.datos.len()).collect::<Vec<_>>(), [10, 5000, 10]);
        assert_eq!(t[2].datos[0], 3);
    }

    #[test]
    fn pedir_mas_de_lo_que_hay_da_todo() {
        let c = llena(5, 30);
        assert_eq!(c.tramo(-100 * SEGUNDO, 100 * SEGUNDO).len(), 300);
    }

    #[test]
    fn ignora_lo_que_llega_antes_del_primer_cuadro_clave() {
        let mut c = Cinta::nueva(SEGUNDO, 64);
        c.meter(&[1], 0, false);
        assert!(c.tramo(0, SEGUNDO).is_empty());
    }
}
