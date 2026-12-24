//! La aplicación: el motor vive en la bandeja y la ventana se crea solo cuando se necesita.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use clipazo_motor::servicio::{Estado, Servicio};
use clipazo_motor::{carpeta, editor, escribir_ajustes, leer_ajustes, portapapeles, preservar_ajustes};
use clipazo_nucleo::ajustes::Ajustes;
use clipazo_nucleo::biblioteca::{self, Clip};
use clipazo_nucleo::exportar::Pedido;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const VENTANA: &str = "principal";

struct Aplicacion {
    motor: Servicio,
    ajustes: Mutex<Ajustes>,
    /// Un problema al arrancar que la ventana debe contar.
    aviso: Option<String>,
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
}

#[tauri::command]
fn inicio(app: State<Aplicacion>) -> Inicio {
    // En una línea aparte: el candado debe soltarse antes de pedir la carpeta.
    let ajustes = app.ajustes.lock().unwrap().clone();
    Inicio { carpeta: carpeta(&ajustes), ajustes, aviso: app.aviso.clone() }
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
fn exportar(app: State<Aplicacion>, ventana: WebviewWindow, ruta: PathBuf, pedido: Pedido) -> R<PathBuf> {
    let base = app.carpeta();
    biblioteca::validar(&base, &ruta).map_err(texto)?;
    let salida = editor::exportar(&ruta, pedido, &base.join("Exportados")).map_err(texto)?;
    let dueno = ventana.hwnd().map_err(texto)?.0 as isize;
    portapapeles::copiar_archivo(&salida, dueno)
        .map_err(|e| format!("El clip quedó en {}, pero no se pudo copiar: {e:#}", salida.display()))?;
    Ok(salida)
}

#[tauri::command(async)]
fn crear_edit(app: State<Aplicacion>, ruta: PathBuf) -> R<PathBuf> {
    biblioteca::validar(&app.carpeta(), &ruta).map_err(texto)?;
    let edicion = app.ajustes.lock().unwrap().edicion.clone();
    editor::editar(&ruta, &edicion).map_err(texto)
}

#[tauri::command(async)]
fn abrir_carpeta(app: State<Aplicacion>) -> R<()> {
    let c = app.carpeta();
    std::fs::create_dir_all(&c).map_err(texto)?;
    std::process::Command::new("explorer").arg(c).spawn().map(|_| ()).map_err(texto)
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
        let r = WebviewWindowBuilder::new(&app, VENTANA, WebviewUrl::default())
            .title("Clipazo")
            .inner_size(1240.0, 860.0)
            .min_inner_size(420.0, 520.0)
            .background_color(tauri::window::Color(18, 25, 28, 255))
            .build();
        if let Err(e) = r {
            eprintln!("No se pudo abrir la ventana: {e}");
        }
    });
}

/// Lo eliminado va a la Papelera de Windows: todavía se puede recuperar desde ahí.
fn vaciar(app: &AppHandle) {
    let p = biblioteca::papelera(&app.state::<Aplicacion>().carpeta());
    if p.exists() {
        let _ = trash::delete(p);
    }
}

fn main() {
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
            abrir_carpeta
        ])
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
            app.asset_protocol_scope().allow_directory(&clips, true)?;

            let h = app.handle().clone();
            let motor = Servicio::iniciar(ajustes.clone(), move |e| {
                let _ = h.emit("motor", e);
            })?;
            app.manage(Aplicacion { motor, ajustes: Mutex::new(ajustes), aviso });
            vaciar(app.handle());

            let abrir = MenuItem::with_id(app, "abrir", "Abrir Clipazo", true, None::<&str>)?;
            let salir = MenuItem::with_id(app, "salir", "Salir y dejar de grabar", true, None::<&str>)?;
            let mut bandeja = TrayIconBuilder::new()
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
