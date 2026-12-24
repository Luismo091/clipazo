//! La aplicación: el motor vive en la bandeja y la ventana se crea solo cuando se necesita.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clipazo_motor::aviso::sonar;
use clipazo_motor::servicio::{Estado, Evento, Servicio};
use clipazo_motor::placa::{self, Noticia};
use clipazo_motor::uso::{Consumo, Medidor};
use clipazo_motor::{
    banco, carpeta, editor, escribir_ajustes, leer_ajustes, leer_voz, logos, portapapeles, preservar_ajustes, tarjetas, ventanas,
};
use clipazo_nucleo::ajustes::Ajustes;
use clipazo_nucleo::aviso::Aviso;
use clipazo_nucleo::biblioteca::{self, Clip, Ficha};
use clipazo_nucleo::emocion::Emocion;
use clipazo_nucleo::exportar::Pedido;
use clipazo_nucleo::juegos::{ejecutable, reconocer, Reglas};
use clipazo_nucleo::placa::Signo;
use base64::Engine;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, ICoreWebView2_3, COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use windows_core::{h, Interface, HSTRING};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const VENTANA: &str = "principal";
const BANDEJA: &str = "clipazo";

struct Aplicacion {
    motor: Servicio,
    ajustes: Mutex<Ajustes>,
    /// Un problema al arrancar que la ventana debe contar.
    aviso: Option<String>,
    /// Solo existe mientras alguien mira el panel de rendimiento.
    medidor: Mutex<Option<Medidor>>,
}

impl Aplicacion {
    fn carpeta(&self) -> PathBuf {
        carpeta(&self.ajustes.lock().unwrap())
    }
}

type R<T> = Result<T, String>;

fn texto(e: impl std::fmt::Display) -> String {
    format!("{e:#}")
}

#[derive(Serialize)]
struct Inicio {
    ajustes: Ajustes,
    carpeta: PathBuf,
    aviso: Option<String>,
    version: &'static str,
    /// Alto y ritmo de la mejor pantalla conectada.
    pantalla: (u32, u32),
}

#[tauri::command]
fn inicio(app: State<Aplicacion>) -> Inicio {
    // En una línea aparte: el candado debe soltarse antes de pedir la carpeta.
    let ajustes = app.ajustes.lock().unwrap().clone();
    Inicio {
        carpeta: carpeta(&ajustes),
        ajustes,
        aviso: app.aviso.clone(),
        version: env!("CARGO_PKG_VERSION"),
        pantalla: ventanas::pantalla(),
    }
}

#[tauri::command]
fn estado(app: State<Aplicacion>) -> Estado {
    app.motor.estado()
}

#[tauri::command(async)]
fn cambiar_ajustes(app: State<Aplicacion>, ajustes: Ajustes) -> R<()> {
    let mut actual = app.ajustes.lock().unwrap();
    let mut nuevos = ajustes.limitar();
    // La ventana no puede redirigir los clips a otra carpeta: eso se cambia en el archivo.
    nuevos.captura.carpeta = actual.captura.carpeta.clone();
    escribir_ajustes(&nuevos).map_err(texto)?;
    app.motor.ajustar(nuevos.clone());
    *actual = nuevos;
    Ok(())
}

#[tauri::command]
fn guardar(app: State<Aplicacion>, segundos: u32) {
    app.motor.guardar(segundos.clamp(1, 600));
}

#[tauri::command(async)]
fn clips(app: State<Aplicacion>) -> Vec<Clip> {
    biblioteca::listar(&app.carpeta())
}

#[tauri::command(async)]
fn cambiar_clip(app: State<Aplicacion>, ruta: PathBuf, titulo: Option<String>, fijado: Option<bool>) -> R<()> {
    biblioteca::cambiar(&app.carpeta(), &ruta, titulo, fijado).map_err(texto)
}

#[tauri::command(async)]
fn tirar(app: State<Aplicacion>, ruta: PathBuf) -> R<()> {
    biblioteca::tirar(&app.carpeta(), &ruta).map_err(texto)
}

#[tauri::command(async)]
fn recuperar(app: State<Aplicacion>, ruta: PathBuf) -> R<()> {
    biblioteca::recuperar(&app.carpeta(), &ruta).map_err(texto)
}

/// Exporta y deja el archivo en el portapapeles, listo para pegar en un chat.
#[tauri::command(async)]
fn exportar(app: State<Aplicacion>, ruta: PathBuf, pedido: Pedido) -> R<PathBuf> {
    let base = app.carpeta();
    biblioteca::validar(&base, &ruta).map_err(texto)?;
    let marca = app.ajustes.lock().unwrap().marca.clone();
    let salida = editor::exportar(&ruta, pedido, &base.join("Exportados"), &marca).map_err(texto)?;
    portapapeles::copiar_archivo(&salida)
        .map_err(|e| format!("El clip quedó en {}, pero no se pudo copiar: {e:#}", salida.display()))?;
    Ok(salida)
}

/// Copia el clip tal como está: no hay nada que esperar.
#[tauri::command(async)]
fn copiar(app: State<Aplicacion>, ruta: PathBuf) -> R<()> {
    biblioteca::validar(&app.carpeta(), &ruta).map_err(texto)?;
    portapapeles::copiar_archivo(&ruta).map_err(texto)
}

/// Busca reacciones en un clip guardado antes de que existiera su línea de sonido.
#[tauri::command(async)]
fn analizar(app: State<Aplicacion>, ruta: PathBuf) -> R<Ficha> {
    biblioteca::validar(&app.carpeta(), &ruta).map_err(texto)?;
    editor::analizar(&ruta, leer_voz()).map_err(texto)
}

/// Cambia la emoción de un momento o, sin emoción, lo quita.
#[tauri::command(async)]
fn corregir(app: State<Aplicacion>, ruta: PathBuf, t: f64, emocion: Option<Emocion>) -> R<Ficha> {
    biblioteca::corregir(&app.carpeta(), &ruta, t, emocion).map_err(texto)
}

#[derive(Serialize)]
struct Programa {
    exe: String,
    titulo: String,
    juego: Option<String>,
}

/// Lo que está abierto ahora, para agregar un juego que no se reconoció solo.
#[tauri::command(async)]
fn programas(app: State<Aplicacion>) -> Vec<Programa> {
    let c = app.ajustes.lock().unwrap().captura.clone();
    let reglas = Reglas { agregados: &c.juegos, ignorados: &c.ignorados, detectar: c.detectar };
    ventanas::abiertos()
        .into_iter()
        .map(|(ruta, titulo)| {
            let p = reconocer(&ruta, &reglas, || ventanas::windows_dice_juego(&ruta), || ventanas::titulo_de(&ruta));
            Programa { exe: ejecutable(&ruta).into(), titulo, juego: p.map(|p| p.nombre) }
        })
        .filter(|p| !["clipazo.exe", "explorer.exe", "applicationframehost.exe", "textinputhost.exe"].contains(&p.exe.to_lowercase().as_str()))
        .collect()
}

#[tauri::command(async)]
fn crear_edit(app: State<Aplicacion>, ruta: PathBuf) -> R<PathBuf> {
    biblioteca::validar(&app.carpeta(), &ruta).map_err(texto)?;
    let a = app.ajustes.lock().unwrap().clone();
    editor::editar(&ruta, &a.edicion, &a.marca).map_err(texto)
}

/// La ventana dibuja la miniatura una vez y aquí queda guardada junto al clip.
#[tauri::command(async)]
fn poner_miniatura(app: State<Aplicacion>, ruta: PathBuf, jpeg: Vec<u8>) -> R<()> {
    biblioteca::poner_miniatura(&app.carpeta(), &ruta, &jpeg).map_err(texto)
}

#[tauri::command]
fn probar_aviso(volumen: f32) {
    sonar(Aviso::Clip, volumen);
}

/// Muestra en la pantalla principal el aviso que sale sobre el juego.
#[tauri::command]
fn probar_en_juego(app: State<Aplicacion>, juego: String) {
    let a = app.ajustes.lock().unwrap().clone();
    let detalle = format!("{} s · {juego}", a.captura.clip);
    let n = Noticia { titulo: "Clip guardado".into(), detalle, juego, acento: a.apariencia.color(), signo: Signo::Visto };
    placa::mostrar(n, a.en_juego.lugar, None);
}

#[derive(Serialize)]
struct Logo {
    juego: String,
    imagen: String,
    color: Option<[u8; 3]>,
}

/// Los logos que se encontraron en los juegos instalados.
#[tauri::command(async)]
fn ver_logos(juegos: Vec<String>) -> Vec<Logo> {
    let faltan: Vec<_> = juegos.iter().filter(|j| logos::leer(j).is_none()).cloned().collect();
    logos::buscar(&faltan);
    juegos
        .into_iter()
        .filter_map(|juego| {
            let l = logos::leer(&juego)?;
            let imagen = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&l.png));
            Some(Logo { juego, imagen, color: l.color })
        })
        .collect()
}

/// Lo que puede comprimir el video en este equipo.
#[tauri::command(async)]
fn graficas() -> Vec<tarjetas::Opcion> {
    tarjetas::opciones()
}

/// Mide cuánto rinde cada una. Las pone a trabajar a fondo, así que no se hace mientras se graba.
#[tauri::command(async)]
fn comparar_graficas(app: State<Aplicacion>) -> R<Vec<tarjetas::Medida>> {
    if app.motor.estado().juego.is_some() {
        return Err("Cierra el juego para comparar: la prueba usa toda la gráfica unos segundos".into());
    }
    let c = app.ajustes.lock().unwrap().captura.clone();
    clipazo_motor::preparar().map_err(texto)?;
    let (alto, _) = ventanas::pantalla();
    tarjetas::comparar(&c, (alto * 16 / 9, alto)).map_err(texto)
}

/// Lo que gasta Clipazo desde la consulta anterior. La primera no tiene con qué comparar.
#[tauri::command(async)]
fn consumo(app: State<Aplicacion>) -> Option<Consumo> {
    let mut m = app.medidor.lock().unwrap();
    match m.as_mut() {
        Some(m) => Some(m.medir()),
        None => {
            *m = Some(Medidor::default());
            None
        }
    }
}

#[tauri::command]
fn soltar_consumo(app: State<Aplicacion>) {
    *app.medidor.lock().unwrap() = None;
}

#[tauri::command(async)]
fn rendimientos() -> Vec<banco::Medicion> {
    banco::historial()
}

/// Corre la prueba corta y devuelve todas las mediciones, la nueva al final.
#[tauri::command(async)]
fn medir_rendimiento(app: State<Aplicacion>, avance: tauri::ipc::Channel<banco::Paso>) -> R<Vec<banco::Medicion>> {
    if app.motor.grabando() {
        return Err("Cierra el juego para medir: la prueba usa la gráfica y te quitaría cuadros".into());
    }
    let ajustes = app.ajustes.lock().unwrap().clone();
    let m = banco::correr(&app.motor, &ajustes, &banco::Plan::CORTO, |p| drop(avance.send(p))).map_err(texto)?;
    banco::anotar(&m).map_err(texto)
}

/// La interfaz ya tiene algo dibujado: recién ahora se muestra.
#[tauri::command]
fn lista(ventana: tauri::WebviewWindow) {
    if !ventana.is_visible().unwrap_or(true) {
        let _ = ventana.show();
        let _ = ventana.set_focus();
    }
}

/// Abre el Explorador con el archivo seleccionado.
#[tauri::command(async)]
fn mostrar_archivo(app: State<Aplicacion>, ruta: PathBuf) -> R<()> {
    use std::os::windows::process::CommandExt;
    biblioteca::validar(&app.carpeta(), &ruta).map_err(texto)?;
    let orden = format!("/select,\"{}\"", ruta.display());
    std::process::Command::new("explorer").raw_arg(orden).spawn().map(|_| ()).map_err(texto)
}

#[tauri::command(async)]
fn abrir_carpeta(app: State<Aplicacion>) -> R<()> {
    let c = app.carpeta();
    std::fs::create_dir_all(&c).map_err(texto)?;
    std::process::Command::new("explorer").arg(c).spawn().map(|_| ()).map_err(texto)
}

/// La ventana lee los videos directamente de la carpeta: verlos no le da trabajo a este proceso,
/// que puede estar grabando.
unsafe fn compartir(w: &tauri::webview::PlatformWebview, clips: &Path) -> windows_core::Result<()> {
    let web: ICoreWebView2_3 = w.controller().CoreWebView2()?.cast()?;
    let carpeta = HSTRING::from(clips.as_os_str());
    web.SetVirtualHostNameToFolderMapping(h!("clips.localhost"), &carpeta, COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW)
}

/// Con la ventana atrás, WebView2 suelta lo que guardaba por si acaso: hasta cientos de MB de video.
unsafe fn ahorrar(w: &tauri::webview::PlatformWebview, atras: bool) -> windows_core::Result<()> {
    let web: ICoreWebView2_19 = w.controller().CoreWebView2()?.cast()?;
    let (bajo, normal) = (COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
    web.SetMemoryUsageTargetLevel(if atras { bajo } else { normal })
}

/// Crear una ventana desde un evento bloquea Windows, así que se hace en otro hilo.
fn mostrar(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(v) = app.get_webview_window(VENTANA) {
            let _ = v.unminimize();
            let _ = v.show();
            let _ = v.set_focus();
            return;
        }
        let clips = app.state::<Aplicacion>().carpeta();
        let r = WebviewWindowBuilder::new(&app, VENTANA, WebviewUrl::default())
            .title("Clipazo")
            .inner_size(1240.0, 860.0)
            .min_inner_size(420.0, 520.0)
            // La barra de título la dibuja la propia interfaz.
            .decorations(false)
            .shadow(true)
            .background_color(tauri::window::Color(6, 8, 12, 255))
            // Aparece cuando la interfaz avisa que ya está dibujada.
            .visible(false)
            .build()
            .and_then(|v| v.with_webview(move |w| {
                if let Err(e) = unsafe { compartir(&w, &clips) } {
                    eprintln!("La ventana no podrá mostrar los videos: {e}");
                }
            }));
        match r {
            // Si la interfaz no responde, mejor una ventana a medias que ninguna.
            Ok(()) => {
                std::thread::sleep(std::time::Duration::from_millis(2500));
                app.get_webview_window(VENTANA).into_iter().for_each(lista);
            }
            Err(e) => eprintln!("No se pudo abrir la ventana: {e}"),
        }
    });
}

/// Un edit interrumpido, por apagar el PC por ejemplo, deja un archivo a medias que nadie ve.
fn limpiar(app: &AppHandle) {
    let sobras = biblioteca::a_medias(&app.state::<Aplicacion>().carpeta());
    if !sobras.is_empty() {
        let _ = trash::delete_all(sobras);
    }
}

/// Lo eliminado va a la Papelera de Windows: todavía se puede recuperar desde ahí.
fn vaciar(app: &AppHandle) {
    let p = biblioteca::papelera(&app.state::<Aplicacion>().carpeta());
    if p.exists() {
        let _ = trash::delete(p);
    }
}

/// El icono de la bandeja lleva un punto mientras se graba. Solo se dibuja cuando algo cambia.
fn senalar(app: &AppHandle, juego: Option<String>) {
    let (Some(bandeja), Some(icono)) = (app.tray_by_id(BANDEJA), app.default_window_icon()) else { return };
    let (ancho, alto) = (icono.width(), icono.height());
    let mut puntos = icono.rgba().to_vec();
    if juego.is_some() {
        let radio = ancho as f32 * 0.26;
        for (i, p) in puntos.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i as u32 % ancho) as f32 + 0.5, (i as u32 / ancho) as f32 + 0.5);
            let lejos = (x - (ancho as f32 - radio)).hypot(y - (alto as f32 - radio));
            // Un aro oscuro separa el punto del resto del icono.
            let tapa = |hasta: f32| (hasta - lejos + 0.5).clamp(0.0, 1.0);
            for (color, cubre) in [([12, 14, 19, 255], tapa(radio)), ([255, 59, 59, 255], tapa(radio * 0.74))] {
                for (v, c) in p.iter_mut().zip(color) {
                    *v = (*v as f32 + (c as f32 - *v as f32) * cubre) as u8;
                }
            }
        }
    }
    let _ = bandeja.set_icon(Some(Image::new_owned(puntos, ancho, alto)));
    let _ = bandeja.set_tooltip(Some(juego.map_or("Clipazo".into(), |j| format!("Clipazo graba {j}"))));
}

fn main() {
    // Tauri abriría un hilo por cada núcleo del procesador; con cuatro sobra.
    let hilos = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().expect("sin hilos");
    tauri::async_runtime::set(hilos.handle().clone());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| mostrar(app)))
        .invoke_handler(tauri::generate_handler![
            inicio,
            estado,
            cambiar_ajustes,
            guardar,
            clips,
            cambiar_clip,
            tirar,
            recuperar,
            exportar,
            crear_edit,
            copiar,
            analizar,
            corregir,
            programas,
            abrir_carpeta,
            poner_miniatura,
            probar_aviso,
            probar_en_juego,
            ver_logos,
            graficas,
            comparar_graficas,
            consumo,
            soltar_consumo,
            rendimientos,
            medir_rendimiento,
            lista,
            mostrar_archivo
        ])
        .on_window_event(|v, e| {
            if let WindowEvent::Destroyed = e {
                *v.state::<Aplicacion>().medidor.lock().unwrap() = None;
            }
            if let (WindowEvent::Focused(foco), Some(w)) = (e, v.app_handle().get_webview_window(VENTANA)) {
                let atras = !foco;
                // Un WebView2 antiguo puede no saber hacerlo; no es grave.
                let _ = w.with_webview(move |w| drop(unsafe { ahorrar(&w, atras) }));
            }
        })
        .setup(|app| {
            let (ajustes, aviso) = match leer_ajustes() {
                Ok(a) => (a, None),
                Err(e) => {
                    let copia = preservar_ajustes().map(|c| format!(" Guardé una copia en {}.", c.display()));
                    (Ajustes::default(), Some(format!("Volví a los ajustes de fábrica. {e:#}.{}", copia.unwrap_or_default())))
                }
            };
            let clips = carpeta(&ajustes);
            std::fs::create_dir_all(&clips)?;

            let h = app.handle().clone();
            let motor = Servicio::iniciar(ajustes.clone(), move |e| {
                let juego = match &e {
                    Evento::Grabando(juego) => Some(Some(juego.clone())),
                    Evento::Fin(_) => Some(None),
                    _ => None,
                };
                if let Some(juego) = juego {
                    let app = h.clone();
                    // El motor no espera: quizá la bandeja todavía no existe, o ya se está cerrando todo.
                    let _ = h.run_on_main_thread(move || senalar(&app, juego));
                }
                let _ = h.emit("motor", e);
            })?;
            app.manage(Aplicacion { motor, ajustes: Mutex::new(ajustes), aviso, medidor: Mutex::default() });
            vaciar(app.handle());
            limpiar(app.handle());

            let abrir = MenuItem::with_id(app, "abrir", "Abrir Clipazo", true, None::<&str>)?;
            let salir = MenuItem::with_id(app, "salir", "Salir y dejar de grabar", true, None::<&str>)?;
            let mut bandeja = TrayIconBuilder::with_id(BANDEJA)
                .tooltip("Clipazo")
                .menu(&Menu::with_items(app, &[&abrir, &salir])?)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "abrir" => mostrar(app),
                    "salir" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|t, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        mostrar(t.app_handle());
                    }
                });
            if let Some(i) = app.default_window_icon() {
                bandeja = bandeja.icon(i.clone());
            }
            bandeja.build(app)?;
            mostrar(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar Clipazo")
        .run(|app, e| match e {
            // Cerrar la ventana libera su memoria; el motor sigue en la bandeja.
            RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
            RunEvent::Exit => vaciar(app),
            _ => {}
        });
}
