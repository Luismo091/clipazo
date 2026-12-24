//! Graba el sonido del equipo y el micrófono, y busca reacciones en ellos.

use crate::codificador::Aac;
use crate::sesion::Cintas;
use crate::ventanas::{ahora, iniciar_com};
use anyhow::Result;
use clipazo_nucleo::ajustes::Automatico;
use clipazo_nucleo::audio::{a_muestras, de_muestras, mezclar, nivel_db, Fuente, Muestra, BLOQUE, HZ};
use clipazo_nucleo::detector::{Momento, Reaccion};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, JoinHandle};
use std::time::Duration;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

/// Margen para que lleguen las dos fuentes antes de mezclarlas.
const RETRASO: i64 = HZ / 8;
/// Bloques por medición de volumen: unas 12 por segundo.
const MEDICION: usize = 4;

#[derive(Clone, Copy, PartialEq)]
enum Origen {
    Equipo,
    Microfono,
}

type Trozo = (Origen, i64, Vec<Muestra>);

pub fn iniciar(
    parar: Arc<AtomicBool>,
    cintas: Arc<Mutex<Cintas>>,
    microfono: bool,
    auto: Automatico,
    momentos: Sender<Momento>,
) -> Result<Vec<JoinHandle<()>>> {
    let (tx, rx) = channel();
    let mut hilos = Vec::new();
    for origen in [Origen::Equipo, Origen::Microfono] {
        if origen == Origen::Microfono && !microfono {
            continue;
        }
        let (parar, tx) = (parar.clone(), tx.clone());
        hilos.push(std::thread::Builder::new().name("sonido".into()).spawn(move || {
            iniciar_com();
            while !parar.load(Ordering::Relaxed) {
                // Si desconectan los audífonos, se vuelve a intentar con el dispositivo nuevo.
                let _ = unsafe { captar(origen, &parar, &tx) };
                sleep(Duration::from_millis(500));
            }
        })?);
    }
    drop(tx);
    hilos.push(std::thread::Builder::new().name("mezcla".into()).spawn(move || {
        iniciar_com();
        if let Err(e) = mezclador(&parar, rx, &cintas, &auto, &momentos) {
            cintas.lock().unwrap().fallo = Some(format!("sonido: {e:#}"));
        }
    })?);
    Ok(hilos)
}

unsafe fn captar(origen: Origen, parar: &AtomicBool, tx: &Sender<Trozo>) -> Result<()> {
    let lista: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let flujo = if origen == Origen::Equipo { eRender } else { eCapture };
    let cliente: IAudioClient = lista.GetDefaultAudioEndpoint(flujo, eConsole)?.Activate(CLSCTX_ALL, None)?;
    let formato = WAVEFORMATEX {
        wFormatTag: 3, // coma flotante
        nChannels: 2,
        nSamplesPerSec: HZ as u32,
        nAvgBytesPerSec: HZ as u32 * 8,
        nBlockAlign: 8,
        wBitsPerSample: 32,
        cbSize: 0,
    };
    let mut marcas = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    if origen == Origen::Equipo {
        marcas |= AUDCLNT_STREAMFLAGS_LOOPBACK;
    }
    cliente.Initialize(AUDCLNT_SHAREMODE_SHARED, marcas, 2_000_000, 0, &formato, None)?;
    let captura: IAudioCaptureClient = cliente.GetService()?;
    cliente.Start()?;

    while !parar.load(Ordering::Relaxed) {
        sleep(Duration::from_millis(10));
        while captura.GetNextPacketSize()? > 0 {
            let (mut p, mut n, mut estado, mut qpc) = (std::ptr::null_mut(), 0u32, 0u32, 0u64);
            captura.GetBuffer(&mut p, &mut n, &mut estado, None, Some(&mut qpc))?;
            let datos = if estado & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                vec![[0.0, 0.0]; n as usize]
            } else {
                std::slice::from_raw_parts(p as *const Muestra, n as usize).to_vec()
            };
            captura.ReleaseBuffer(n)?;
            let pts = if qpc == 0 { ahora() } else { qpc as i64 };
            if tx.send((origen, pts, datos)).is_err() {
                return Ok(());
            }
        }
    }
    cliente.Stop()?;
    Ok(())
}

fn mezclador(
    parar: &AtomicBool,
    rx: Receiver<Trozo>,
    cintas: &Mutex<Cintas>,
    auto: &Automatico,
    momentos: &Sender<Momento>,
) -> Result<()> {
    let mut pistas = [Aac::abrir()?, Aac::abrir()?, Aac::abrir()?];
    cintas.lock().unwrap().config_aac = pistas[0].config.clone();
    let inicio = ahora();
    let (mut equipo, mut micro) = (Fuente::nueva(inicio), Fuente::nueva(inicio));
    let mut voz = Reaccion::voz(auto.sensibilidad);
    let mut juego = Reaccion::juego(auto.sensibilidad);
    let (mut oido_voz, mut oido_juego) = (Vec::new(), Vec::new());
    let mut n = 0i64;

    while !parar.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok((o, pts, d)) => {
                let f = if o == Origen::Equipo { &mut equipo } else { &mut micro };
                f.meter(pts, &d);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        while a_muestras(ahora() - inicio) - RETRASO >= n + BLOQUE as i64 {
            let e = equipo.sacar(n, BLOQUE);
            let m = micro.sacar(n, BLOQUE);
            let pts = inicio + de_muestras(n);
            n += BLOQUE as i64;

            let mezcla = mezclar(&e, &m);
            let mut listos = Vec::with_capacity(3);
            for (pista, datos) in pistas.iter_mut().zip([&mezcla, &e, &m]) {
                listos.push(pista.codificar(pts, datos)?);
            }
            {
                let mut c = cintas.lock().unwrap();
                for (cinta, paquetes) in c.audio.iter_mut().zip(listos) {
                    paquetes.into_iter().for_each(|p| cinta.meter(p));
                }
            }

            oido_voz.extend(m);
            oido_juego.extend(e);
            if oido_voz.len() >= BLOQUE * MEDICION {
                let (db_voz, db_juego) = (nivel_db(&oido_voz), nivel_db(&oido_juego));
                cintas.lock().unwrap().anotar_nivel(pts, db_voz.max(db_juego));
                let hallados = [
                    (auto.activo && auto.voz).then(|| voz.medir(pts, db_voz)).flatten(),
                    (auto.activo && auto.juego).then(|| juego.medir(pts, db_juego)).flatten(),
                ];
                for h in hallados.into_iter().flatten() {
                    let _ = momentos.send(h);
                }
                oido_voz.clear();
                oido_juego.clear();
            }
        }
    }
    Ok(())
}
