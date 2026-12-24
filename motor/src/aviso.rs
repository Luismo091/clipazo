//! Reproduce los sonidos de Clipazo sin frenar a nadie.

use clipazo_nucleo::aviso::{wav, Aviso};
use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_MEMORY, SND_NODEFAULT, SND_SYNC};

pub fn sonar(aviso: Aviso, volumen: f32) {
    if volumen <= 0.0 {
        return;
    }
    std::thread::spawn(move || {
        let datos = wav(aviso, volumen);
        // Espera aquí mismo: `datos` debe existir hasta que termine de sonar.
        let _ = unsafe { PlaySoundW(PCWSTR(datos.as_ptr() as *const u16), None, SND_MEMORY | SND_SYNC | SND_NODEFAULT) };
    });
}
