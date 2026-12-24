//! El motor en su propio hilo: vigila los juegos, atiende los atajos y guarda clips.
//! La ventana le habla por un canal y puede cerrarse sin que la grabación se entere.

use crate::aviso::sonar;
use crate::uso::Uso;
use crate::{carpeta, editor, guardar, preparar, ventanas, Destino, Sesion};
use anyhow::{Context, Result};
use clipazo_nucleo::ajustes::Ajustes;
use clipazo_nucleo::aviso::Aviso as Tono;
use clipazo_nucleo::detector::{Automatico, Momento, Tipo};
use clipazo_nucleo::juegos::{perfil, Perfil};
use clipazo_nucleo::{a_segundos, de_segundos, teclas, SEGUNDO};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, IsWindow, SetTimer, MSG, WM_HOTKEY, WM_TIMER};

const GUARDAR: i32 = 1;
const MARCAR: i32 = 2;
/// Barras que dibuja la cinta.
const BARRAS: i64 = 160;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "tipo", content = "dato", rename_all = "lowercase")]
pub enum Evento {
    Grabando(String),
    Fin(String),
    Clip { ruta: PathBuf, segundos: f64, bytes: u64, tardo_ms: u64, automatico: bool },
    Edit(PathBuf),
    Error(String),
}

/// Lo que la ventana necesita para dibujar la cinta.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Estado {
    pub juego: Option<String>,
    pub codificador: String,
    pub ram_mb: f64,
    /// Segundos que ya hay en la cinta.
    pub cubre: f64,
    /// Volumen de 0 a 1, del más viejo al más nuevo.
    pub barras: Vec<f32>,
    pub perdidos: u64,
    /// Lo que gasta Clipazo ahora mismo, sin contar la ventana.
    pub cpu: f32,
    pub ram_total_mb: f64,
    /// Un atajo ocupado, por ejemplo.
    pub aviso: Option<String>,
}

enum Orden {
    /// Hasta qué instante y cuántos segundos.
    Guardar(i64, u32),
    Ajustes(Box<Ajustes>),
}

type Cintas = Arc<Mutex<crate::sesion::Cintas>>;

#[derive(Default)]
struct Visible {
    actual: Option<(String, Cintas)>,
    aviso: Option<String>,
    memoria: u32,
    uso: Uso,
}

#[derive(Clone)]
pub struct Servicio {
    ordenes: Sender<Orden>,
    visible: Arc<Mutex<Visible>>,
}

type Aviso = Arc<dyn Fn(Evento) + Send + Sync>;

impl Servicio {
    pub fn iniciar(ajustes: Ajustes, avisar: impl Fn(Evento) + Send + Sync + 'static) -> Result<Self> {
        let (ordenes, rx) = channel();
        let visible = Arc::new(Mutex::new(Visible { memoria: ajustes.captura.memoria, ..Default::default() }));
        let v = visible.clone();
        let avisar: Aviso = Arc::new(avisar);
        std::thread::Builder::new().name("motor".into()).spawn(move || {
            if let Err(e) = vigilar(ajustes, rx, v, avisar.clone()) {
                avisar(Evento::Error(format!("{e:#}")));
            }
        })?;
        Ok(Self { ordenes, visible })
    }

    pub fn guardar(&self, segundos: u32) {
        let _ = self.ordenes.send(Orden::Guardar(ventanas::ahora(), segundos));
    }

    pub fn ajustar(&self, a: Ajustes) {
        let _ = self.ordenes.send(Orden::Ajustes(Box::new(a)));
    }

    pub fn estado(&self) -> Estado {
        let mut v = self.visible.lock().unwrap();
        let (cpu, ram_total_mb) = v.uso.medir();
        let mut e = Estado { cpu, ram_total_mb, aviso: v.aviso.clone(), barras: vec![0.0; BARRAS as usize], ..Default::default() };
        let Some((juego, cintas)) = &v.actual else { return e };
        let c = cintas.lock().unwrap();
        e.juego = Some(juego.clone());
        e.codificador = c.codificador.clone();
        e.cubre = a_segundos(c.video.cubre());
        e.perdidos = c.perdidos;
        e.ram_mb = (c.video.bytes() + c.audio.iter().map(|a| a.bytes()).sum::<usize>()) as f64 / 1e6;
        // Barras ancladas al reloj: avanzan en pasos parejos en lugar de temblar.
        let paso = (v.memoria as i64 * SEGUNDO / BARRAS).max(1);
        let ultima = ventanas::ahora() / paso;
        for (pts, db) in &c.niveles {
            let i = BARRAS - 1 - (ultima - pts / paso);
            if (0..BARRAS).contains(&i) {
                let alto = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
                e.barras[i as usize] = e.barras[i as usize].max(alto);
            }
        }
        e
    }
}

struct Partida {
    ventana: HWND,
    perfil: Perfil,
    sesion: Sesion,
    auto: Automatico,
}

struct Vigia {
    ajustes: Ajustes,
    ordenes: Receiver<Orden>,
    visible: Arc<Mutex<Visible>>,
    avisar: Aviso,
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

fn vigilar(ajustes: Ajustes, ordenes: Receiver<Orden>, visible: Arc<Mutex<Visible>>, avisar: Aviso) -> Result<()> {
    preparar()?;
    let (tx, rx) = channel();
    let (edits_tx, edits_rx) = channel();
    let mut v =
        Vigia { ajustes, ordenes, visible, avisar, tx, rx, partida: None, edits_tx, edits_rx, vuelta: 0, descanso: 0 };
    v.registrar_atajos();
    unsafe { SetTimer(None, 0, 250, None) };
    let mut m = MSG::default();
    while unsafe { GetMessageW(&mut m, None, 0, 0) }.0 > 0 {
        match (m.message, m.wParam.0 as i32) {
            (WM_HOTKEY, GUARDAR) => v.guardar(ventanas::ahora(), v.ajustes.captura.clip),
            (WM_HOTKEY, MARCAR) => v.marcar(),
            (WM_TIMER, _) => v.latido(),
            _ => {}
        }
    }
    Ok(())
}

impl Vigia {
    fn registrar_atajos(&mut self) {
        let mut aviso = None;
        for (id, texto) in [(GUARDAR, &self.ajustes.atajos.guardar), (MARCAR, &self.ajustes.atajos.marcar)] {
            let r = teclas::leer(texto).map_err(anyhow::Error::msg).and_then(|t| unsafe {
                let _ = UnregisterHotKey(None, id);
                RegisterHotKey(None, id, HOT_KEY_MODIFIERS(t.modificadores | MOD_NOREPEAT.0), t.tecla)
                    .with_context(|| format!("Otro programa ya usa {texto}. Elige otra tecla en Ajustes"))
            });
            if let Err(e) = r {
                aviso = Some(e.to_string());
            }
        }
        self.visible.lock().unwrap().aviso = aviso;
    }

    fn latido(&mut self) {
        while let Ok(o) = self.ordenes.try_recv() {
            match o {
                Orden::Guardar(hasta, segundos) => self.guardar(hasta, segundos),
                Orden::Ajustes(a) => self.ajustar(*a),
            }
        }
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
        if !self.vuelta.is_multiple_of(4) {
            return;
        }
        match &self.partida {
            Some(p) => {
                let fallo = p.sesion.fallo();
                if let Some(e) = &fallo {
                    (self.avisar)(Evento::Error(format!("Se detuvo la grabación: {e}")));
                    self.descanso = 5;
                }
                if fallo.is_some() || !unsafe { IsWindow(Some(p.ventana)) }.as_bool() {
                    self.terminar();
                    self.editar_pendientes();
                }
            }
            None if self.descanso > 0 => self.descanso -= 1,
            None if self.ajustes.captura.encendida => self.buscar_juego(),
            None => {}
        }
    }

    fn ajustar(&mut self, a: Ajustes) {
        let antes = std::mem::replace(&mut self.ajustes, a);
        self.visible.lock().unwrap().memoria = self.ajustes.captura.memoria;
        if antes.atajos != self.ajustes.atajos {
            self.registrar_atajos();
        }
        let ahora = &self.ajustes;
        // Lo que guarda el atajo no obliga a empezar la cinta de nuevo.
        let mut previa = antes.captura.clone();
        previa.clip = ahora.captura.clip;
        previa.carpeta = ahora.captura.carpeta.clone();
        if previa == ahora.captura && antes.automatico == ahora.automatico {
            return;
        }
        let abierto = self.partida.as_ref().map(|p| (p.ventana, p.perfil.clone()));
        if let Some((ventana, perfil)) = abierto {
            self.terminar();
            if self.ajustes.captura.encendida {
                self.empezar(ventana, perfil);
            }
        }
    }

    fn terminar(&mut self) {
        self.visible.lock().unwrap().actual = None;
        if let Some(p) = self.partida.take() {
            (self.avisar)(Evento::Fin(p.perfil.nombre.clone()));
        }
        while self.rx.try_recv().is_ok() {}
    }

    fn buscar_juego(&mut self) {
        let Some((ventana, exe)) = ventanas::al_frente() else { return };
        if let Some(perfil) = perfil(&exe, &self.ajustes.captura.juegos) {
            self.empezar(ventana, perfil);
        }
    }

    fn empezar(&mut self, ventana: HWND, perfil: Perfil) {
        match Sesion::iniciar(Destino::Ventana(ventana.0 as isize), &self.ajustes, self.tx.clone()) {
            Ok(sesion) => {
                (self.avisar)(Evento::Grabando(perfil.nombre.clone()));
                self.visible.lock().unwrap().actual = Some((perfil.nombre.clone(), sesion.cintas.clone()));
                let auto = Automatico::nuevo(
                    de_segundos(perfil.adelanto),
                    de_segundos(perfil.cola),
                    (self.ajustes.captura.memoria as i64 - 5) * SEGUNDO,
                );
                self.partida = Some(Partida { ventana, perfil, sesion, auto });
            }
            Err(e) => {
                (self.avisar)(Evento::Error(format!("No pude grabar {}: {e:#}", perfil.nombre)));
                self.descanso = 5;
            }
        }
    }

    fn guardar(&self, hasta: i64, segundos: u32) {
        self.lanzar((hasta - segundos as i64 * SEGUNDO, hasta), vec![], false);
    }

    fn marcar(&mut self) {
        if let Some(p) = &mut self.partida {
            p.auto.sumar(Momento { pts: ventanas::ahora(), tipo: Tipo::Marca, fuerza: 1.0 });
            sonar(Tono::Marca, self.ajustes.sonido.aviso);
        }
    }

    /// Guarda en otro hilo para no perder ninguna tecla.
    fn lanzar(&self, tramo: (i64, i64), momentos: Vec<Momento>, automatico: bool) {
        let Some(p) = &self.partida else {
            sonar(Tono::Error, self.ajustes.sonido.aviso);
            (self.avisar)(Evento::Error("Todavía no hay ningún juego grabándose".into()));
            return;
        };
        let cintas = p.sesion.cintas.clone();
        let (carpeta, juego) = (carpeta(&self.ajustes), p.perfil.nombre.clone());
        let (edits, avisar) = (self.edits_tx.clone(), self.avisar.clone());
        let volumen = self.ajustes.sonido.aviso;
        // Suena de inmediato: lo grabado ya está a salvo en la RAM. Si el disco falla, suena el error.
        sonar(if automatico { Tono::Automatico } else { Tono::Clip }, volumen);
        std::thread::spawn(move || match guardar(&cintas, &carpeta, &juego, tramo, &momentos, automatico) {
            Ok(g) => {
                avisar(Evento::Clip {
                    ruta: g.ruta.clone(),
                    segundos: g.segundos,
                    bytes: g.bytes,
                    tardo_ms: g.tardo_ms as u64,
                    automatico,
                });
                if automatico {
                    let _ = edits.send(g.ruta);
                }
            }
            Err(e) => {
                sonar(Tono::Error, volumen);
                avisar(Evento::Error(format!("No se pudo guardar el clip: {e:#}")))
            }
        });
    }

    /// Los edits se hacen al cerrar el juego, nunca durante la partida.
    fn editar_pendientes(&mut self) {
        let clips: Vec<PathBuf> = self.edits_rx.try_iter().collect();
        if clips.is_empty() || !self.ajustes.edicion.activa {
            return;
        }
        let (edicion, avisar) = (self.ajustes.edicion.clone(), self.avisar.clone());
        std::thread::spawn(move || {
            // Los que el jugador ya eliminó se saltan.
            for c in clips.into_iter().filter(|c| c.exists()) {
                match editor::editar(&c, &edicion) {
                    Ok(r) => avisar(Evento::Edit(r)),
                    Err(e) => avisar(Evento::Error(format!("No se pudo editar el clip: {e:#}"))),
                }
            }
        });
    }
}
