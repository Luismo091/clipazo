//! Codificadores: H.264 en la tarjeta gráfica y AAC para el sonido.

use crate::ventanas::{iniciar_com, Movil};
use anyhow::{anyhow, Context, Result};
use clipazo_nucleo::audio::{de_muestras, Muestra, BLOQUE, HZ};
use clipazo_nucleo::cinta::Paquete;
use clipazo_nucleo::mp4::{convertir, Cuadro};
use clipazo_nucleo::SEGUNDO;
use std::mem::ManuallyDrop;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread::JoinHandle;
use windows::core::{Interface, GUID, PWSTR};
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;

#[derive(Clone, Copy, Debug)]
pub struct Formato {
    pub ancho: u32,
    pub alto: u32,
    pub fps: u32,
    pub mbps: u32,
}

pub struct Video {
    tx: Option<SyncSender<Movil<IMFSample>>>,
    hilo: Option<JoinHandle<()>>,
    pub nombre: String,
}

impl Video {
    /// `salida` recibe cada cuadro comprimido; `fallo` avisa si el codificador se detiene.
    pub fn abrir(
        dispositivo: &ID3D11Device,
        luid: LUID,
        f: Formato,
        salida: impl FnMut(i64, Cuadro) + Send + 'static,
        fallo: impl FnOnce(String) + Send + 'static,
    ) -> Result<Self> {
        let (mft, nombre) = unsafe { buscar(luid)? };
        unsafe { configurar(&mft, dispositivo, f)? };
        let (tx, rx) = sync_channel(3);
        let mft = Movil::nuevo(mft);
        let hilo = std::thread::Builder::new().name("codificador".into()).spawn(move || {
            iniciar_com();
            let mft = mft.abrir();
            if let Err(e) = unsafe { bombear(&mft, rx, salida) } {
                fallo(format!("{e:#}"));
            }
        })?;
        Ok(Self { tx: Some(tx), hilo: Some(hilo), nombre })
    }

    /// Devuelve `false` si el codificador va atrasado y hubo que soltar el cuadro.
    pub fn enviar(&self, m: IMFSample) -> bool {
        self.tx.as_ref().is_some_and(|tx| tx.try_send(Movil::nuevo(m)).is_ok())
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

/// Busca el codificador de la misma tarjeta que dibuja la pantalla.
unsafe fn buscar(luid: LUID) -> Result<(IMFTransform, String)> {
    let mut filtro = None;
    MFCreateAttributes(&mut filtro, 1)?;
    let filtro = filtro.context("no se pudo crear el filtro")?;
    let bytes = std::slice::from_raw_parts(&luid as *const LUID as *const u8, size_of::<LUID>());
    filtro.SetBlob(&MFT_ENUM_ADAPTER_LUID, bytes)?;

    let tipo = MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 };
    let marcas = MFT_ENUM_FLAG(MFT_ENUM_FLAG_HARDWARE.0 | MFT_ENUM_FLAG_SORTANDFILTER.0);
    let mut lista: *mut Option<IMFActivate> = std::ptr::null_mut();
    let mut n = 0u32;
    MFTEnum2(MFT_CATEGORY_VIDEO_ENCODER, marcas, None, Some(&tipo), &filtro, &mut lista, &mut n)?;
    let mut hallados = Vec::new();
    if !lista.is_null() {
        hallados.extend((0..n as usize).filter_map(|i| (*lista.add(i)).take()));
        CoTaskMemFree(Some(lista as *const _));
    }
    let activador = hallados.first().ok_or_else(|| anyhow!("esta tarjeta gráfica no tiene codificador H.264"))?;

    let (mut p, mut largo) = (PWSTR::null(), 0);
    let nombre = match activador.GetAllocatedString(&MFT_FRIENDLY_NAME_Attribute, &mut p, &mut largo) {
        Ok(()) => {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        }
        Err(_) => "codificador de la tarjeta gráfica".into(),
    };
    Ok((activador.ActivateObject().context("el codificador no arrancó")?, nombre))
}

unsafe fn configurar(mft: &IMFTransform, dispositivo: &ID3D11Device, f: Formato) -> Result<()> {
    mft.GetAttributes()?.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;

    let (mut ficha, mut gestor) = (0, None);
    MFCreateDXGIDeviceManager(&mut ficha, &mut gestor)?;
    let gestor = gestor.context("no se pudo crear el gestor de video")?;
    gestor.ResetDevice(dispositivo, ficha)?;
    mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, gestor.as_raw() as usize).context("el codificador no aceptó la tarjeta gráfica")?;

    let bps = f.mbps * 1_000_000;
    if let Ok(api) = mft.cast::<ICodecAPI>() {
        // Cada fabricante admite unas y otras no: ninguna es indispensable.
        let poner = |clave: &GUID, v: u32| {
            let _ = api.SetValue(clave, &VARIANT::from(v));
        };
        poner(&CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_PeakConstrainedVBR.0 as u32);
        poner(&CODECAPI_AVEncCommonMeanBitRate, bps);
        poner(&CODECAPI_AVEncCommonMaxBitRate, bps + bps / 2);
        poner(&CODECAPI_AVEncMPVGOPSize, f.fps);
        poner(&CODECAPI_AVEncMPVDefaultBPictureCount, 0);
        let _ = api.SetValue(&CODECAPI_AVLowLatencyMode, &VARIANT::from(true));
    }

    let tipo = |sub: &GUID| -> windows::core::Result<IMFMediaType> {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, sub)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, (f.ancho as u64) << 32 | f.alto as u64)?;
        t.SetUINT64(&MF_MT_FRAME_RATE, (f.fps as u64) << 32 | 1)?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, 1 << 32 | 1)?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        Ok(t)
    };
    let sale = tipo(&MFVideoFormat_H264)?;
    sale.SetUINT32(&MF_MT_AVG_BITRATE, bps)?;
    sale.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
    mft.SetOutputType(0, &sale, 0).context("el codificador rechazó el formato de salida")?;
    mft.SetInputType(0, &tipo(&MFVideoFormat_NV12)?, 0).context("el codificador rechazó el formato de entrada")?;
    mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
    mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
    Ok(())
}

unsafe fn bombear(mft: &IMFTransform, rx: Receiver<Movil<IMFSample>>, mut salida: impl FnMut(i64, Cuadro)) -> Result<()> {
    let eventos: IMFMediaEventGenerator = mft.cast()?;
    loop {
        let tipo = eventos.GetEvent(MF_EVENT_FLAG_NONE)?.GetType()? as i32;
        if tipo == METransformNeedInput.0 {
            // Se cierra el canal cuando termina la grabación.
            let Ok(m) = rx.recv() else { return Ok(()) };
            mft.ProcessInput(0, &m.abrir(), 0)?;
        } else if tipo == METransformHaveOutput.0 {
            let mut b = [MFT_OUTPUT_DATA_BUFFER::default_vacio(None)];
            let mut estado = 0;
            let r = mft.ProcessOutput(0, &mut b, &mut estado);
            let muestra = ManuallyDrop::take(&mut b[0].pSample);
            drop(ManuallyDrop::take(&mut b[0].pEvents));
            match r {
                Ok(()) => {
                    if let Some(m) = muestra {
                        let c = leer(&m, convertir)?;
                        salida(m.GetSampleTime()?, c);
                    }
                }
                Err(e) if e.code() == MF_E_TRANSFORM_STREAM_CHANGE => {
                    let t = mft.GetOutputAvailableType(0, 0)?;
                    mft.SetOutputType(0, &t, 0)?;
                }
                Err(e) => return Err(e.into()),
            }
        }
    }
}

trait Vacio {
    fn default_vacio(m: Option<IMFSample>) -> Self;
}

impl Vacio for MFT_OUTPUT_DATA_BUFFER {
    fn default_vacio(m: Option<IMFSample>) -> Self {
        Self { dwStreamID: 0, pSample: ManuallyDrop::new(m), dwStatus: 0, pEvents: ManuallyDrop::new(None) }
    }
}

unsafe fn leer<R>(m: &IMFSample, usar: impl FnOnce(&[u8]) -> R) -> Result<R> {
    let b = m.ConvertToContiguousBuffer()?;
    let (mut p, mut n) = (std::ptr::null_mut(), 0);
    b.Lock(&mut p, None, Some(&mut n))?;
    let r = usar(std::slice::from_raw_parts(p, n as usize));
    b.Unlock()?;
    Ok(r)
}

/// Una pista de AAC a 160 kbps.
pub struct Aac {
    mft: IMFTransform,
    pub config: Vec<u8>,
    tamano: u32,
    inicio: Option<i64>,
    bloques: i64,
}

impl Aac {
    pub const BPS: u32 = 160_000;

    pub fn abrir() -> Result<Self> {
        unsafe {
            let mft: IMFTransform = CoCreateInstance(&AACMFTEncoder, None, CLSCTX_INPROC_SERVER)?;
            let tipo = |sub: &GUID| -> windows::core::Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, HZ as u32)?;
                t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                Ok(t)
            };
            let entra = tipo(&MFAudioFormat_PCM)?;
            entra.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
            entra.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, HZ as u32 * 4)?;
            let sale = tipo(&MFAudioFormat_AAC)?;
            sale.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, Self::BPS / 8)?;
            sale.SetUINT32(&MF_MT_AAC_PAYLOAD_TYPE, 0)?;
            mft.SetInputType(0, &entra, 0)?;
            mft.SetOutputType(0, &sale, 0)?;

            // MF_MT_USER_DATA trae 12 bytes de HEAACWAVEINFO y luego el AudioSpecificConfig.
            let actual = mft.GetOutputCurrentType(0)?;
            let mut datos = vec![0u8; actual.GetBlobSize(&MF_MT_USER_DATA)? as usize];
            actual.GetBlob(&MF_MT_USER_DATA, &mut datos, None)?;
            let config = datos.get(12..).filter(|c| c.len() >= 2).context("AAC sin configuración")?.to_vec();
            let tamano = mft.GetOutputStreamInfo(0)?.cbSize.max(8192);
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
            mft.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
            Ok(Self { mft, config, tamano, inicio: None, bloques: 0 })
        }
    }

    pub fn codificar(&mut self, pts: i64, m: &[Muestra]) -> Result<Vec<Paquete>> {
        let inicio = *self.inicio.get_or_insert(pts);
        unsafe {
            let pcm: Vec<u8> = m
                .iter()
                .flatten()
                .flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
                .collect();
            let b = MFCreateMemoryBuffer(pcm.len() as u32)?;
            let mut p = std::ptr::null_mut();
            b.Lock(&mut p, None, None)?;
            std::ptr::copy_nonoverlapping(pcm.as_ptr(), p, pcm.len());
            b.Unlock()?;
            b.SetCurrentLength(pcm.len() as u32)?;
            let entra = MFCreateSample()?;
            entra.AddBuffer(&b)?;
            entra.SetSampleTime(pts - inicio)?;
            entra.SetSampleDuration(m.len() as i64 * SEGUNDO / HZ)?;
            self.mft.ProcessInput(0, &entra, 0)?;

            let mut listos = Vec::new();
            loop {
                let sale = MFCreateSample()?;
                sale.AddBuffer(&MFCreateMemoryBuffer(self.tamano)?)?;
                let mut o = [MFT_OUTPUT_DATA_BUFFER::default_vacio(Some(sale))];
                let mut estado = 0;
                let r = self.mft.ProcessOutput(0, &mut o, &mut estado);
                let muestra = ManuallyDrop::take(&mut o[0].pSample);
                drop(ManuallyDrop::take(&mut o[0].pEvents));
                match r {
                    Ok(()) => {
                        let Some(muestra) = muestra else { break };
                        let datos = leer(&muestra, |b| b.to_vec())?;
                        if datos.is_empty() {
                            continue;
                        }
                        let pts = inicio + de_muestras(self.bloques * BLOQUE as i64);
                        self.bloques += 1;
                        listos.push(Paquete { datos: datos.into(), pts, clave: true });
                    }
                    Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                    Err(e) => return Err(e.into()),
                }
            }
            Ok(listos)
        }
    }
}
