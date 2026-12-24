//! El codificador de NVIDIA, hablándole directo a su controlador (NVENC).
//!
//! Media Foundation no lo abre cuando la pantalla la dibuja otra tarjeta, que es lo normal en un
//! portátil con dos gráficas. La biblioteca viene con el controlador: no se instala nada.
//!
//! Las estructuras siguen a `nvEncodeAPI.h`, © 2010-2026 NVIDIA Corporation, licencia MIT.

use crate::codificador::{Formato, Imagen};
use crate::ventanas::Movil;
use anyhow::{bail, Context, Result};
use clipazo_nucleo::mp4::{convertir, Cuadro};
use std::ffi::{c_char, c_void, CStr};
use std::mem::{transmute, zeroed};
use std::ptr::null_mut;
use std::sync::mpsc::Receiver;
use windows::core::{s, w, Interface, GUID};
use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

type P = *mut c_void;

const H264: GUID = GUID::from_u128(0x6bc82762_4e63_4ca4_aa85_1e50f321f6bf);
const ALTO: GUID = GUID::from_u128(0xe7cbc309_4f7a_4b89_af2a_d537c92be310);
/// P4: el punto medio entre calidad y trabajo para la tarjeta.
const MEDIO: GUID = GUID::from_u128(0x90a7b826_df06_4862_b9d2_cd6d73a08681);
const ALTA_CALIDAD: u32 = 1;
const VBR: u32 = 1;
const NV12: u32 = 1;
const CUADRO: u32 = 1;
/// De la más nueva a la más vieja que admite este programa: (mayor, menor).
const VERSIONES: [(u32, u32); 5] = [(13, 1), (13, 0), (12, 2), (12, 1), (12, 0)];
const VERSION_VIEJA: i32 = 15;

/// Posición de cada función en la lista del controlador.
#[derive(Clone, Copy)]
enum F {
    Iniciar = 11,
    CrearSalida = 14,
    SoltarSalida = 15,
    Codificar = 16,
    Leer = 17,
    Devolver = 18,
    Mapear = 25,
    Soltar = 26,
    Cerrar = 27,
    Abrir = 29,
    Registrar = 30,
    Olvidar = 31,
    Queja = 37,
    Preajuste = 39,
}

#[repr(C)]
struct Lista {
    version: u32,
    _1: u32,
    f: [P; 318],
}

#[repr(C)]
struct Apertura {
    version: u32,
    tipo: u32,
    dispositivo: P,
    _1: P,
    api: u32,
    _2: [u32; 253],
    _3: [P; 64],
}

#[repr(C)]
struct Tasa {
    version: u32,
    modo: u32,
    _qp: [u32; 3],
    promedio: u32,
    maximo: u32,
    colchon: u32,
    inicial: u32,
    marcas: u32,
    _limites: [u32; 9],
    _capas: [u32; 3],
    /// Cuánto comprimir como poco, de 1 a 51. Cero es sin límite.
    objetivo: u8,
    _1: [u8; 3],
    _resto: [u32; 9],
}

#[repr(C)]
struct Vui {
    _barrido: [u32; 2],
    hay_senal: u32,
    formato: u32,
    rango_completo: u32,
    hay_color: u32,
    primarios: u32,
    transferencia: u32,
    matriz: u32,
    _resto: [u32; 19],
}

/// Ocupa lo mismo que la unión de todos los códecs.
#[repr(C)]
struct ConfigH264 {
    marcas: u32,
    _nivel: u32,
    cada_idr: u32,
    _1: [u32; 12],
    referencias: u32,
    _2: [u32; 2],
    vui: Vui,
    _3: [u32; 274],
    _4: [P; 64],
}

#[repr(C)]
struct Config {
    version: u32,
    perfil: GUID,
    grupo: u32,
    cada_p: i32,
    _1: [u32; 3],
    tasa: Tasa,
    h264: ConfigH264,
    _2: [u32; 278],
    _3: [P; 64],
}

#[repr(C)]
struct ConfigPreajuste {
    version: u32,
    _1: u32,
    config: Config,
    _2: [u32; 256],
    _3: [P; 64],
}

#[repr(C)]
struct Inicio {
    version: u32,
    codec: GUID,
    preajuste: GUID,
    ancho: u32,
    alto: u32,
    proporcion: [u32; 2],
    fps: [u32; 2],
    _asincrono: u32,
    ordena: u32,
    _1: [u32; 3],
    _2: P,
    config: *mut Config,
    maximo: [u32; 2],
    _3: [u32; 8],
    afinado: u32,
    _4: [u32; 287],
    _5: [P; 64],
}

#[repr(C)]
struct Salida {
    version: u32,
    _1: [u32; 3],
    buffer: P,
    _2: P,
    _3: [u32; 58],
    _4: [P; 64],
}

#[repr(C)]
struct Registro {
    version: u32,
    _tipo: u32,
    ancho: u32,
    alto: u32,
    _1: [u32; 2],
    recurso: P,
    registrado: P,
    formato: u32,
    _uso: u32,
    _2: [u32; 250],
    _3: [P; 61],
}

#[repr(C)]
struct Mapa {
    version: u32,
    _1: u32,
    _2: P,
    registrado: P,
    mapeado: P,
    formato: u32,
    _3: [u32; 251],
    _4: [P; 63],
}

#[repr(C)]
struct Pedido {
    version: u32,
    ancho: u32,
    alto: u32,
    _1: u32,
    marcas: u32,
    numero: u32,
    tiempo: u64,
    dura: u64,
    entrada: P,
    salida: P,
    _2: P,
    formato: u32,
    estructura: u32,
    _tipo: u32,
    _codec: [P; 193],
    _3: [u32; 8],
    _4: [P; 14],
    _5: [u32; 284],
    _6: [P; 57],
}

#[repr(C)]
struct Lectura {
    version: u32,
    _marcas: u32,
    salida: P,
    _1: P,
    _2: [u32; 3],
    bytes: u32,
    tiempo: u64,
    _dura: u64,
    datos: *const u8,
    _3: [u32; 14],
    _4: P,
    _5: [u32; 220],
    _6: [P; 63],
    _7: [u32; 8],
}

// Si una medida no coincide con la del controlador, no compila.
const _: () = assert!(size_of::<Lista>() == 2552);
const _: () = assert!(size_of::<Apertura>() == 1552);
const _: () = assert!(size_of::<Tasa>() == 128);
const _: () = assert!(size_of::<Vui>() == 112);
const _: () = assert!(size_of::<ConfigH264>() == 1792);
const _: () = assert!(size_of::<Config>() == 3584);
const _: () = assert!(size_of::<ConfigPreajuste>() == 5128);
const _: () = assert!(size_of::<Inicio>() == 1800);
const _: () = assert!(size_of::<Salida>() == 776);
const _: () = assert!(size_of::<Registro>() == 1536);
const _: () = assert!(size_of::<Mapa>() == 1544);
const _: () = assert!(size_of::<Pedido>() == 3360);
const _: () = assert!(size_of::<Lectura>() == 1544);

/// Marca que llevan las estructuras que admiten campos nuevos.
const EXTENDIDA: u32 = 1 << 31;

/// Una sesión del codificador. Las texturas se registran la primera vez que llegan.
pub struct Nvidia {
    lista: Box<Lista>,
    api: (u32, u32),
    sesion: P,
    salida: P,
    texturas: Vec<(P, P)>,
    f: Formato,
    // Se suelta al final: la sesión lo usa.
    _dispositivo: ID3D11Device,
}

// Solo la usa un hilo a la vez: se crea en uno y se muda al del codificador.
unsafe impl Send for Nvidia {}

impl Nvidia {
    pub fn abrir(d: &ID3D11Device, f: Formato) -> Result<Self> {
        unsafe {
            let dll = LoadLibraryExW(w!("nvEncodeAPI64.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
                .context("el controlador de NVIDIA no trae su codificador")?;
            let maxima = GetProcAddress(dll, s!("NvEncodeAPIGetMaxSupportedVersion")).context("controlador de NVIDIA incompleto")?;
            let crear = GetProcAddress(dll, s!("NvEncodeAPICreateInstance")).context("controlador de NVIDIA incompleto")?;
            let maxima: unsafe extern "system" fn(*mut u32) -> i32 = transmute(maxima);
            let crear: unsafe extern "system" fn(*mut Lista) -> i32 = transmute(crear);
            let mut tope = 0;
            maxima(&mut tope);

            for api in VERSIONES {
                if api.0 << 4 | api.1 > tope {
                    continue;
                }
                let mut n = Self { lista: Box::new(zeroed()), api, sesion: null_mut(), salida: null_mut(), texturas: Vec::new(), f, _dispositivo: d.clone() };
                n.lista.version = n.version(2);
                if crear(&mut *n.lista) != 0 {
                    continue;
                }
                let mut a: Apertura = zeroed();
                (a.version, a.dispositivo, a.api) = (n.version(1), d.as_raw(), api.0 | api.1 << 24);
                let abrir: unsafe extern "system" fn(*mut Apertura, *mut P) -> i32 = transmute(n.lista.f[F::Abrir as usize]);
                match abrir(&mut a, &mut n.sesion) {
                    0 => {}
                    VERSION_VIEJA => continue,
                    e => bail!("la NVIDIA no abrió su codificador (error {e})"),
                }
                n.configurar()?;
                return Ok(n);
            }
            bail!("el controlador de NVIDIA es muy viejo: actualízalo para usar esta tarjeta")
        }
    }

    /// Cada estructura lleva la versión del controlador y la suya propia.
    fn version(&self, propia: u32) -> u32 {
        self.api.0 | self.api.1 << 24 | propia << 16 | 7 << 28
    }

    /// Elige entre la forma vieja y la que llegó con la 12.2.
    fn segun(&self, vieja: u32, nueva: u32) -> u32 {
        self.version(if self.api >= (12, 2) { nueva } else { vieja })
    }

    unsafe fn pedir<T>(&self, f: F, dato: *mut T) -> Result<()> {
        let funcion: unsafe extern "system" fn(P, *mut T) -> i32 = transmute(self.lista.f[f as usize]);
        match funcion(self.sesion, dato) {
            0 => Ok(()),
            e => {
                let queja: unsafe extern "system" fn(P) -> *const c_char = transmute(self.lista.f[F::Queja as usize]);
                let texto = queja(self.sesion);
                let texto = if texto.is_null() { Default::default() } else { CStr::from_ptr(texto).to_string_lossy() };
                bail!("la NVIDIA no pudo seguir (error {e}) {texto}")
            }
        }
    }

    unsafe fn configurar(&mut self) -> Result<()> {
        let f = self.f;
        let mut p: Box<ConfigPreajuste> = Box::new(zeroed());
        p.version = self.segun(4, 5) | EXTENDIDA;
        p.config.version = self.segun(8, 9) | EXTENDIDA;
        let preajuste: unsafe extern "system" fn(P, GUID, GUID, u32, *mut ConfigPreajuste) -> i32 =
            transmute(self.lista.f[F::Preajuste as usize]);
        let e = preajuste(self.sesion, H264, MEDIO, ALTA_CALIDAD, &mut *p);
        if e != 0 {
            bail!("la NVIDIA no aceptó el formato (error {e})");
        }

        let bps = f.mbps * 1_000_000;
        let c = &mut p.config;
        c.perfil = ALTO;
        (c.grupo, c.cada_p) = (f.fps, 1);
        (c.tasa.modo, c.tasa.promedio, c.tasa.maximo) = (VBR, bps, bps + bps / 2);
        (c.tasa.colchon, c.tasa.inicial) = (bps, bps / 2);
        // Un menú no necesita todo el promedio: pesa un tercio menos y se ve igual. La acción no cambia.
        c.tasa.objetivo = 20;
        // Sin mirar cuadros futuros: ocuparía más memoria de la tarjeta y más trabajo.
        c.tasa.marcas &= !(1 << 5);
        // Los parámetros se repiten en cada cuadro clave.
        c.h264.marcas |= 1 << 12;
        c.h264.cada_idr = f.fps;
        // Lo mismo que elige a 60 fps. A 120 reservaría 16 imágenes, 44 MB más, para el mismo video.
        c.h264.referencias = 4;
        let v = &mut c.h264.vui;
        (v.hay_senal, v.formato, v.rango_completo, v.hay_color) = (1, 5, 0, 1);
        // BT.709, igual que las demás tarjetas.
        (v.primarios, v.transferencia, v.matriz) = (1, 1, 1);

        let mut i: Box<Inicio> = Box::new(zeroed());
        i.version = self.version(match self.api {
            (12, 0) => 5,
            (12, 1) => 6,
            _ => 7,
        }) | EXTENDIDA;
        (i.codec, i.preajuste, i.afinado, i.ordena) = (H264, MEDIO, ALTA_CALIDAD, 1);
        (i.ancho, i.alto, i.proporcion, i.maximo) = (f.ancho, f.alto, [f.ancho, f.alto], [f.ancho, f.alto]);
        i.fps = [f.fps, 1];
        i.config = c;
        self.pedir(F::Iniciar, &mut *i)?;

        let mut s: Salida = zeroed();
        s.version = self.version(1);
        self.pedir(F::CrearSalida, &mut s)?;
        self.salida = s.buffer;
        Ok(())
    }

    unsafe fn registrada(&mut self, textura: P) -> Result<P> {
        if let Some((_, r)) = self.texturas.iter().find(|(t, _)| *t == textura) {
            return Ok(*r);
        }
        // Al cambiar el tamaño del juego llegan texturas nuevas: las viejas se sueltan.
        if self.texturas.len() >= 2 * crate::captura::TEXTURAS {
            self.olvidar();
        }
        let mut r: Box<Registro> = Box::new(zeroed());
        r.version = self.segun(4, 5);
        (r.ancho, r.alto, r.recurso, r.formato) = (self.f.ancho, self.f.alto, textura, NV12);
        self.pedir(F::Registrar, &mut *r)?;
        self.texturas.push((textura, r.registrado));
        Ok(r.registrado)
    }

    unsafe fn olvidar(&mut self) {
        for (_, r) in std::mem::take(&mut self.texturas) {
            let _ = self.pedir(F::Olvidar, r);
        }
    }

    unsafe fn codificar(&mut self, i: &Imagen, numero: u32) -> Result<Option<(i64, Cuadro)>> {
        let mut m: Mapa = zeroed();
        m.version = self.version(4);
        m.registrado = self.registrada(i.textura.as_raw())?;
        self.pedir(F::Mapear, &mut m)?;
        let r = self.comprimir(m.mapeado, i, numero);
        self.pedir(F::Soltar, m.mapeado)?;
        r
    }

    unsafe fn comprimir(&self, entrada: P, i: &Imagen, numero: u32) -> Result<Option<(i64, Cuadro)>> {
        let mut p: Pedido = zeroed();
        p.version = self.segun(6, 7) | EXTENDIDA;
        (p.ancho, p.alto, p.numero, p.formato, p.estructura) = (self.f.ancho, self.f.alto, numero, NV12, CUADRO);
        (p.tiempo, p.dura, p.entrada, p.salida) = (i.pts as u64, i.dura as u64, entrada, self.salida);
        self.pedir(F::Codificar, &mut p)?;

        let mut l: Lectura = zeroed();
        l.version = match self.api {
            (12, 0) => self.version(2),
            (12, 1) => self.version(1) | EXTENDIDA,
            _ => self.version(2) | EXTENDIDA,
        };
        l.salida = self.salida;
        self.pedir(F::Leer, &mut l)?;
        let c = (l.bytes > 0).then(|| (l.tiempo as i64, convertir(std::slice::from_raw_parts(l.datos, l.bytes as usize))));
        self.pedir(F::Devolver, self.salida)?;
        Ok(c)
    }

    pub fn bombear(mut self, rx: Receiver<Movil<Imagen>>, mut salida: impl FnMut(i64, Cuadro)) -> Result<()> {
        for (n, i) in rx.into_iter().enumerate() {
            if let Some((pts, c)) = unsafe { self.codificar(&i.abrir(), n as u32)? } {
                salida(pts, c);
            }
        }
        Ok(())
    }
}

impl Drop for Nvidia {
    fn drop(&mut self) {
        if self.sesion.is_null() {
            return;
        }
        unsafe {
            self.olvidar();
            if !self.salida.is_null() {
                let _ = self.pedir(F::SoltarSalida, self.salida);
            }
            let _ = self.pedir::<c_void>(F::Cerrar, null_mut());
        }
    }
}
