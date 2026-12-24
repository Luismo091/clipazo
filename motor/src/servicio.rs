//! El motor en su propio hilo: vigila los juegos, atiende los atajos y guarda clips.
//! La ventana le habla por un canal y puede cerrarse sin que la grabación se entere.

use crate::aviso::sonar;
use crate::uso::Uso;
use crate::placa::{self, Noticia};
use crate::{carpeta, editor, escribir_voz, guardar, leer_voz, logos, portapapeles, preparar, ventanas, Destino, Sesion};
use anyhow::{Context, Result};
use clipazo_nucleo::ajustes::{Ajustes, Edicion, MarcaDeAgua};
use clipazo_nucleo::aviso::Aviso as Tono;
use clipazo_nucleo::detector::{Automatico, Criterio, Momento, Perfil as Voz, Tipo};
use clipazo_nucleo::emocion::Emocion;
use clipazo_nucleo::juegos::{reconocer, Perfil, Reglas};
use clipazo_nucleo::placa::Signo;
use clipazo_nucleo::{a_segundos, de_segundos, teclas, SEGUNDO};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_NOREPEAT};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, IsWindow, SetTimer, MSG, WM_HOTKEY, WM_TIMER};

const GUARDAR: i32 = 1;
const MARCAR: i32 = 2;
/// Barras que caben en la cinta y unas pocas más, que la ventana usa para moverla sin saltos.
const BARRAS: i64 = 160;
const SOBRAN: i64 = 10;

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "tipo", content = "dato", rename_all = "lowercase")]
pub enum Evento {
    Grabando(String),
    Fin(String),
    Clip { ruta: PathBuf, segundos: f64, bytes: u64, tardo_ms: u64, automatico: bool, copiado: bool },
    Edit(PathBuf),
    /// Ya se conoce el logo de este juego.
    Logo(String),
    Error(String),
}

/// Una reacción que todavía está en la cinta.
#[derive(Clone, Debug, Serialize)]
pub struct Reciente {
    /// Reconoce al mismo momento entre una consulta y otra.
    pub id: i64,
    /// Segundos desde que pasó.
    pub hace: f64,
    pub tipo: Tipo,
    pub fuerza: f32,
    pub emocion: Option<Emocion>,
}

/// Lo que la ventana necesita para dibujar la cinta.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Estado {
    pub juego: Option<String>,
    pub exe: Option<String>,
    pub momentos: Vec<Reciente>,
    /// Cuánto conoce la voz del jugador, de 0 a 1. Nada si el micrófono está apagado.
    pub voz: Option<f32>,
    pub codificador: String,
    /// Lo que de verdad se está grabando.
    pub alto: u32,
    pub fps: u32,
    /// Segundos desde que empezó esta grabación.
    pub desde: f64,
    pub ram_mb: f64,
    /// Segundos que ya hay en la cinta.
    pub cubre: f64,
    /// Volumen de 0 a 1, del más viejo al más nuevo.
    pub barras: Vec<f32>,
    /// Cuánto va de la última barra, de 0 a 1.
    pub fase: f32,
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
    actual: Option<(Perfil, Cintas, Instant)>,
    aviso: Option<String>,
    memoria: u32,
    microfono: bool,
    voz: Arc<Mutex<Voz>>,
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
        let visible = Visible {
            memoria: ajustes.captura.memoria,
            microfono: ajustes.captura.microfono,
            voz: Arc::new(Mutex::new(leer_voz())),
            ..Default::default()
        };
        let visible = Arc::new(Mutex::new(visible));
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

    pub fn grabando(&self) -> bool {
        self.visible.lock().unwrap().actual.is_some()
    }

    pub fn estado(&self) -> Estado {
        let mut v = self.visible.lock().unwrap();
        let (cpu, ram_total_mb) = v.uso.medir();
        let mut e = Estado { cpu, ram_total_mb, aviso: v.aviso.clone(), barras: vec![0.0; (BARRAS + SOBRAN) as usize], ..Default::default() };
        e.voz = v.microfono.then(|| v.voz.lock().unwrap().conocida());
        let Some((perfil, cintas, inicio)) = &v.actual else { return e };
        let c = cintas.lock().unwrap();
        e.juego = Some(perfil.nombre.clone());
        e.exe = Some(perfil.exe.clone());
        e.aviso = e.aviso.or_else(|| c.nota.clone());
        let ahora = ventanas::ahora();
        e.momentos = c
            .momentos
            .iter()
            .map(|m| Reciente { id: m.pts / 10_000, hace: a_segundos(ahora - m.pts), tipo: m.tipo, fuerza: m.fuerza, emocion: m.emocion })
            .filter(|m| m.hace <= v.memoria as f64)
            .collect();
        e.codificador = c.codificador.clone();
        (e.alto, e.fps, e.desde) = (c.alto, c.fps, inicio.elapsed().as_secs_f64());
        e.cubre = a_segundos(c.video.cubre());
        e.perdidos = c.perdidos;
        e.ram_mb = c.bytes() as f64 / 1e6;
        // Barras ancladas al reloj: avanzan en pasos parejos en lugar de temblar.
        let paso = (v.memoria as i64 * SEGUNDO / BARRAS).max(1);
        let ultima = ahora / paso;
        e.fase = (ahora % paso) as f32 / paso as f32;
        let total = BARRAS + SOBRAN;
        for n in &c.niveles {
            let i = total - 1 - (ultima - n.pts / paso);
            if (0..total).contains(&i) {
                let alto = ((n.voz.max(n.juego) + 60.0) / 60.0).clamp(0.0, 1.0);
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
    voz: Arc<Mutex<Voz>>,
    /// Clips automáticos que esperan su edit.
    edits: Sender<PathBuf>,
    edicion: Arc<Mutex<(Edicion, MarcaDeAgua)>>,
    jugando: Arc<AtomicBool>,
    /// Programas ya revisados y cuándo.
    vistos: HashMap<String, (u32, Option<Perfil>)>,
    vuelta: u32,
    /// Tras un fallo se espera un poco antes de reintentar.
    descanso: u32,
}

fn vigilar(ajustes: Ajustes, ordenes: Receiver<Orden>, visible: Arc<Mutex<Visible>>, avisar: Aviso) -> Result<()> {
    preparar()?;
    let (tx, rx) = channel();
    let (edits, por_editar) = channel();
    let edicion = Arc::new(Mutex::new((ajustes.edicion.clone(), ajustes.marca.clone())));
    let jugando = Arc::new(AtomicBool::new(false));
    let (e, j, a) = (edicion.clone(), jugando.clone(), avisar.clone());
    std::thread::Builder::new().name("edits".into()).spawn(move || editar_despues(por_editar, &e, &j, &a))?;
    let voz = visible.lock().unwrap().voz.clone();
    let mut v = Vigia {
        ajustes,
        ordenes,
        visible,
        avisar,
        tx,
        rx,
        partida: None,
        voz,
        edits,
        edicion,
        jugando,
        vistos: HashMap::new(),
        vuelta: 0,
        descanso: 0,
    };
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

/// Los edits esperan a que no haya ningún juego abierto, por si empiezas otro enseguida.
fn editar_despues(clips: Receiver<PathBuf>, edicion: &Mutex<(Edicion, MarcaDeAgua)>, jugando: &AtomicBool, avisar: &Aviso) {
    for clip in clips {
        let mut libre = 0;
        while libre < 15 {
            std::thread::sleep(Duration::from_secs(1));
            libre = if jugando.load(Ordering::Relaxed) { 0 } else { libre + 1 };
        }
        let (e, marca) = edicion.lock().unwrap().clone();
        // Los que el jugador ya eliminó se saltan.
        if !e.activa || !clip.exists() {
            continue;
        }
        match editor::editar(&clip, &e, &marca) {
            Ok(r) => avisar(Evento::Edit(r)),
            Err(e) => avisar(Evento::Error(format!("No se pudo editar el clip: {e:#}"))),
        }
    }
}

impl Vigia {
    /// Las teclas solo se toman mientras se graba: el resto del tiempo son de los demás programas.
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
        if self.partida.is_none() {
            self.soltar_atajos();
        }
    }

    fn soltar_atajos(&self) {
        for id in [GUARDAR, MARCAR] {
            let _ = unsafe { UnregisterHotKey(None, id) };
        }
    }

    fn latido(&mut self) {
        while let Ok(o) = self.ordenes.try_recv() {
            match o {
                Orden::Guardar(hasta, segundos) => self.guardar(hasta, segundos),
                Orden::Ajustes(a) => self.ajustar(*a),
            }
        }
        self.vuelta = self.vuelta.wrapping_add(1);
        self.oir();
        let listo = self.partida.as_mut().and_then(|p| p.auto.revisar(ventanas::ahora()));
        if let Some(o) = listo {
            self.lanzar((o.desde, o.hasta), true);
        }
        // Mirar qué ventana hay al frente una vez por segundo alcanza.
        if !self.vuelta.is_multiple_of(4) {
            return;
        }
        match &self.partida {
            Some(p) => {
                p.sesion.cintas.lock().unwrap().al_frente = ventanas::esta_al_frente(p.ventana);
                let fallo = p.sesion.fallo();
                if let Some(e) = &fallo {
                    (self.avisar)(Evento::Error(format!("Se detuvo la grabación: {e}")));
                    self.descanso = 5;
                }
                if fallo.is_some() || !unsafe { IsWindow(Some(p.ventana)) }.as_bool() {
                    self.terminar();
                }
            }
            None if self.descanso > 0 => self.descanso -= 1,
            None if self.ajustes.captura.encendida => self.buscar_juego(),
            None => {}
        }
    }

    /// Decide si lo que se acaba de oír merece un clip.
    fn oir(&mut self) {
        let a = &self.ajustes.automatico;
        let c = Criterio { voz: a.activo && a.voz, juego: a.activo && a.juego, sensibilidad: a.sensibilidad };
        while let Ok(m) = self.rx.try_recv() {
            if let Some(p) = &mut self.partida {
                p.auto.oir(m, &c);
            }
        }
    }

    fn ajustar(&mut self, a: Ajustes) {
        let antes = std::mem::replace(&mut self.ajustes, a);
        let ahora = &self.ajustes;
        *self.edicion.lock().unwrap() = (ahora.edicion.clone(), ahora.marca.clone());
        self.vistos.clear();
        {
            let mut v = self.visible.lock().unwrap();
            (v.memoria, v.microfono) = (ahora.captura.memoria, ahora.captura.microfono);
        }
        // Solo lo que cambia la grabación obliga a empezar la cinta de nuevo.
        let esencial = |a: &Ajustes| {
            let c = &a.captura;
            (c.encendida, c.memoria, c.alto, c.fps, c.mbps, c.microfono, c.grafica.clone())
        };
        let igual = esencial(&antes) == esencial(ahora);
        let ignorado = |p: &Partida| ahora.captura.ignorados.iter().any(|e| e.eq_ignore_ascii_case(&p.perfil.exe));
        let abierto = self.partida.as_ref().map(|p| (p.ventana, p.perfil.clone(), ignorado(p)));
        if antes.atajos != ahora.atajos {
            self.registrar_atajos();
        }
        let Some((ventana, perfil, ignorado)) = abierto else { return };
        if igual && !ignorado {
            return;
        }
        self.terminar();
        if self.ajustes.captura.encendida && !ignorado {
            self.empezar(ventana, perfil);
        }
    }

    fn terminar(&mut self) {
        // La última jugada también cuenta, aunque hayas cerrado el juego enseguida.
        self.oir();
        if let Some(o) = self.partida.as_mut().and_then(|p| p.auto.cerrar(ventanas::ahora())) {
            self.lanzar((o.desde, o.hasta), true);
        }
        self.soltar_atajos();
        self.visible.lock().unwrap().actual = None;
        if let Some(p) = self.partida.take() {
            let nombre = p.perfil.nombre.clone();
            drop(p);
            (self.avisar)(Evento::Fin(nombre));
            escribir_voz(&self.voz.lock().unwrap());
        }
        while self.rx.try_recv().is_ok() {}
        self.jugando.store(false, Ordering::Relaxed);
    }

    fn buscar_juego(&mut self) {
        let Some((ventana, ruta)) = ventanas::al_frente() else { return };
        // Windows tarda un poco en anotar un juego nuevo: lo que no lo era se vuelve a mirar.
        let vigente = |(cuando, p): &(u32, Option<Perfil>)| p.is_some() || self.vuelta.wrapping_sub(*cuando) < 80;
        let perfil = match self.vistos.get(&ruta).filter(|v| vigente(v)) {
            Some((_, p)) => p.clone(),
            None => {
                let c = &self.ajustes.captura;
                let reglas = Reglas { agregados: &c.juegos, ignorados: &c.ignorados, detectar: c.detectar };
                let p = reconocer(&ruta, &reglas, || ventanas::windows_dice_juego(&ruta), || ventanas::titulo_de(&ruta));
                if let Some(p) = &p {
                    self.conocer(p.nombre.clone(), ruta.clone());
                }
                self.vistos.insert(ruta, (self.vuelta, p.clone()));
                p
            }
        };
        if let Some(p) = perfil.filter(|_| ventanas::es_grande(ventana)) {
            self.empezar(ventana, p);
        }
    }

    /// Saca el logo del juego en otro hilo. Solo pasa la primera vez que se juega.
    fn conocer(&self, juego: String, ruta: String) {
        let avisar = self.avisar.clone();
        std::thread::spawn(move || {
            ventanas::iniciar_com();
            if logos::aprender(&juego, &ruta).unwrap_or(false) {
                avisar(Evento::Logo(juego));
            }
        });
    }

    /// Lo que se verá sobre el juego, si el jugador lo quiere y está mirando.
    fn letrero(&self) -> impl Fn(&str, String, Signo) + Send + 'static {
        let (en_juego, acento) = (self.ajustes.en_juego, self.ajustes.apariencia.color());
        let sobre = self.partida.as_ref().map(|p| (p.ventana.0 as isize, p.perfil.nombre.clone()));
        move |titulo, detalle, signo| {
            let Some((ventana, juego)) = sobre.clone().filter(|_| en_juego.aviso) else { return };
            if placa::a_la_vista(ventana) {
                placa::mostrar(Noticia { titulo: titulo.into(), detalle, juego, acento, signo }, en_juego.lugar, Some(ventana));
            }
        }
    }

    fn empezar(&mut self, ventana: HWND, perfil: Perfil) {
        match Sesion::iniciar(Destino::Ventana(ventana.0 as isize), &self.ajustes, self.voz.clone(), self.tx.clone()) {
            Ok(sesion) => {
                self.jugando.store(true, Ordering::Relaxed);
                (self.avisar)(Evento::Grabando(perfil.nombre.clone()));
                self.visible.lock().unwrap().actual = Some((perfil.clone(), sesion.cintas.clone(), Instant::now()));
                let auto = Automatico::nuevo(
                    de_segundos(perfil.adelanto),
                    de_segundos(perfil.cola),
                    (self.ajustes.captura.memoria as i64 - 5) * SEGUNDO,
                );
                self.partida = Some(Partida { ventana, perfil, sesion, auto });
                self.registrar_atajos();
            }
            Err(e) => {
                (self.avisar)(Evento::Error(format!("No pude grabar {}: {e:#}", perfil.nombre)));
                self.descanso = 5;
            }
        }
    }

    fn guardar(&mut self, hasta: i64, segundos: u32) {
        let desde = hasta - segundos as i64 * SEGUNDO;
        self.lanzar((desde, hasta), false);
        if let Some(p) = &mut self.partida {
            // Que la misma jugada no quede dos veces.
            p.auto.ya_guardado(desde, hasta);
        }
    }

    fn marcar(&mut self) {
        let letrero = self.letrero();
        if let Some(p) = &mut self.partida {
            let m = Momento { pts: ventanas::ahora(), tipo: Tipo::Marca, fuerza: 1.0, emocion: None };
            p.sesion.cintas.lock().unwrap().anotar_momento(m);
            p.auto.oir(m, &Criterio { voz: false, juego: false, sensibilidad: 0.0 });
            sonar(Tono::Marca, self.ajustes.sonido.aviso);
            letrero("Momento marcado", p.perfil.nombre.clone(), Signo::Visto);
        }
    }

    /// Guarda en otro hilo para no perder ninguna tecla.
    fn lanzar(&self, tramo: (i64, i64), automatico: bool) {
        let Some(p) = &self.partida else {
            sonar(Tono::Error, self.ajustes.sonido.aviso);
            (self.avisar)(Evento::Error("Todavía no hay ningún juego grabándose".into()));
            return;
        };
        let cintas = p.sesion.cintas.clone();
        let (carpeta, juego) = (carpeta(&self.ajustes), p.perfil.nombre.clone());
        let (edits, avisar) = (self.edits.clone(), self.avisar.clone());
        let volumen = self.ajustes.sonido.aviso;
        let copiar = self.ajustes.compartir.copiar && !automatico;
        let editar = self.ajustes.edicion.activa && automatico;
        let letrero = self.letrero();
        // Suena de inmediato: lo grabado ya está a salvo en la RAM. Si el disco falla, suena el error.
        sonar(if automatico { Tono::Automatico } else { Tono::Clip }, volumen);
        std::thread::spawn(move || match guardar(&cintas, &carpeta, &juego, tramo, automatico) {
            Ok(g) => {
                // Recién aquí: el aviso confirma que el archivo ya existe.
                let titulo = if automatico { "Jugada guardada" } else { "Clip guardado" };
                letrero(titulo, format!("{:.0} s · {juego}", g.segundos), Signo::Visto);
                let copiado = copiar && portapapeles::copiar_archivo(&g.ruta).is_ok();
                avisar(Evento::Clip {
                    ruta: g.ruta.clone(),
                    segundos: g.segundos,
                    bytes: g.bytes,
                    tardo_ms: g.tardo_ms as u64,
                    automatico,
                    copiado,
                });
                if editar {
                    let _ = edits.send(g.ruta);
                }
            }
            Err(e) => {
                sonar(Tono::Error, volumen);
                letrero("No se guardó el clip", "Abre Clipazo para ver por qué".into(), Signo::Problema);
                avisar(Evento::Error(format!("No se pudo guardar el clip: {e:#}")))
            }
        });
    }
}
