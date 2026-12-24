//! Qué puede comprimir el video en este equipo y en qué orden conviene probarlo.

use crate::captura::{crear_dispositivo, medida, textura, TEXTURAS};
use crate::codificador::{Formato, Imagen, Quien, Video};
use crate::ventanas::iniciar_com;
use anyhow::{Context, Result};
use clipazo_nucleo::ajustes::Captura as Ajustes;
use clipazo_nucleo::SEGUNDO;
use serde::Serialize;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows::Win32::Graphics::Gdi::{MonitorFromWindow, HMONITOR, MONITOR_DEFAULTTOPRIMARY};

pub const AUTOMATICA: &str = "auto";
pub const PROCESADOR: &str = "procesador";
const NVIDIA: u32 = 0x10DE;

#[derive(Clone)]
pub struct Tarjeta {
    pub adaptador: IDXGIAdapter1,
    pub nombre: String,
    /// Dibuja la pantalla donde está el juego.
    pub pantalla: bool,
    vias: Vec<Quien>,
}

/// Una manera de comprimir: la tarjeta que captura y quién hace el trabajo.
#[derive(Clone)]
pub struct Candidato {
    pub tarjeta: Tarjeta,
    pub quien: Quien,
}

impl Candidato {
    pub fn nombre(&self) -> &str {
        if self.quien == Quien::Procesador { "Procesador" } else { &self.tarjeta.nombre }
    }
}

/// Las tarjetas reales, primero la que dibuja ese monitor: así la imagen no cruza de una a otra.
pub fn listar(monitor: HMONITOR) -> Result<Vec<Tarjeta>> {
    unsafe {
        let fabrica: IDXGIFactory1 = CreateDXGIFactory1()?;
        let mut lista = Vec::new();
        for adaptador in (0..).map_while(|i| fabrica.EnumAdapters1(i).ok()) {
            let d = adaptador.GetDesc1()?;
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let salidas = (0..).map_while(|i| adaptador.EnumOutputs(i).ok());
            let pantalla = salidas.filter_map(|s| s.GetDesc().ok()).any(|s| s.Monitor == monitor);
            let mut vias = vec![Quien::Tarjeta(d.AdapterLuid)];
            if d.VendorId == NVIDIA {
                vias.insert(0, Quien::Nvidia);
            }
            let nombre = String::from_utf16_lossy(&d.Description);
            lista.push(Tarjeta { adaptador, nombre: nombre.trim_end_matches('\0').trim().into(), pantalla, vias });
        }
        lista.sort_by_key(|t| !t.pantalla);
        Ok(lista)
    }
}

/// En qué orden se prueban. Lo que el jugador eligió va primero; el procesador, al final.
pub fn candidatos(preferida: &str, monitor: HMONITOR) -> Result<Vec<Candidato>> {
    let tarjetas = listar(monitor)?;
    let primera = tarjetas.first().context("no encontré ninguna tarjeta gráfica")?.clone();
    let mut lista: Vec<Candidato> =
        tarjetas.iter().flat_map(|t| t.vias.iter().map(|&quien| Candidato { tarjeta: t.clone(), quien })).collect();
    lista.push(Candidato { tarjeta: primera, quien: Quien::Procesador });
    if preferida != AUTOMATICA {
        lista.sort_by_key(|c| !es(c, preferida));
    }
    Ok(lista)
}

/// Si ese candidato es lo que el jugador pidió.
pub fn es(c: &Candidato, preferida: &str) -> bool {
    if preferida == PROCESADOR {
        return c.quien == Quien::Procesador;
    }
    c.quien != Quien::Procesador && c.tarjeta.nombre == preferida
}

/// Las que ya mostraron que no alcanzan para un formato: no se vuelven a probar hasta reiniciar.
static LENTAS: Mutex<Vec<(String, u32, u32)>> = Mutex::new(Vec::new());

pub fn es_lenta(c: &Candidato, alto: u32, fps: u32) -> bool {
    LENTAS.lock().unwrap().iter().any(|(n, a, f)| n == c.nombre() && *a <= alto && *f <= fps)
}

pub fn anotar_lenta(c: &Candidato, alto: u32, fps: u32) {
    LENTAS.lock().unwrap().push((c.nombre().into(), alto, fps));
}

/// Una opción de Ajustes.
#[derive(Clone, Debug, Serialize)]
pub struct Opcion {
    /// Lo que se guarda en los ajustes.
    pub id: String,
    pub nombre: String,
    pub pantalla: bool,
}

fn monitor() -> HMONITOR {
    unsafe { MonitorFromWindow(HWND::default(), MONITOR_DEFAULTTOPRIMARY) }
}

pub fn opciones() -> Vec<Opcion> {
    iniciar_com();
    let mut v: Vec<_> =
        listar(monitor()).unwrap_or_default().into_iter().map(|t| Opcion { id: t.nombre.clone(), nombre: t.nombre, pantalla: t.pantalla }).collect();
    v.push(Opcion { id: PROCESADOR.into(), nombre: "Procesador".into(), pantalla: false });
    v
}

/// Lo que rindió una opción comprimiendo tan rápido como puede.
#[derive(Clone, Debug, Serialize)]
pub struct Medida {
    pub id: String,
    /// Cuadros por segundo. Cero si no pudo.
    pub fps: u32,
    pub error: Option<String>,
}

/// Pone a trabajar un instante a cada opción con la resolución de los ajustes.
pub fn comparar(a: &Ajustes, pantalla: (u32, u32)) -> Result<Vec<Medida>> {
    iniciar_com();
    let (ancho, alto) = medida(pantalla.0, pantalla.1, a.alto);
    let f = Formato { ancho, alto, fps: a.fps, mbps: a.mbps };
    let todos = candidatos(AUTOMATICA, monitor())?;
    Ok(opciones()
        .into_iter()
        .map(|o| {
            let mut error = None;
            for c in todos.iter().filter(|c| es(c, &o.id)) {
                match unsafe { rendir(c, f) } {
                    Ok(fps) => return Medida { id: o.id, fps, error: None },
                    Err(e) => error = Some(format!("{e:#}")),
                }
            }
            Medida { id: o.id, fps: 0, error }
        })
        .collect())
}

unsafe fn rendir(c: &Candidato, f: Formato) -> Result<u32> {
    let (d, _) = crear_dispositivo(&c.tarjeta.adaptador)?;
    let t = (0..TEXTURAS).map(|_| textura(&d, f)).collect::<Result<Vec<_>>>()?;
    let listos = Arc::new(AtomicU32::new(0));
    let fallo = Arc::new(Mutex::new(None));
    let (suma, avisa) = (listos.clone(), fallo.clone());
    let v = Video::abrir(&d, c.quien, f, move |_, _| { suma.fetch_add(1, Ordering::Relaxed); }, move |e| *avisa.lock().unwrap() = Some(e))?;
    let dura = SEGUNDO / f.fps as i64;
    let mut n = 0i64;
    // El primer tramo solo despierta a la tarjeta.
    let (mut inicio, mut base) = (Instant::now(), None);
    while base.is_none() || inicio.elapsed() < Duration::from_millis(700) {
        if base.is_none() && inicio.elapsed() > Duration::from_millis(300) {
            (inicio, base) = (Instant::now(), Some(listos.load(Ordering::Relaxed)));
        }
        if v.enviar(Imagen { textura: t[n as usize % TEXTURAS].clone(), pts: n * dura, dura }) {
            n += 1;
        } else {
            std::thread::sleep(Duration::from_micros(200));
        }
        if let Some(e) = fallo.lock().unwrap().take() {
            anyhow::bail!("{e}");
        }
    }
    let hechos = listos.load(Ordering::Relaxed) - base.unwrap_or(0);
    Ok((hechos as f64 / inicio.elapsed().as_secs_f64()).round() as u32)
}
