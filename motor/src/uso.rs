//! Cuánto gasta Clipazo de verdad: el motor, la ventana, los edits y la tarjeta gráfica.
//!
//! Nada de esto corre por su cuenta: solo se mide cuando alguien pregunta.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, LocalFree, FILETIME, HANDLE, HLOCAL};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, Thread32First, Thread32Next, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
    TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PDH_MORE_DATA,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentThread, GetProcessTimes, GetThreadDescription, OpenProcess, OpenThread, PROCESS_QUERY_LIMITED_INFORMATION,
    THREAD_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::System::WindowsProgramming::{QueryProcessCycleTime, QueryThreadCycleTime};

/// El reloj con que Windows cuenta los ciclos que gasta cada programa. A diferencia del tiempo de
/// procesador, que va en pasos de 15 ms, nota trabajos de microsegundos.
fn reloj() -> u64 {
    unsafe { std::arch::x86_64::_rdtsc() }
}

/// Qué parte de todo el procesador son esos ciclos.
fn porcentaje(ciclos: u64, pasaron: u64) -> f32 {
    let hilos = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    (ciclos as f64 / pasaron.max(1) as f64 / hilos * 100.0) as f32
}

/// Ciclos gastados, megabytes propios que están en la RAM y megabytes reservados.
///
/// Lo reservado engaña: los controladores de video apartan cientos de megabytes que nunca tocan.
/// Lo que está en la RAM es lo mismo que muestra el Administrador de tareas.
fn leer(p: HANDLE) -> (u64, f64, f64) {
    let (mut ciclos, mut m) = (0, PROCESS_MEMORY_COUNTERS_EX2::default());
    unsafe {
        let _ = QueryProcessCycleTime(p, &mut ciclos);
        // Los Windows de antes de 2023 solo conocen la forma corta, que no separa lo que está en la RAM.
        for tamano in [size_of::<PROCESS_MEMORY_COUNTERS_EX2>(), size_of::<PROCESS_MEMORY_COUNTERS_EX>()] {
            if GetProcessMemoryInfo(p, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, tamano as u32).is_ok() {
                break;
            }
        }
    }
    let reservada = m.PrivateUsage as f64 / 1e6;
    (ciclos, if m.PrivateWorkingSetSize > 0 { m.PrivateWorkingSetSize as f64 / 1e6 } else { reservada }, reservada)
}

fn nacio(p: HANDLE) -> u64 {
    let [mut n, mut a, mut b, mut c] = [FILETIME::default(); 4];
    let _ = unsafe { GetProcessTimes(p, &mut n, &mut a, &mut b, &mut c) };
    (n.dwHighDateTime as u64) << 32 | n.dwLowDateTime as u64
}

/// Solo el motor, sin contar la ventana.
#[derive(Default)]
pub struct Uso {
    cuando: u64,
    ciclos: u64,
    cpu: f32,
    /// Cuándo se hizo la última cuenta.
    instante: i64,
}

impl Uso {
    /// Porcentaje de todo el procesador y megabytes de RAM.
    pub fn medir(&mut self) -> (f32, f64) {
        let (cuando, instante) = (reloj(), crate::ventanas::ahora());
        let (ciclos, ram, _) = leer(unsafe { GetCurrentProcess() });
        // Con menos de dos segundos la cifra salta demasiado para leerla.
        if instante - self.instante > 20_000_000 {
            if self.cuando > 0 {
                self.cpu = porcentaje(ciclos - self.ciclos, cuando - self.cuando);
            }
            (self.cuando, self.ciclos, self.instante) = (cuando, ciclos, instante);
        }
        (self.cpu, ram)
    }
}

/// Lo que ocupa de la tarjeta gráfica, en porcentaje de la parte que más trabaja.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grafica {
    /// Lo mismo que usa un juego para dibujar.
    pub dibujo: f32,
    pub copia: f32,
    /// La pieza aparte que comprime y reproduce video: el juego no la usa.
    pub video: f32,
    pub memoria_mb: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parte {
    pub cpu: f32,
    pub ram_mb: f64,
    pub reservada_mb: f64,
    pub grafica: Grafica,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Consumo {
    pub motor: Parte,
    /// Los procesos que dibujan la ventana.
    pub ventana: Parte,
    /// ffmpeg, mientras crea un edit o exporta.
    pub edits: Parte,
}

/// A qué parte de Clipazo pertenece cada proceso que abrió.
fn procesos() -> Vec<(u32, usize)> {
    let mut candidatos = Vec::new();
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return Vec::new() };
        let mut p = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut hay = Process32FirstW(foto, &mut p).is_ok();
        while hay {
            let n = p.szExeFile.iter().position(|c| *c == 0).unwrap_or(0);
            let parte = match String::from_utf16_lossy(&p.szExeFile[..n]).to_ascii_lowercase().as_str() {
                "msedgewebview2.exe" => 1,
                "ffmpeg.exe" | "ffprobe.exe" => 2,
                _ => 0,
            };
            if parte > 0 {
                candidatos.push((p.th32ProcessID, p.th32ParentProcessID, parte));
            }
            hay = Process32NextW(foto, &mut p).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    let mut lista = vec![(std::process::id(), 0)];
    let mut i = 0;
    while i < lista.len() {
        let padre = lista[i].0;
        candidatos.retain(|&(pid, suyo, parte)| {
            if suyo == padre {
                lista.push((pid, parte));
            }
            suyo != padre
        });
        i += 1;
    }
    lista
}

/// Mide todo Clipazo. Tenerlo abierto no cuesta nada: el trabajo lo hace cada `medir`.
pub struct Medidor {
    cuando: u64,
    nacimiento: u64,
    /// Buscar los procesos es lo único caro (13 ms, contra 1 de todo lo demás): se repite cada tanto.
    lista: Vec<(u32, usize)>,
    buscados: Option<Instant>,
    ciclos: HashMap<u32, u64>,
    contadores: Option<Contadores>,
    /// Ciclos que se han ido en medir, para no contárselos al motor.
    propio: u64,
}

// Los contadores son números que solo usa quien tiene el medidor.
unsafe impl Send for Medidor {}

impl Default for Medidor {
    fn default() -> Self {
        let nacimiento = nacio(unsafe { GetCurrentProcess() });
        let mut m = Self { cuando: reloj(), nacimiento, lista: Vec::new(), buscados: None, ciclos: HashMap::new(), contadores: Contadores::abrir(), propio: 0 };
        m.medir();
        m
    }
}

impl Medidor {
    /// Lo gastado desde la medición anterior.
    pub fn medir(&mut self) -> Consumo {
        let antes = de_este_hilo();
        if self.buscados.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            (self.lista, self.buscados) = (procesos(), Some(Instant::now()));
        }
        let cuando = reloj();
        let pasaron = cuando - std::mem::replace(&mut self.cuando, cuando);
        let mut partes = [Parte::default(); 3];
        let mut ciclos = HashMap::new();
        for &(pid, parte) in &self.lista {
            let Ok(p) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else { continue };
            // Windows recicla los números: uno más viejo que Clipazo no puede ser suyo.
            if nacio(p) >= self.nacimiento {
                let (mut van, ram, reservada) = leer(p);
                if parte == 0 {
                    van = van.saturating_sub(self.propio + de_este_hilo() - antes);
                }
                partes[parte].ram_mb += ram;
                partes[parte].reservada_mb += reservada;
                // De uno recién aparecido no se sabe cuánto gastó desde la medición anterior.
                partes[parte].cpu += self.ciclos.get(&pid).map_or(0.0, |&a| porcentaje(van.saturating_sub(a), pasaron));
                ciclos.insert(pid, van);
            }
            let _ = unsafe { CloseHandle(p) };
        }
        self.ciclos = ciclos;
        if let Some(c) = &self.contadores {
            c.repartir(&self.lista, &mut partes);
        }
        self.propio += de_este_hilo() - antes;
        let [motor, ventana, edits] = partes;
        Consumo { motor, ventana, edits }
    }
}

/// Los mismos contadores de la gráfica que muestra el Administrador de tareas.
struct Contadores {
    consulta: PDH_HQUERY,
    motores: PDH_HCOUNTER,
    memoria: [PDH_HCOUNTER; 2],
}

impl Contadores {
    fn abrir() -> Option<Self> {
        unsafe {
            let mut c = Self { consulta: PDH_HQUERY::default(), motores: PDH_HCOUNTER::default(), memoria: Default::default() };
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut c.consulta) != 0 {
                return None;
            }
            let agregar = |ruta: &str, donde: &mut PDH_HCOUNTER| PdhAddEnglishCounterW(c.consulta, &HSTRING::from(ruta), 0, donde);
            // Con otro idioma o sin tarjeta pueden faltar: se muestra lo demás.
            if agregar("\\GPU Engine(*)\\Utilization Percentage", &mut c.motores) != 0 {
                return None;
            }
            agregar("\\GPU Process Memory(*)\\Dedicated Usage", &mut c.memoria[0]);
            agregar("\\GPU Process Memory(*)\\Shared Usage", &mut c.memoria[1]);
            Some(c)
        }
    }

    fn repartir(&self, lista: &[(u32, usize)], partes: &mut [Parte; 3]) {
        if unsafe { PdhCollectQueryData(self.consulta) } != 0 {
            return;
        }
        // Cada pieza de cada tarjeta se suma por separado: la cifra es la de la más ocupada.
        let mut piezas: HashMap<(usize, String), f64> = HashMap::new();
        let de = |nombre: &str| {
            let (pid, resto) = nombre.strip_prefix("pid_")?.split_once('_')?;
            let pid: u32 = pid.parse().ok()?;
            Some((lista.iter().find(|(p, _)| *p == pid)?.1, resto.to_string()))
        };
        valores(self.motores, |nombre, v| {
            if let Some(clave) = de(nombre) {
                *piezas.entry(clave).or_default() += v;
            }
        });
        for ((parte, pieza), v) in piezas {
            let g = &mut partes[parte].grafica;
            let tipo = pieza.split_once("engtype_").map_or("", |(_, t)| t).to_ascii_lowercase();
            let donde = if tipo.starts_with("video") {
                &mut g.video
            } else if tipo.starts_with("copy") {
                &mut g.copia
            } else {
                &mut g.dibujo
            };
            *donde = donde.max(v.min(100.0) as f32);
        }
        for c in self.memoria {
            valores(c, |nombre, v| {
                if let Some((parte, _)) = de(nombre) {
                    partes[parte].grafica.memoria_mb += v / 1e6;
                }
            });
        }
    }
}

impl Drop for Contadores {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.consulta) };
    }
}

/// Recorre un contador que tiene un valor por cada proceso.
fn valores(c: PDH_HCOUNTER, mut cada: impl FnMut(&str, f64)) {
    unsafe {
        let (mut bytes, mut n) = (0, 0);
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut bytes, &mut n, None) != PDH_MORE_DATA {
            return;
        }
        // Al final van los nombres: el espacio se pide en piezas para que quede alineado.
        let tamano = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let mut v = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (bytes as usize).div_ceil(tamano)];
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut bytes, &mut n, Some(v.as_mut_ptr())) != 0 {
            return;
        }
        for i in v.iter().take(n as usize).filter(|i| i.FmtValue.CStatus <= 1) {
            cada(&i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue);
        }
    }
}

fn de_este_hilo() -> u64 {
    let mut c = 0;
    let _ = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut c) };
    c
}

/// Segundos de procesador que gasta este hilo haciendo algo.
pub fn costo(trabajo: impl FnOnce()) -> f64 {
    let (empezo, marca, antes) = (Instant::now(), reloj(), de_este_hilo());
    trabajo();
    let gasto = de_este_hilo() - antes;
    gasto as f64 / (reloj() - marca).max(1) as f64 * empezo.elapsed().as_secs_f64()
}

/// Ciclos que lleva gastados cada hilo del motor, por nombre: dice dónde vale la pena mejorar.
pub fn hilos() -> HashMap<String, u64> {
    let mut lista = HashMap::new();
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) else { return lista };
        let mut h = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..Default::default() };
        let mut hay = Thread32First(foto, &mut h).is_ok();
        while hay {
            if h.th32OwnerProcessID == std::process::id() {
                if let Ok(hilo) = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, false, h.th32ThreadID) {
                    let nombre = GetThreadDescription(hilo).map(|p| {
                        let texto = p.to_string().unwrap_or_default();
                        LocalFree(Some(HLOCAL(p.0 as *mut _)));
                        texto
                    });
                    let mut ciclos = 0;
                    let _ = QueryThreadCycleTime(hilo, &mut ciclos);
                    // Los hilos sin nombre son de Windows y del controlador de la gráfica.
                    *lista.entry(nombre.ok().filter(|n| !n.is_empty()).unwrap_or("de Windows".into())).or_default() += ciclos;
                    let _ = CloseHandle(hilo);
                }
            }
            hay = Thread32Next(foto, &mut h).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    lista
}

/// Mide un tramo de principio a fin: qué parte del procesador gastó cada hilo.
pub struct PorHilo(u64, HashMap<String, u64>);

impl Default for PorHilo {
    fn default() -> Self {
        Self(reloj(), hilos())
    }
}

impl PorHilo {
    /// Del que más gasta al que menos.
    pub fn repartir(&self) -> Vec<(String, f32)> {
        let pasaron = reloj() - self.0;
        let antes = |n: &String| self.1.get(n).copied().unwrap_or(0);
        let mut v: Vec<_> = hilos().into_iter().map(|(n, c)| (porcentaje(c.saturating_sub(antes(&n)), pasaron), n)).map(|(p, n)| (n, p)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_trabajo_de_un_hilo_se_nota() {
        let mut m = Medidor::default();
        let (marca, antes, t) = (reloj(), de_este_hilo(), Instant::now());
        while t.elapsed() < Duration::from_millis(400) {
            std::hint::black_box(t);
        }
        // Con el equipo ocupado el hilo no trabaja todo el rato: se compara con lo que de verdad trabajó.
        let mio = porcentaje(de_este_hilo() - antes, reloj() - marca);
        let motor = m.medir().motor;
        assert!(mio > 0.0 && motor.cpu > mio * 0.8, "{mio} {motor:?}");
        assert!(motor.ram_mb > 0.5);
    }
}
