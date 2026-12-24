//! Clipazo: graba los últimos minutos de juego y guarda los mejores momentos.
//!
//!   clipazo                  espera un juego y lo graba
//!   clipazo probar [seg]     graba la pantalla unos segundos, sin micrófono
//!   clipazo editar <clip>    crea el edit de un clip guardado

mod captura;
mod codificador;
mod editor;
mod sesion;
mod sonido;
mod ventanas;

use anyhow::{anyhow, bail, Context, Result};
use captura::Destino;
use clipazo_nucleo::ajustes::Ajustes;
use clipazo_nucleo::detector::{Automatico, Momento, Tipo};
use clipazo_nucleo::juegos::{perfil, Perfil};
use clipazo_nucleo::{de_segundos, teclas, SEGUNDO};
use sesion::{guardar, Guardado, Sesion};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::Media::MediaFoundation::{MFStartup, MFSTARTUP_FULL, MF_VERSION};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, IsWindow, SetTimer, MB_OK, MSG, WM_HOTKEY, WM_TIMER};

const GUARDAR: i32 = 1;
const MARCAR: i32 = 2;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ajustes = leer_ajustes()?;
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => vigilar(ajustes),
        ["probar"] => probar(ajustes, 10),
        ["probar", s] => probar(ajustes, s.parse().context("los segundos deben ser un número")?),
        ["editar", clip] => {
            let salida = editor::editar(Path::new(clip), &ajustes.edicion)?;
            println!("Edit listo: {}", salida.display());
            Ok(())
        }
        _ => bail!("Uso: clipazo | clipazo probar [segundos] | clipazo editar <clip.mp4>"),
    }
}

/// `clipazo.toml` vive junto al programa y se crea la primera vez.
fn leer_ajustes() -> Result<Ajustes> {
    let ruta = std::env::current_exe()?.with_file_name("clipazo.toml");
    match std::fs::read_to_string(&ruta) {
        Ok(t) => Ajustes::leer(&t).map_err(|e| anyhow!("Hay un error en {}:\n{e}", ruta.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let a = Ajustes::default();
            std::fs::write(&ruta, a.escribir())?;
            Ok(a)
        }
        Err(e) => Err(e).with_context(|| format!("no pude leer {}", ruta.display())),
    }
}

fn carpeta(a: &Ajustes) -> PathBuf {
    if a.captura.carpeta.is_empty() {
        ventanas::carpeta_videos().join("Clipazo")
    } else {
        PathBuf::from(&a.captura.carpeta)
    }
}

fn preparar() -> Result<()> {
    ventanas::iniciar_com();
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.context("Media Foundation no está disponible en este Windows")
}

fn contar(g: &Guardado) {
    let mb = g.bytes as f64 / 1e6;
    println!("Clip de {:.1} s guardado en {} ms ({mb:.0} MB): {}", g.segundos, g.tardo_ms, g.ruta.display());
}

fn probar(mut a: Ajustes, segundos: u64) -> Result<()> {
    preparar()?;
    a.captura.microfono = false;
    a.automatico.activo = false;
    let (tx, _rx) = channel();
    let s = Sesion::iniciar(Destino::Pantalla, &a, tx)?;
    std::thread::sleep(Duration::from_secs(segundos.clamp(2, a.captura.memoria as u64)));
    if let Some(e) = s.fallo() {
        bail!("{e}");
    }
    let hasta = ventanas::ahora();
    let g = guardar(&s.cintas, &carpeta(&a), "Prueba", (hasta - segundos as i64 * SEGUNDO, hasta), &[], false)?;
    {
        let c = s.cintas.lock().unwrap();
        println!("Codificador: {}", c.codificador);
        println!("Imagen: {}x{} a {} fps, {} cuadros, {} perdidos", c.ancho, c.alto, c.fps, c.cuadros, c.perdidos);
        println!("Cinta: {:.1} MB en RAM", c.video.bytes() as f64 / 1e6);
    }
    contar(&g);
    Ok(())
}

struct Partida {
    ventana: HWND,
    perfil: Perfil,
    sesion: Sesion,
    auto: Automatico,
}

struct Vigia {
    ajustes: Ajustes,
    tx: Sender<Momento>,
    rx: Receiver<Momento>,
    partida: Option<Partida>,
    /// Clips automáticos que faltan por editar.
    edits_tx: Sender<PathBuf>,
    edits_rx: Receiver<PathBuf>,
    vuelta: u32,
    /// Tras un fallo se espera un poco antes de reintentar.
    descanso: u32,
}

fn vigilar(ajustes: Ajustes) -> Result<()> {
    preparar()?;
    for (id, texto) in [(GUARDAR, &ajustes.atajos.guardar), (MARCAR, &ajustes.atajos.marcar)] {
        let t = teclas::leer(texto).map_err(|e| anyhow!(e))?;
        unsafe { RegisterHotKey(None, id, HOT_KEY_MODIFIERS(t.modificadores | MOD_NOREPEAT.0), t.tecla) }
            .with_context(|| format!("otro programa ya usa la tecla {texto}; cámbiala en clipazo.toml"))?;
    }
    unsafe { SetTimer(None, 0, 250, None) };
    println!("Clipazo listo. Abre un juego; {} guarda y {} marca.", ajustes.atajos.guardar, ajustes.atajos.marcar);

    let (tx, rx) = channel();
    let (edits_tx, edits_rx) = channel();
    let mut v = Vigia { ajustes, tx, rx, partida: None, edits_tx, edits_rx, vuelta: 0, descanso: 0 };
    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        match (m.message, m.wParam.0 as i32) {
            (WM_HOTKEY, GUARDAR) => v.guardar_ahora(),
            (WM_HOTKEY, MARCAR) => v.marcar(),
            (WM_TIMER, _) => v.latido(),
            _ => {}
        }
    }
    Ok(())
}

impl Vigia {
    fn latido(&mut self) {
        self.vuelta = self.vuelta.wrapping_add(1);
        if let Some(p) = &mut self.partida {
            while let Ok(m) = self.rx.try_recv() {
                p.auto.sumar(m);
            }
            if let Some(o) = p.auto.revisar(ventanas::ahora()) {
                self.lanzar((o.desde, o.hasta), o.momentos, true);
            }
        }
        // Mirar qué ventana hay al frente una vez por segundo alcanza.
        if self.vuelta % 4 != 0 {
            return;
        }
        match &self.partida {
            Some(p) => {
                let fallo = p.sesion.fallo();
                let cerrado = !unsafe { IsWindow(Some(p.ventana)) }.as_bool();
                if let Some(e) = &fallo {
                    eprintln!("Se detuvo la grabación: {e}");
                    self.descanso = 5;
                }
                if cerrado || fallo.is_some() {
                    println!("Fin de {}", p.perfil.nombre);
                    self.partida = None;
                    while self.rx.try_recv().is_ok() {}
                    self.editar_pendientes();
                }
            }
            None if self.descanso > 0 => self.descanso -= 1,
            None => self.buscar_juego(),
        }
    }

    fn buscar_juego(&mut self) {
        let Some((ventana, exe)) = ventanas::al_frente() else { return };
        let Some(perfil) = perfil(&exe, &self.ajustes.captura.juegos) else { return };
        match Sesion::iniciar(Destino::Ventana(ventana.0 as isize), &self.ajustes, self.tx.clone()) {
            Ok(sesion) => {
                println!("Grabando {}", perfil.nombre);
                let auto = Automatico::nuevo(
                    de_segundos(perfil.adelanto),
                    de_segundos(perfil.cola),
                    (self.ajustes.captura.memoria as i64 - 5) * SEGUNDO,
                );
                self.partida = Some(Partida { ventana, perfil, sesion, auto });
            }
            Err(e) => {
                eprintln!("No pude grabar {}: {e:#}", perfil.nombre);
                self.descanso = 5;
            }
        }
    }

    fn guardar_ahora(&mut self) {
        let hasta = ventanas::ahora();
        let desde = hasta - self.ajustes.captura.clip as i64 * SEGUNDO;
        self.lanzar((desde, hasta), vec![], false);
    }

    fn marcar(&mut self) {
        if let Some(p) = &mut self.partida {
            p.auto.sumar(Momento { pts: ventanas::ahora(), tipo: Tipo::Marca, fuerza: 1.0 });
        }
    }

    /// Guarda en otro hilo para no perder ninguna tecla.
    fn lanzar(&self, tramo: (i64, i64), momentos: Vec<Momento>, automatico: bool) {
        let Some(p) = &self.partida else {
            println!("No hay ningún juego grabándose.");
            return;
        };
        let cintas = p.sesion.cintas.clone();
        let (carpeta, juego, edits) = (carpeta(&self.ajustes), p.perfil.nombre.clone(), self.edits_tx.clone());
        std::thread::spawn(move || match guardar(&cintas, &carpeta, &juego, tramo, &momentos, automatico) {
            Ok(g) => {
                let _ = unsafe { MessageBeep(MB_OK) };
                contar(&g);
                if automatico {
                    let _ = edits.send(g.ruta);
                }
            }
            Err(e) => eprintln!("No se pudo guardar el clip: {e:#}"),
        });
    }

    /// Los edits se hacen al cerrar el juego, nunca durante la partida.
    fn editar_pendientes(&mut self) {
        let clips: Vec<PathBuf> = self.edits_rx.try_iter().collect();
        if clips.is_empty() || !self.ajustes.edicion.activa {
            return;
        }
        let edicion = self.ajustes.edicion.clone();
        std::thread::spawn(move || {
            for c in clips {
                match editor::editar(&c, &edicion) {
                    Ok(r) => println!("Edit listo: {}", r.display()),
                    Err(e) => eprintln!("No se pudo editar {}: {e:#}", c.display()),
                }
            }
        });
    }
}
