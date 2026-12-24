//! Cuánto gasta Clipazo de verdad, para mostrarlo en los ajustes.

use crate::ventanas::ahora;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

#[derive(Default)]
pub struct Uso {
    cuando: i64,
    gastado: i64,
    cpu: f32,
}

impl Uso {
    /// Porcentaje de todo el procesador y megabytes de RAM.
    pub fn medir(&mut self) -> (f32, f64) {
        let (mut nada, mut nucleo, mut usuario) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        let tamano = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let otra: *mut FILETIME = &mut FILETIME::default();
        unsafe {
            let yo = GetCurrentProcess();
            let _ = GetProcessTimes(yo, &mut nada, otra, &mut nucleo, &mut usuario);
            let _ = GetProcessMemoryInfo(yo, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, tamano);
        }
        let t = |f: FILETIME| (f.dwHighDateTime as i64) << 32 | f.dwLowDateTime as i64;
        let (cuando, gastado) = (ahora(), t(nucleo) + t(usuario));
        // Con menos de dos segundos la cifra salta demasiado para leerla.
        if cuando - self.cuando > 20_000_000 {
            if self.cuando > 0 {
                let hilos = std::thread::available_parallelism().map_or(1, |n| n.get()) as f32;
                self.cpu = (gastado - self.gastado) as f32 / (cuando - self.cuando) as f32 / hilos * 100.0;
            }
            (self.cuando, self.gastado) = (cuando, gastado);
        }
        (self.cpu, m.PrivateUsage as f64 / 1e6)
    }
}
