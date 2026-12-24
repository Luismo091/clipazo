//! Qué programa es un juego, cómo se llama y cuánto conviene guardar alrededor de una reacción.

#[derive(Clone, Debug, PartialEq)]
pub struct Perfil {
    pub nombre: String,
    /// Nombre del ejecutable, para poder ignorarlo después.
    pub exe: String,
    /// Segundos antes de la primera reacción.
    pub adelanto: f64,
    /// Segundos después de la última.
    pub cola: f64,
}

const CONOCIDOS: &[(&str, &str, f64, f64)] = &[
    // Rondas cortas y bajas rápidas.
    ("valorant-win64-shipping.exe", "VALORANT", 12.0, 5.0),
    // Las peleas con construcción duran más.
    ("fortniteclient-win64-shipping.exe", "Fortnite", 18.0, 6.0),
    ("cs2.exe", "Counter-Strike 2", 12.0, 5.0),
    ("league of legends.exe", "League of Legends", 18.0, 6.0),
    ("rocketleague.exe", "Rocket League", 10.0, 6.0),
    ("r5apex.exe", "Apex Legends", 18.0, 6.0),
    ("r5apex_dx12.exe", "Apex Legends", 18.0, 6.0),
    ("marvel-win64-shipping.exe", "Marvel Rivals", 14.0, 6.0),
    ("overwatch.exe", "Overwatch", 14.0, 6.0),
    ("lion-win64-shipping.exe", "2XKO", 12.0, 5.0),
    ("fsd-win64-shipping.exe", "Deep Rock Galactic", 15.0, 8.0),
    ("phasmophobia.exe", "Phasmophobia", 15.0, 10.0),
    ("javaw.exe", "Minecraft", 15.0, 6.0),
    ("robloxplayerbeta.exe", "Roblox", 15.0, 6.0),
];

/// Tiendas, lanzadores y utilidades que viven junto a los juegos o que Windows confunde con uno.
const NO_SON: &[&str] = &[
    "steam", "steamwebhelper", "epicgameslauncher", "epicwebhelper", "riotclientservices", "riotclientux",
    "riot client", "leagueclient", "leagueclientux", "leagueclientuxrender", "battle.net", "blizzard battle.net",
    "galaxyclient", "ubisoftconnect", "upc", "eadesktop", "ealauncher", "origin", "xboxpcapp", "gamebar",
    "playnite.desktopapp", "playnite.fullscreenapp", "wallpaper32", "wallpaper64", "wallpaperui", "wallpaperservice32",
    "obs64", "obs32", "discord", "spotify", "chrome", "msedge", "firefox", "opera", "brave", "vrserver",
    "vrmonitor", "soundpad", "blender", "explorer", "clipazo", "medal", "outplayed", "overwolf", "vlc",
];

/// Partes del nombre que delatan un instalador, un reporte de errores o un lanzador.
const SOSPECHAS: &[&str] =
    &["launcher", "crash", "setup", "install", "unins", "redist", "updater", "helper", "anticheat", "easyanticheat", "beservice"];

/// Carpetas donde las tiendas instalan juegos. La que sigue suele llevar el nombre del juego.
const TIENDAS: &[&str] =
    &["\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\xboxgames\\", "\\gog games\\", "\\gog galaxy\\games\\", "\\ea games\\", "\\ubisoft game launcher\\games\\"];

pub fn ejecutable(ruta: &str) -> &str {
    ruta.rsplit(['\\', '/']).next().unwrap_or(ruta)
}

fn sin_exe(exe: &str) -> &str {
    if exe.to_lowercase().ends_with(".exe") { &exe[..exe.len() - 4] } else { exe }
}

fn esta(lista: &[String], exe: &str) -> bool {
    lista.iter().any(|e| e.eq_ignore_ascii_case(exe))
}

/// Lo que el jugador decidió sobre qué cuenta como juego.
pub struct Reglas<'a> {
    pub agregados: &'a [String],
    pub ignorados: &'a [String],
    pub detectar: bool,
}

/// `de_windows` dice si Windows lo tiene anotado como juego y `titulo` lee el nombre que declara
/// el programa. Se consultan solo si hacen falta.
pub fn reconocer(ruta: &str, r: &Reglas, de_windows: impl FnOnce() -> bool, titulo: impl FnOnce() -> Option<String>) -> Option<Perfil> {
    let exe = ejecutable(ruta);
    let bajo = exe.to_lowercase();
    if esta(r.ignorados, exe) {
        return None;
    }
    let agregado = esta(r.agregados, exe);
    if let Some((_, nombre, adelanto, cola)) = CONOCIDOS.iter().find(|j| j.0 == bajo) {
        // Java también abre otros programas: solo cuenta si Windows lo vio como juego.
        if agregado || bajo != "javaw.exe" || de_windows() {
            return Some(Perfil { nombre: nombre.to_string(), exe: exe.into(), adelanto: *adelanto, cola: *cola });
        }
        return None;
    }
    if !agregado {
        let base = sin_exe(&bajo);
        let ajeno = NO_SON.contains(&base) || SOSPECHAS.iter().any(|s| base.contains(s));
        if !r.detectar || ajeno || !(de_tienda(ruta).is_some() || de_windows()) {
            return None;
        }
    }
    Some(Perfil { nombre: nombrar(ruta, titulo()), exe: exe.into(), adelanto: 15.0, cola: 6.0 })
}

/// La carpeta del juego dentro de su tienda.
fn de_tienda(ruta: &str) -> Option<&str> {
    // Solo ASCII cambia de mayúscula, así que las posiciones coinciden.
    let baja = ruta.to_ascii_lowercase();
    TIENDAS.iter().find_map(|t| {
        let resto = &ruta[baja.find(t)? + t.len()..];
        resto.split_once('\\').map(|(carpeta, _)| carpeta)
    })
}

fn nombrar(ruta: &str, titulo: Option<String>) -> String {
    let generico = |t: &str| {
        let t = t.to_lowercase();
        t.len() < 2 || ["bootstrap", "unreal", "unity", "ue4", "ue5", "shipping", "game client", "launcher"].iter().any(|g| t.contains(g))
    };
    let steam = ruta.to_ascii_lowercase().contains("\\steamapps\\common\\");
    let carpeta = de_tienda(ruta).map(str::to_string);
    let titulo = titulo.map(|t| t.replace(['™', '®', '©'], "").trim().to_string()).filter(|t| !generico(t));
    // En Steam la carpeta es el nombre del juego; en las demás tiendas suele ser un código.
    let nombre = if steam { carpeta.or(titulo) } else { titulo.or(carpeta) };
    let exe = sin_exe(ejecutable(ruta));
    let corto = exe.split("-Win64").next().unwrap_or(exe);
    limpio(&nombre.unwrap_or_else(|| corto.to_string()))
}

/// Sirve como nombre de carpeta en Windows.
fn limpio(n: &str) -> String {
    let n: String = n.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).take(60).collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ");
    let n = n.trim_matches(['.', ' ']);
    if n.is_empty() { "Juego".into() } else { n.into() }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ver(ruta: &str, windows: bool, titulo: Option<&str>) -> Option<String> {
        let r = Reglas { agregados: &["MiJuego.exe".into()], ignorados: &["Molesto.exe".into()], detectar: true };
        reconocer(ruta, &r, || windows, || titulo.map(String::from)).map(|p| p.nombre)
    }

    #[test]
    fn reconoce_los_juegos_principales() {
        assert_eq!(ver("C:\\Riot Games\\VALORANT\\live\\VALORANT-Win64-Shipping.exe", false, None).unwrap(), "VALORANT");
        assert_eq!(ver("D:\\x\\FortniteClient-Win64-Shipping.exe", false, None).unwrap(), "Fortnite");
        assert_eq!(ver("C:\\Windows\\explorer.exe", false, None), None);
        assert_eq!(ver("C:\\x\\mijuego.exe", false, None).unwrap(), "mijuego");
    }

    #[test]
    fn descubre_juegos_que_no_conoce() {
        let steam = "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Hollow Knight\\hollow_knight.exe";
        assert_eq!(ver(steam, false, Some("Unity")).unwrap(), "Hollow Knight");
        // Instalado en cualquier parte, pero Windows sabe que es un juego.
        assert_eq!(ver("D:\\Star Rail Games\\StarRail.exe", true, Some("Honkai: Star Rail™")).unwrap(), "Honkai Star Rail");
        let epic = "C:\\Program Files\\Epic Games\\HogwartsLegacy\\Phoenix\\HogwartsLegacy.exe";
        assert_eq!(ver(epic, false, Some("BootstrapPackagedGame")).unwrap(), "HogwartsLegacy");
        assert_eq!(ver("C:\\Java\\javaw.exe", true, None).unwrap(), "Minecraft");
    }

    #[test]
    fn no_graba_lanzadores_ni_programas() {
        for ruta in [
            "C:\\Riot Games\\League of Legends\\LeagueClientUx.exe",
            "C:\\Program Files (x86)\\Steam\\steamapps\\common\\wallpaper_engine\\wallpaper64.exe",
            "C:\\Program Files (x86)\\Epic Games\\Launcher\\Portal\\EpicGamesLauncher.exe",
            "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Juego\\UnityCrashHandler64.exe",
            "C:\\juegos\\Molesto.exe",
        ] {
            assert_eq!(ver(ruta, true, None), None, "{ruta}");
        }
        assert_eq!(ver("C:\\Java\\javaw.exe", false, None), None);
        assert_eq!(ver("C:\\Program Files\\Google\\chrome.exe", true, None), None);
    }

    #[test]
    fn se_puede_apagar_y_el_nombre_sirve_de_carpeta() {
        let r = Reglas { agregados: &[], ignorados: &[], detectar: false };
        assert_eq!(reconocer("C:\\Steam\\steamapps\\common\\A\\a.exe", &r, || true, || None), None);
        assert_eq!(limpio(" ¿Qué? <Juego>: 2.. "), "¿Qué Juego 2");
        assert_eq!(limpio("..."), "Juego");
    }
}
