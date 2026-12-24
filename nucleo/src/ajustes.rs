//! Ajustes en un archivo de texto que se puede editar a mano.

use crate::edicion::Formato;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ajustes {
    pub captura: Captura,
    pub atajos: Atajos,
    pub automatico: Automatico,
    pub sonido: Sonido,
    pub en_juego: EnJuego,
    pub compartir: Compartir,
    pub marca: MarcaDeAgua,
    pub edicion: Edicion,
    pub apariencia: Apariencia,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Apariencia {
    pub tema: String,
    pub acento: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sonido {
    /// Volumen del aviso al guardar, de 0 (apagado) a 1.
    pub aviso: f32,
}

/// El aviso que aparece sobre el juego.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EnJuego {
    pub aviso: bool,
    pub lugar: Lugar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lugar {
    Izquierda,
    Centro,
    Derecha,
}

impl Default for EnJuego {
    fn default() -> Self {
        Self { aviso: true, lugar: Lugar::Centro }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Compartir {
    /// Deja cada clip en el portapapeles al guardarlo con el atajo.
    pub copiar: bool,
    /// Lo que admite la cuenta de Discord por archivo.
    pub discord_mb: u32,
}

impl Default for Compartir {
    fn default() -> Self {
        Self { copiar: false, discord_mb: 20 }
    }
}

/// El logo y tu nombre en una esquina de lo que compartes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MarcaDeAgua {
    pub activa: bool,
    /// Tu nick. Vacío dice Clipazo.
    pub texto: String,
    pub lugar: Esquina,
    /// Cuánto se nota, de 0.2 a 1.
    pub fuerza: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Esquina {
    ArribaIzquierda,
    ArribaDerecha,
    AbajoIzquierda,
    AbajoDerecha,
}

impl Default for MarcaDeAgua {
    fn default() -> Self {
        Self { activa: false, texto: String::new(), lugar: Esquina::AbajoDerecha, fuerza: 0.6 }
    }
}

impl Default for Sonido {
    fn default() -> Self {
        Self { aviso: 0.7 }
    }
}

impl Apariencia {
    /// El color principal, para lo que se dibuja fuera de la ventana.
    pub fn color(&self) -> [u8; 3] {
        match self.acento.as_str() {
            "ambar" => [0xf2, 0xbf, 0x3a],
            "hielo" => [0x74, 0xc3, 0xf0],
            "menta" => [0x66, 0xcf, 0xa0],
            _ => [0xff, 0x7a, 0x45],
        }
    }
}

impl Default for Apariencia {
    fn default() -> Self {
        Self { tema: "negro".into(), acento: "brasa".into() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Captura {
    pub encendida: bool,
    /// Segundos que la cinta recuerda.
    pub memoria: u32,
    /// Segundos que guarda el atajo.
    pub clip: u32,
    pub alto: u32,
    pub fps: u32,
    pub mbps: u32,
    pub microfono: bool,
    /// Quién comprime el video: `auto`, `procesador` o el nombre de una tarjeta gráfica.
    pub grafica: String,
    /// Vacío usa Videos\Clipazo.
    pub carpeta: String,
    /// Reconocer cualquier juego, no solo los de la lista.
    pub detectar: bool,
    /// Ejecutables que también cuentan como juego.
    pub juegos: Vec<String>,
    /// Ejecutables que nunca se graban.
    pub ignorados: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Atajos {
    pub guardar: String,
    pub marcar: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Automatico {
    pub activo: bool,
    /// Reacciones en el micrófono.
    pub voz: bool,
    /// Subidas de golpe en el sonido del juego.
    pub juego: bool,
    pub sensibilidad: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Edicion {
    /// Edita los clips automáticos por su cuenta al cerrar el juego.
    pub activa: bool,
    pub formato: Formato,
    pub camara_lenta: bool,
    pub acercar: bool,
    pub bajar_juego: bool,
    /// Pone sobre el video el emoji de cada reacción.
    pub emojis: bool,
    pub intensidad: f32,
}

impl Default for Captura {
    fn default() -> Self {
        Self {
            encendida: true,
            memoria: 120,
            clip: 30,
            alto: 1080,
            fps: 60,
            mbps: 20,
            microfono: true,
            grafica: "auto".into(),
            carpeta: String::new(),
            detectar: true,
            juegos: Vec::new(),
            ignorados: Vec::new(),
        }
    }
}

impl Default for Atajos {
    fn default() -> Self {
        Self { guardar: "F8".into(), marcar: "F7".into() }
    }
}

impl Default for Automatico {
    fn default() -> Self {
        Self { activo: true, voz: true, juego: false, sensibilidad: 0.5 }
    }
}

impl Default for Edicion {
    fn default() -> Self {
        // Editar gasta procesador: queda para quien lo pida.
        Self { activa: false, formato: Formato::Completo, camara_lenta: true, acercar: true, bajar_juego: true, emojis: false, intensidad: 0.6 }
    }
}

impl Ajustes {
    pub fn leer(texto: &str) -> Result<Self, String> {
        toml::from_str::<Self>(texto).map(Self::limitar).map_err(|e| e.to_string())
    }

    /// Lleva los valores exagerados a uno que sí funcione.
    pub fn limitar(mut self) -> Self {
        let a = &mut self;
        a.captura.memoria = a.captura.memoria.clamp(15, 600);
        a.captura.clip = a.captura.clip.clamp(5, a.captura.memoria);
        a.captura.alto = a.captura.alto.clamp(360, 2160);
        a.captura.fps = a.captura.fps.clamp(24, 240);
        a.captura.mbps = a.captura.mbps.clamp(2, 200);
        a.compartir.discord_mb = a.compartir.discord_mb.clamp(5, 1000);
        a.marca.texto = a.marca.texto.trim().chars().filter(|c| !c.is_control()).take(24).collect();
        a.marca.fuerza = a.marca.fuerza.clamp(0.2, 1.0);
        self
    }

    pub fn escribir(&self) -> String {
        toml::to_string_pretty(self).expect("los ajustes siempre se pueden escribir")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        let a = Ajustes::default();
        assert_eq!(Ajustes::leer(&a.escribir()).unwrap(), a);
    }

    #[test]
    fn lo_que_falta_queda_por_defecto_y_lo_exagerado_se_limita() {
        let a = Ajustes::leer("[captura]\nmemoria = 20\nclip = 90\nfps = 500").unwrap();
        assert_eq!((a.captura.memoria, a.captura.clip, a.captura.fps), (20, 20, 240));
        assert_eq!(a.atajos.guardar, "F8");
    }

    #[test]
    fn la_marca_de_agua_empieza_apagada_y_se_lee_como_se_escribio() {
        // Un archivo anterior a la marca no la trae.
        assert!(!Ajustes::leer("[compartir]\ncopiar = true").unwrap().marca.activa);
        let marca = MarcaDeAgua { activa: true, texto: "ñandú_33".into(), lugar: Esquina::ArribaIzquierda, fuerza: 0.5 };
        let a = Ajustes { marca, ..Default::default() };
        assert!(a.escribir().contains("lugar = \"arriba-izquierda\""));
        assert_eq!(Ajustes::leer(&a.escribir()).unwrap(), a);
        let m = Ajustes::leer(&format!("[marca]\ntexto = \"  {}\"\nfuerza = 9", "a".repeat(40))).unwrap().marca;
        assert_eq!((m.texto.len(), m.fuerza), (24, 1.0));
    }

    #[test]
    fn avisa_si_hay_un_nombre_mal_escrito() {
        assert!(Ajustes::leer("[captura]\nmemorai = 20").is_err());
    }
}
