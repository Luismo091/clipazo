//! Una partida: las cintas de video y sonido, y cómo se guarda un clip.

use crate::captura::{self, Destino};
use crate::codificador::Aac;
use crate::{sonido, ventanas};
use anyhow::{bail, Context, Result};
use clipazo_nucleo::ajustes::Ajustes;
use clipazo_nucleo::biblioteca::{escribir_ficha, Ficha, Marca, Onda};
use clipazo_nucleo::cinta::Cinta;
use clipazo_nucleo::detector::{Momento, Nivel, Perfil, Tipo};
use clipazo_nucleo::emocion::juntar;
use clipazo_nucleo::mp4::{escribir, Audio, Video};
use clipazo_nucleo::{a_segundos, SEGUNDO};
use std::collections::VecDeque;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

pub struct Cintas {
    pub video: Cinta,
    /// Mezcla, equipo y micrófono.
    pub audio: [Cinta; 3],
    pub config_aac: Vec<u8>,
    pub sps: Vec<u8>,
    pub pps: Vec<u8>,
    pub ancho: u32,
    pub alto: u32,
    pub fps: u32,
    pub cuadros: u64,
    pub perdidos: u64,
    pub codificador: String,
    pub fallo: Option<String>,
    /// Volumen reciente, para dibujar la cinta.
    pub niveles: VecDeque<Nivel>,
    /// Reacciones y marcas recientes, para todos los clips que se guarden.
    pub momentos: VecDeque<Momento>,
    /// El jugador está en el juego y no en otra ventana.
    pub al_frente: bool,
    /// Algo que el jugador debería saber de esta grabación.
    pub nota: Option<String>,
}

impl Cintas {
    /// Vacías, para recordar esos segundos.
    pub fn nuevas(segundos: u32, fps: u32) -> Self {
        // Un poco más de lo pedido, porque los clips empiezan en un cuadro clave.
        let largo = (segundos as i64 + 1) * SEGUNDO;
        Self {
            video: Cinta::nueva(largo, 2 << 20),
            audio: std::array::from_fn(|_| Cinta::nueva(largo + SEGUNDO, 256 << 10)),
            config_aac: vec![],
            sps: vec![],
            pps: vec![],
            ancho: 0,
            alto: 0,
            fps,
            cuadros: 0,
            perdidos: 0,
            codificador: String::new(),
            fallo: None,
            niveles: VecDeque::new(),
            momentos: VecDeque::new(),
            al_frente: true,
            nota: None,
        }
    }

    /// Lo que ocupan en la RAM.
    pub fn bytes(&self) -> usize {
        self.video.bytes() + self.audio.iter().map(Cinta::bytes).sum::<usize>()
    }

    pub fn anotar_nivel(&mut self, n: Nivel) {
        self.niveles.push_back(n);
        // Unos diez minutos, lo máximo que dura la cinta.
        if self.niveles.len() > 7200 {
            self.niveles.pop_front();
        }
    }

    pub fn anotar_momento(&mut self, m: Momento) {
        self.momentos.push_back(m);
        if self.momentos.len() > 400 {
            self.momentos.pop_front();
        }
    }

    /// Lo que se dibuja en la línea de tiempo: todas tus reacciones y lo más fuerte del juego.
    fn destacados(&self, desde: i64, hasta: i64) -> Vec<Momento> {
        let dentro = self.momentos.iter().filter(|m| (desde..=hasta).contains(&m.pts)).copied();
        let (mut juego, mut resto): (Vec<_>, Vec<_>) = dentro.partition(|m| m.tipo == Tipo::Juego);
        juego.sort_by(|a, b| b.fuerza.total_cmp(&a.fuerza));
        resto.extend(juego.into_iter().take(5));
        resto.sort_by_key(|m| m.pts);
        resto
    }
}

pub struct Guardado {
    pub ruta: PathBuf,
    pub segundos: f64,
    pub bytes: u64,
    pub tardo_ms: u128,
}

pub struct Sesion {
    pub cintas: Arc<Mutex<Cintas>>,
    parar: Arc<AtomicBool>,
    hilos: Vec<JoinHandle<()>>,
}

impl Sesion {
    pub fn iniciar(destino: Destino, a: &Ajustes, voz: Arc<Mutex<Perfil>>, momentos: Sender<Momento>) -> Result<Self> {
        let cintas = Arc::new(Mutex::new(Cintas::nuevas(a.captura.memoria, a.captura.fps)));
        let parar = Arc::new(AtomicBool::new(false));
        let mut hilos =
            sonido::iniciar(parar.clone(), cintas.clone(), a.captura.microfono, voz, momentos)?;
        let (alto, c) = (parar.clone(), cintas.clone());
        let ajustes = a.captura.clone();
        hilos.push(std::thread::Builder::new().name("captura".into()).spawn(move || {
            if let Err(e) = captura::grabar(destino, &ajustes, &alto, c.clone()) {
                c.lock().unwrap().fallo = Some(format!("{e:#}"));
            }
        })?);
        Ok(Self { cintas, parar, hilos })
    }

    pub fn fallo(&self) -> Option<String> {
        self.cintas.lock().unwrap().fallo.clone()
    }
}

impl Drop for Sesion {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
        for h in self.hilos.drain(..) {
            let _ = h.join();
        }
    }
}

/// Guarda un tramo de la cinta. La grabación sigue mientras se escribe el archivo.
pub fn guardar(
    cintas: &Mutex<Cintas>,
    carpeta: &Path,
    juego: &str,
    (desde, hasta): (i64, i64),
    automatico: bool,
) -> Result<Guardado> {
    let reloj = Instant::now();
    let (video, audio, config, sps, pps, ancho, alto, fps) = {
        let c = cintas.lock().unwrap();
        // Solo copia referencias, así que el candado dura muy poco.
        let video = c.video.tramo(desde, hasta);
        let audio = c.audio.each_ref().map(|x| x.tramo(desde - 2 * SEGUNDO, hasta));
        (video, audio, c.config_aac.clone(), c.sps.clone(), c.pps.clone(), c.ancho, c.alto, c.fps)
    };
    let (Some(primero), Some(ultimo)) = (video.first(), video.last()) else {
        bail!("la cinta todavía está vacía");
    };
    let base = primero.pts;
    let segundos = a_segundos(ultimo.pts - base) + 1.0 / fps as f64;
    let (momentos, onda) = {
        let c = cintas.lock().unwrap();
        let niveles = c.niveles.iter().map(|n| (a_segundos(n.pts - base), n.juego, n.voz));
        (c.destacados(base, ultimo.pts), Onda::dibujar(segundos, niveles))
    };

    let carpeta = carpeta.join(juego);
    std::fs::create_dir_all(&carpeta).with_context(|| format!("no pude crear {}", carpeta.display()))?;
    let ruta = libre(&carpeta, &format!("{}{}", ventanas::fecha(), if automatico { " auto" } else { "" }));
    let pistas: Vec<Audio> = ["Mezcla", "Equipo", "Micrófono"]
        .into_iter()
        .zip(&audio)
        .map(|(nombre, p)| Audio { nombre, config: &config, bps: Aac::BPS, paquetes: p })
        .collect();
    let v = Video { ancho: ancho as u16, alto: alto as u16, fps, sps: &sps, pps: &pps, paquetes: &video };
    let mut w = BufWriter::with_capacity(1 << 20, std::fs::File::create_new(&ruta)?);
    let bytes = match escribir(&mut w, &v, &pistas) {
        Ok(b) => b,
        Err(e) => {
            drop(w);
            let _ = std::fs::remove_file(&ruta);
            return Err(e.into());
        }
    };

    let mut marcas: Vec<_> =
        momentos.iter().map(|m| Marca { t: a_segundos(m.pts - base), tipo: m.tipo, fuerza: m.fuerza as f64, emocion: m.emocion }).collect();
    juntar(&mut marcas);
    let ficha = Ficha {
        juego: juego.into(),
        titulo: String::new(),
        automatico,
        fijado: false,
        segundos,
        ancho,
        alto,
        fps,
        pistas: 3,
        momentos: marcas,
        onda: Some(onda),
        marcado: false,
    };
    escribir_ficha(&ruta, &ficha)?;
    Ok(Guardado { ruta, segundos, bytes, tardo_ms: reloj.elapsed().as_millis() })
}

/// Nunca pisa un clip que ya existe.
fn libre(carpeta: &Path, nombre: &str) -> PathBuf {
    let mut ruta = carpeta.join(format!("{nombre}.mp4"));
    let mut n = 2;
    while ruta.exists() {
        ruta = carpeta.join(format!("{nombre} ({n}).mp4"));
        n += 1;
    }
    ruta
}
