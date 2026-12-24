//! Codificadores: H.264 en la tarjeta gráfica o en el procesador, y AAC para el sonido.

use crate::nvidia::Nvidia;
use crate::ventanas::{iniciar_com, Movil};
use anyhow::{anyhow, Context, Result};
use clipazo_nucleo::audio::{de_muestras, Muestra, BLOQUE, HZ};
use clipazo_nucleo::cinta::Paquete;
use clipazo_nucleo::mp4::{convertir, Cuadro};
use clipazo_nucleo::SEGUNDO;
use std::mem::ManuallyDrop;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread::JoinHandle;
use windows::core::{Interface, GUID};
use windows::Win32::Foundation::LUID;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::DXGI_ERROR_WAS_STILL_DRAWING;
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

/// Un cuadro en NV12 que todavía vive en la tarjeta gráfica.
pub struct Imagen {
    pub textura: ID3D11Texture2D,
    pub pts: i64,
    pub dura: i64,
}

/// Quién comprime el video.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quien {
    /// El codificador de una tarjeta, a través de Windows.
    Tarjeta(LUID),
    /// NVIDIA, hablándole directo a su controlador.
    Nvidia,
    Procesador,
}

pub struct Video {
    tx: Option<SyncSender<Movil<Imagen>>>,
    hilo: Option<JoinHandle<()>>,
}

impl Video {
    /// `salida` recibe cada cuadro comprimido; `fallo` avisa si el codificador se detiene.
    pub fn abrir(
        dispositivo: &ID3D11Device,
        quien: Quien,
        f: Formato,
        salida: impl FnMut(i64, Cuadro) + Send + 'static,
        fallo: impl FnOnce(String) + Send + 'static,
    ) -> Result<Self> {
        type Bomba<S> = Box<dyn FnOnce(Receiver<Movil<Imagen>>, S) -> Result<()> + Send>;
        let bomba: Bomba<_> = match quien {
            Quien::Nvidia => {
                let n = Nvidia::abrir(dispositivo, f)?;
                Box::new(move |rx, salida| n.bombear(rx, salida))
            }
            Quien::Tarjeta(luid) => {
                let mft = unsafe { buscar(luid)? };
                unsafe { configurar(&mft, Some(dispositivo), f)? };
                let mft = Movil::nuevo(mft);
                Box::new(move |rx, salida| unsafe { bombear(&mft.abrir(), rx, salida) })
            }
            Quien::Procesador => {
                let mft: IMFTransform = unsafe { CoCreateInstance(&CMSH264EncoderMFT, None, CLSCTX_INPROC_SERVER) }
                    .context("este Windows no trae codificador para el procesador")?;
                unsafe { configurar(&mft, None, f)? };
                let c = Movil::nuevo((mft, dispositivo.clone()));
                Box::new(move |rx, salida| {
                    let (mft, d) = c.abrir();
                    unsafe { sin_tarjeta(&mft, &d, f, rx, salida) }
                })
            }
        };
        let (tx, rx) = sync_channel(3);
        let hilo = std::thread::Builder::new().name("codificador".into()).spawn(move || {
            iniciar_com();
            if let Err(e) = bomba(rx, salida) {
                fallo(format!("{e:#}"));
            }
        })?;
        Ok(Self { tx: Some(tx), hilo: Some(hilo) })
    }

    /// Devuelve `false` si el codificador va atrasado y hubo que soltar el cuadro.
    pub fn enviar(&self, i: Imagen) -> bool {
        self.tx.as_ref().is_some_and(|tx| tx.try_send(Movil::nuevo(i)).is_ok())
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

/// Busca el codificador que Windows ofrece para esa tarjeta.
unsafe fn buscar(luid: LUID) -> Result<IMFTransform> {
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

    activador.ActivateObject().context("el codificador no arrancó")
}

/// Sin `dispositivo` comprime el procesador.
unsafe fn configurar(mft: &IMFTransform, dispositivo: Option<&ID3D11Device>, f: Formato) -> Result<()> {
    if let Some(d) = dispositivo {
        mft.GetAttributes()?.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
        let (mut ficha, mut gestor) = (0, None);
        MFCreateDXGIDeviceManager(&mut ficha, &mut gestor)?;
        let gestor = gestor.context("no se pudo crear el gestor de video")?;
        gestor.ResetDevice(d, ficha)?;
        mft.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, gestor.as_raw() as usize).context("el codificador no aceptó la tarjeta gráfica")?;
    }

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
        // Un menú no necesita todo el promedio: pesa casi un tercio menos y se ve igual. La acción no cambia.
        poner(&CODECAPI_AVEncVideoMinQP, if dispositivo.is_some() { 15 } else { 18 });
        if dispositivo.is_none() {
            // Lo más ligero que sabe hacer, y con la mitad de los núcleos libres para el juego.
            poner(&CODECAPI_AVEncCommonQualityVsSpeed, 0);
            poner(&CODECAPI_AVEncNumWorkerThreads, std::thread::available_parallelism().map_or(2, |n| n.get() as u32 / 2).max(1));
        }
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

unsafe fn muestra(i: &Imagen) -> Result<IMFSample> {
    let b = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, &i.textura, 0, false)?;
    b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
    con_tiempo(&b, i)
}

unsafe fn con_tiempo(b: &IMFMediaBuffer, i: &Imagen) -> Result<IMFSample> {
    let m = MFCreateSample()?;
    m.AddBuffer(b)?;
    m.SetSampleTime(i.pts)?;
    m.SetSampleDuration(i.dura)?;
    Ok(m)
}

unsafe fn bombear(mft: &IMFTransform, rx: Receiver<Movil<Imagen>>, mut salida: impl FnMut(i64, Cuadro)) -> Result<()> {
    let eventos: IMFMediaEventGenerator = mft.cast()?;
    loop {
        let tipo = eventos.GetEvent(MF_EVENT_FLAG_NONE)?.GetType()? as i32;
        if tipo == METransformNeedInput.0 {
            // Se cierra el canal cuando termina la grabación.
            let Ok(i) = rx.recv() else { return Ok(()) };
            mft.ProcessInput(0, &muestra(&i.abrir())?, 0)?;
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

/// Trae cada cuadro a la RAM y lo comprime con el procesador.
unsafe fn sin_tarjeta(mft: &IMFTransform, d: &ID3D11Device, f: Formato, rx: Receiver<Movil<Imagen>>, mut salida: impl FnMut(i64, Cuadro)) -> Result<()> {
    let contexto = d.GetImmediateContext()?;
    let puente = {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: f.ancho,
            Height: f.alto,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_NV12,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            ..Default::default()
        };
        let mut t = None;
        d.CreateTexture2D(&desc, None, Some(&mut t))?;
        t.context("sin memoria para traer la imagen")?
    };
    let (ancho, filas) = (f.ancho as usize, f.alto as usize * 3 / 2);
    let tamano = mft.GetOutputStreamInfo(0)?.cbSize.max(1 << 20);
    for i in rx {
        let i = i.abrir();
        contexto.CopyResource(&puente, &i.textura);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        // Se pregunta sin esperar adentro: así nunca frena al hilo que captura.
        while let Err(e) = contexto.Map(&puente, 0, D3D11_MAP_READ, D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32, Some(&mut m)) {
            if e.code() != DXGI_ERROR_WAS_STILL_DRAWING {
                return Err(e.into());
            }
            std::thread::sleep(std::time::Duration::from_micros(500));
        }
        let b = MFCreateMemoryBuffer((ancho * filas) as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        for y in 0..filas {
            std::ptr::copy_nonoverlapping((m.pData as *const u8).add(y * m.RowPitch as usize), p.add(y * ancho), ancho);
        }
        b.Unlock()?;
        contexto.Unmap(&puente, 0);
        b.SetCurrentLength((ancho * filas) as u32)?;
        mft.ProcessInput(0, &con_tiempo(&b, &i)?, 0)?;

        loop {
            let sale = MFCreateSample()?;
            sale.AddBuffer(&MFCreateMemoryBuffer(tamano)?)?;
            let mut o = [MFT_OUTPUT_DATA_BUFFER::default_vacio(Some(sale))];
            let mut estado = 0;
            let r = mft.ProcessOutput(0, &mut o, &mut estado);
            let muestra = ManuallyDrop::take(&mut o[0].pSample);
            drop(ManuallyDrop::take(&mut o[0].pEvents));
            match r {
                Ok(()) => {
                    let m = muestra.ok_or_else(|| anyhow!("el codificador no devolvió nada"))?;
                    let c = leer(&m, convertir)?;
                    salida(m.GetSampleTime()?, c);
                }
                Err(e) if e.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => break,
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(())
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

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::captura::{crear_dispositivo, textura, TEXTURAS};
    use crate::tarjetas::{candidatos, AUTOMATICA};
    use clipazo_nucleo::cinta::Cinta;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::{Arc, Mutex};
    use windows::Win32::Graphics::Gdi::HMONITOR;

    /// Comprime un video de `ENTRADA` con los ajustes de Clipazo, para comparar calidad y peso con ffmpeg.
    #[test]
    #[ignore = "necesita ffmpeg y un video en ENTRADA"]
    fn comprime_un_video() {
        let v = |n: &str| std::env::var(n).unwrap_or_default();
        let n = |n: &str, d: u32| std::env::var(n).map_or(d, |x| x.parse().unwrap());
        let f = Formato { ancho: 1920, alto: 1080, fps: n("FPS", 60), mbps: n("MBPS", 20) };
        iniciar_com();
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
            let lista = candidatos(AUTOMATICA, HMONITOR::default()).unwrap();
            let c = lista.iter().find(|c| c.nombre().contains(&v("TARJETA"))).unwrap();
            let (d, contexto) = crear_dispositivo(&c.tarjeta.adaptador).unwrap();
            let guarda = Arc::new(Mutex::new((Cinta::nueva(i64::MAX / 4, 2 << 20), vec![], vec![])));
            let g = guarda.clone();
            let video = Video::abrir(&d, c.quien, f, move |pts, q| {
                let mut g = g.lock().unwrap();
                q.sps.into_iter().for_each(|s| g.1 = s);
                q.pps.into_iter().for_each(|p| g.2 = p);
                g.0.meter(&q.datos, pts, q.clave);
            }, |e| println!("{e}")).unwrap();
            let t: Vec<_> = (0..TEXTURAS).map(|_| textura(&d, f).unwrap()).collect();
            let mut origen = Command::new("ffmpeg").args(["-v", "error", "-i", &v("ENTRADA"), "-f", "rawvideo", "-pix_fmt", "nv12", "-"]).stdout(Stdio::piped()).spawn().unwrap();
            let mut sale = origen.stdout.take().unwrap();
            let mut cuadro = vec![0u8; (f.ancho * f.alto * 3 / 2) as usize];
            let (mut i, dura) = (0i64, SEGUNDO / f.fps as i64);
            while sale.read_exact(&mut cuadro).is_ok() {
                let t = &t[i as usize % TEXTURAS];
                contexto.UpdateSubresource(t, 0, None, cuadro.as_ptr() as *const _, f.ancho, 0);
                while !video.enviar(Imagen { textura: t.clone(), pts: i * dura, dura }) {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                i += 1;
            }
            drop(video);
            origen.wait().unwrap();
            let g = guarda.lock().unwrap();
            let p = g.0.tramo(0, i64::MAX);
            let v2 = clipazo_nucleo::mp4::Video { ancho: 1920, alto: 1080, fps: f.fps, sps: &g.1, pps: &g.2, paquetes: &p };
            let mut w = std::io::BufWriter::new(std::fs::File::create(v("SALIDA")).unwrap());
            clipazo_nucleo::mp4::escribir(&mut w, &v2, &[]).unwrap();
            let bytes: usize = p.iter().map(|p| p.datos.len()).sum();
            println!("{}: {i} cuadros, salieron {}, {:.2} Mbps", c.nombre(), p.len(), bytes as f64 * 8.0 / 1e6 / (i as f64 / f.fps as f64));
        }
    }
}
