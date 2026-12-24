//! Graba el sonido del equipo y el micrófono, y busca reacciones en ellos.

use crate::codificador::Aac;
use crate::sesion::Cintas;
use crate::ventanas::{ahora, iniciar_com};
use anyhow::{Context, Result};
use clipazo_nucleo::ajustes::Automatico;
use clipazo_nucleo::audio::{a_estereo, a_muestras, de_muestras, mezclar, nivel_db, Fuente, Marcas, Muestra, BLOQUE, HZ};
use clipazo_nucleo::cinta::{Datos, Paquete};
use clipazo_nucleo::detector::{Momento, Reaccion};
use clipazo_nucleo::SEGUNDO;
use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, JoinHandle};
use std::time::Duration;
use windows::Win32::Media::Audio::*;
use windows::core::{Interface, GUID, HRESULT};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, BLOB, CLSCTX_ALL};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentThread, SetThreadPriority, WaitForSingleObject, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows::Win32::System::Variant::VT_BLOB;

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
        if let Err(e) = mezclador(&parar, rx, microfono, &cintas, &auto, &momentos) {
            cintas.lock().unwrap().fallo = Some(format!("sonido: {e:#}"));
        }
    })?);
    Ok(hilos)
}

/// Trozos que se juntan antes de despertar al mezclador: unos 40 ms.
const JUNTAR: usize = (HZ / 25) as usize;

unsafe fn captar(origen: Origen, parar: &AtomicBool, tx: &Sender<Trozo>) -> Result<()> {
    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
    let lista: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let flujo = if origen == Origen::Equipo { eRender } else { eCapture };
    let dispositivo = lista.GetDefaultAudioEndpoint(flujo, eConsole)?;
    let directo: IAudioClient = dispositivo.Activate(CLSCTX_ALL, None)?;
    // El micrófono se pide en estéreo; la salida, con sus canales originales.
    let (canales, mascara) = if origen == Origen::Equipo { disposicion(&directo)? } else { (2, 3) };

    let comunes = AUDCLNT_STREAMFLAGS_EVENTCALLBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
    let f = formato(canales, mascara);
    let abrir = |c: &IAudioClient, marcas| c.Initialize(AUDCLNT_SHAREMODE_SHARED, marcas, 2_000_000, 0, &f as *const _ as *const WAVEFORMATEX, None);
    let cliente = if origen == Origen::Microfono {
        abrir(&directo, comunes)?;
        directo
    } else {
        // Todo lo que suena menos Clipazo, para que sus avisos no queden en los clips.
        match sin_clipazo().and_then(|c| Ok(abrir(&c, comunes | AUDCLNT_STREAMFLAGS_LOOPBACK).map(|_| c)?)) {
            Ok(c) => c,
            // Windows 10 anterior a 2004 no lo permite: se graba toda la salida.
            Err(_) => {
                abrir(&directo, comunes | AUDCLNT_STREAMFLAGS_LOOPBACK)?;
                directo
            }
        }
    };
    let aviso = Evento(CreateEventW(None, false, false, None)?);
    cliente.SetEventHandle(aviso.0)?;
    let captura: IAudioCaptureClient = cliente.GetService()?;
    cliente.Start()?;

    let mut marcas = Marcas::default();
    let (mut inicio, mut junto): (i64, Vec<Muestra>) = (0, Vec::with_capacity(JUNTAR * 2));
    let enviar = |inicio, junto: &mut Vec<Muestra>| tx.send((origen, inicio, std::mem::replace(junto, Vec::with_capacity(JUNTAR * 2)))).is_ok();
    while !parar.load(Ordering::Relaxed) {
        // Si Windows no avisa (nada suena), igual se revisa de vez en cuando.
        WaitForSingleObject(aviso.0, 200);
        while captura.GetNextPacketSize()? > 0 {
            let (mut p, mut n, mut estado, mut qpc) = (std::ptr::null_mut(), 0u32, 0u32, 0u64);
            captura.GetBuffer(&mut p, &mut n, &mut estado, None, Some(&mut qpc))?;
            let pts = marcas.corregir(qpc as i64, ahora(), de_muestras(n as i64));
            // Un hueco obliga a empezar un trozo nuevo, con su propia hora.
            let hueco = !junto.is_empty() && (pts - inicio - de_muestras(junto.len() as i64)).abs() > SEGUNDO / 100;
            if hueco && !enviar(inicio, &mut junto) {
                return Ok(());
            }
            if junto.is_empty() {
                inicio = pts;
            }
            if estado & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                junto.resize(junto.len() + n as usize, [0.0, 0.0]);
            } else {
                let crudo = std::slice::from_raw_parts(p as *const f32, n as usize * canales);
                junto.extend(a_estereo(crudo, canales, mascara));
            }
            captura.ReleaseBuffer(n)?;
            if junto.len() >= JUNTAR && !enviar(inicio, &mut junto) {
                return Ok(());
            }
        }
    }
    cliente.Stop()?;
    Ok(())
}

struct Evento(HANDLE);

impl Drop for Evento {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Canales de la salida y dónde va cada uno.
unsafe fn disposicion(c: &IAudioClient) -> Result<(usize, u32)> {
    let p = c.GetMixFormat()?;
    let f = std::ptr::read_unaligned(p);
    let (canales, extra, tag) = (f.nChannels as usize, f.cbSize, f.wFormatTag);
    let mascara = if tag == 0xFFFE && extra >= 22 { std::ptr::read_unaligned(p as *const WAVEFORMATEXTENSIBLE).dwChannelMask } else { 0 };
    CoTaskMemFree(Some(p as *const _));
    Ok((canales.clamp(1, 8), if mascara == 0 && canales == 2 { 3 } else { mascara }))
}

fn formato(canales: usize, mascara: u32) -> WAVEFORMATEXTENSIBLE {
    WAVEFORMATEXTENSIBLE {
        Format: WAVEFORMATEX {
            wFormatTag: 0xFFFE,
            nChannels: canales as u16,
            nSamplesPerSec: HZ as u32,
            nAvgBytesPerSec: HZ as u32 * canales as u32 * 4,
            nBlockAlign: canales as u16 * 4,
            wBitsPerSample: 32,
            cbSize: 22,
        },
        Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: 32 },
        dwChannelMask: mascara,
        // Coma flotante.
        SubFormat: GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71),
    }
}

#[windows_core::implement(IActivateAudioInterfaceCompletionHandler)]
struct Listo(Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Listo_Impl {
    fn ActivateCompleted(&self, _: windows_core::Ref<'_, IActivateAudioInterfaceAsyncOperation>) -> windows_core::Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

/// Un grabador de todo el sonido del equipo, excepto el de este proceso y sus hijos.
unsafe fn sin_clipazo() -> Result<IAudioClient> {
    let mut p = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: std::process::id(),
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    let blob = BLOB { cbSize: size_of_val(&p) as u32, pBlobData: &mut p as *mut _ as *mut u8 };
    // Sin destructor: la memoria es de `p` y no debe liberarla Windows.
    let v = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 { blob },
            }),
        },
    });
    let (tx, rx) = channel();
    let listo: IActivateAudioInterfaceCompletionHandler = Listo(tx).into();
    let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*v), &listo)?;
    rx.recv_timeout(Duration::from_secs(3)).context("Windows no respondió al pedir el sonido")?;
    let (mut r, mut c) = (HRESULT(0), None);
    op.GetActivateResult(&mut r, &mut c)?;
    r.ok()?;
    Ok(c.context("sin grabador de sonido")?.cast()?)
}

/// Un bloque de AAC en silencio, que se puede repetir sin volver a comprimirlo.
fn silencio() -> Result<Datos> {
    let mut a = Aac::abrir()?;
    let mut ultimo = None;
    for i in 0..6 {
        ultimo = a.codificar(de_muestras(i * BLOQUE as i64), &[[0.0, 0.0]; BLOQUE])?.pop().or(ultimo);
    }
    Ok(ultimo.context("el codificador de sonido no respondió")?.datos)
}

fn mezclador(
    parar: &AtomicBool,
    rx: Receiver<Trozo>,
    microfono: bool,
    cintas: &Mutex<Cintas>,
    auto: &Automatico,
    momentos: &Sender<Momento>,
) -> Result<()> {
    let mut pistas = [Aac::abrir()?, Aac::abrir()?, Aac::abrir()?];
    let mudo = if microfono { None } else { Some(silencio()?) };
    cintas.lock().unwrap().config_aac = pistas[0].config.clone();
    let inicio = ahora();
    let (mut equipo, mut micro) = (Fuente::nueva(inicio), Fuente::nueva(inicio));
    let mut voz = Reaccion::voz(auto.sensibilidad);
    let mut juego = Reaccion::juego(auto.sensibilidad);
    let (mut oido_voz, mut oido_juego) = (Vec::new(), Vec::new());
    let mut n = 0i64;

    while !parar.load(Ordering::Relaxed) {
        match rx.recv_timeout(Duration::from_millis(60)) {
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

            let listos = match &mudo {
                None => {
                    let mezcla = mezclar(&e, &m);
                    [pistas[0].codificar(pts, &mezcla)?, pistas[1].codificar(pts, &e)?, pistas[2].codificar(pts, &m)?]
                }
                // Sin micrófono la mezcla es el mismo sonido del equipo: se comprime una sola vez.
                Some(silencio) => {
                    let equipo = pistas[0].codificar(pts, &e)?;
                    let nada = equipo.iter().map(|p| Paquete { datos: silencio.clone(), ..*p }).collect();
                    [equipo.clone(), equipo, nada]
                }
            };
            {
                let mut c = cintas.lock().unwrap();
                for (cinta, paquetes) in c.audio.iter_mut().zip(listos) {
                    paquetes.iter().for_each(|p| cinta.meter(&p.datos, p.pts, p.clave));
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
