//! Qué ejecutable es cada juego y cuánto conviene guardar antes y después de una reacción.

#[derive(Clone, Debug, PartialEq)]
pub struct Perfil {
    pub nombre: String,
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
    ("marvel-win64-shipping.exe", "Marvel Rivals", 14.0, 6.0),
    ("fsd-win64-shipping.exe", "Deep Rock Galactic", 15.0, 8.0),
    ("phasmophobia.exe", "Phasmophobia", 15.0, 10.0),
];

/// `extra` son los ejecutables que el jugador agregó en sus ajustes.
pub fn perfil(exe: &str, extra: &[String]) -> Option<Perfil> {
    let exe = exe.to_lowercase();
    if let Some((_, nombre, adelanto, cola)) = CONOCIDOS.iter().find(|j| j.0 == exe) {
        return Some(Perfil { nombre: nombre.to_string(), adelanto: *adelanto, cola: *cola });
    }
    extra.iter().find(|e| e.to_lowercase() == exe).map(|e| Perfil {
        nombre: e.trim_end_matches(".exe").to_string(),
        adelanto: 15.0,
        cola: 6.0,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_los_juegos_principales() {
        assert_eq!(perfil("VALORANT-Win64-Shipping.exe", &[]).unwrap().nombre, "VALORANT");
        assert_eq!(perfil("FortniteClient-Win64-Shipping.exe", &[]).unwrap().nombre, "Fortnite");
        assert_eq!(perfil("explorer.exe", &[]), None);
        assert_eq!(perfil("mijuego.exe", &["MiJuego.exe".into()]).unwrap().nombre, "MiJuego");
    }
}
