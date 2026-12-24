//! Exporta lo que el jugador recortó a mano en el editor.

use crate::edicion::{Entrada, Formato};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Pedido {
    pub ini: f64,
    pub fin: f64,
    pub formato: Formato,
    #[serde(default)]
    pub texto: String,
    /// Volumen del equipo y del micrófono, de 0 a 1.
    pub equipo: f64,
    pub microfono: f64,
    /// Peso máximo, por ejemplo para Discord.
    #[serde(default)]
    pub max_mb: Option<f64>,
    /// Ponerle la marca de agua, si está encendida en los ajustes.
    #[serde(default)]
    pub marca: bool,
}

impl Pedido {
    pub fn revisar(mut self, segundos: f64) -> Result<Self, String> {
        self.ini = self.ini.clamp(0.0, segundos);
        self.fin = self.fin.clamp(0.0, segundos);
        self.equipo = self.equipo.clamp(0.0, 1.0);
        self.microfono = self.microfono.clamp(0.0, 1.0);
        // `!(a >= b)` también descarta valores que no son números.
        if !(self.fin - self.ini >= 0.5) {
            return Err("El recorte debe durar al menos medio segundo".into());
        }
        Ok(self)
    }

    /// Sin cambios de imagen ni sonido se puede cortar sin recodificar.
    pub fn intacto(&self) -> bool {
        self.formato == Formato::Completo
            && self.texto.trim().is_empty()
            && self.equipo == 1.0
            && self.microfono == 1.0
            && self.max_mb.is_none()
            && !self.marca
    }

    /// Kilobits por segundo de video para no pasarse del peso pedido.
    pub fn kbps(&self) -> Option<u32> {
        let total = self.max_mb? * 0.94 * 8000.0 / (self.fin - self.ini);
        Some((total - 128.0).max(150.0) as u32)
    }
}

pub fn cortar(p: &Pedido, archivo: &str, salida: &str) -> Vec<String> {
    let (ini, dura) = (format!("{:.3}", p.ini), format!("{:.3}", p.fin - p.ini));
    ["-hide_banner", "-loglevel", "error", "-y", "-ss", &ini, "-i", archivo, "-t", &dura, "-map", "0", "-c", "copy"]
        .into_iter()
        .chain(["-movflags", "+faststart", salida])
        .map(String::from)
        .collect()
}

/// Ancho y alto con que sale el video.
pub fn tamano(formato: Formato, e: &Entrada, kbps: Option<u32>) -> (u32, u32) {
    let (ancho, alto) = match formato {
        Formato::Completo => (e.ancho, e.alto),
        Formato::Vertical => (1080, 1920),
        Formato::Cuadrado => (1080, 1080),
    };
    // Con poco peso disponible se ve mejor una imagen más chica que una llena de cuadros.
    let lado = match kbps {
        Some(k) if k < 1200 => 480,
        Some(k) if k < 5000 => 720,
        _ => u32::MAX,
    };
    let menor = ancho.min(alto);
    if menor > lado { ((ancho * lado / menor + 1) & !1, (alto * lado / menor + 1) & !1) } else { (ancho, alto) }
}

/// El texto sobre el video y el tamaño de su letra. Si no cabe a lo ancho se parte en dos, y si
/// aun así no cabe se achica.
pub fn renglones(texto: &str, (ancho, alto): (u32, u32)) -> (Vec<String>, f32) {
    let texto = texto.trim();
    let ideal = alto as f32 / 18.0;
    // Una letra ocupa a lo ancho cerca de 0,6 de su alto.
    let cabe = |letras: usize| ideal.min(0.88 * ancho as f32 / (0.6 * letras as f32));
    let letras = texto.chars().count();
    if texto.is_empty() || cabe(letras) >= ideal {
        return (if texto.is_empty() { vec![] } else { vec![texto.into()] }, ideal);
    }
    let mejor = texto
        .match_indices(' ')
        .map(|(i, _)| (texto[..i].trim_end(), texto[i..].trim_start()))
        .map(|(a, b)| (a.chars().count().max(b.chars().count()), a, b))
        .min_by_key(|m| m.0);
    match mejor {
        Some((largo, a, b)) => (vec![a.into(), b.into()], cabe(largo)),
        None => (vec![texto.into()], cabe(letras)),
    }
}

/// Cada renglón del texto se lee de `texto0.txt`, `texto1.txt`… en la carpeta de trabajo, para no tener que escaparlo.
pub fn argumentos(p: &Pedido, e: &Entrada, fuente: &str, salida: &str, codificador: &[&str], kbps: Option<u32>) -> Vec<String> {
    let corte = match p.formato {
        Formato::Completo => "",
        Formato::Vertical => "crop='min(iw,trunc(ih*9/32)*2)':'min(ih,trunc(iw*8/9)*2)',",
        Formato::Cuadrado => "crop='min(iw,ih)':'min(iw,ih)',",
    };
    let (ancho, alto) = tamano(p.formato, e, kbps);
    // Ningún chat ni red social muestra más de 60, y así tarda la mitad.
    let ritmo = if e.fps > 60 { "fps=60," } else { "" };
    let mut f = format!("[0:v]{ritmo}{corte}scale={ancho}:{alto}:flags=bicubic,setsar=1");
    // Se parte igual aunque el video se achique para pesar menos.
    let entero = tamano(p.formato, e, None);
    let (lineas, letra) = renglones(&p.texto, entero);
    let letra = letra * alto as f32 / entero.1 as f32;
    // En vertical, TikTok y Reels escriben abajo: el texto va más arriba, sobre la marca de agua.
    let base = if alto > ancho { 0.7 } else { 0.92 };
    for i in 0..lineas.len() {
        let sube = (lineas.len() - i) as f32 * 1.34 * letra;
        f += &format!(
            ",drawtext=fontfile='{}':textfile=texto{i}.txt:expansion=none:fontcolor=white:fontsize={letra:.1}:\
             box=1:boxcolor=black@0.75:boxborderw={:.0}:x=(w-text_w)/2:y=h*{base}-{sube:.1}+({letra:.1}-ascent)/2",
            fuente.replace('\\', "/").replace(':', "\\:"),
            0.17 * letra,
        );
    }
    f += ",format=yuv420p[v];";
    if e.pistas >= 3 {
        f += &format!("[0:a:1]volume={:.2}[e];[0:a:2]volume={:.2}[m];", p.equipo, p.microfono);
        f += "[e][m]amix=inputs=2:normalize=0,alimiter=limit=0.95[a]";
    } else {
        f += &format!("[0:a:0]volume={:.2}[a]", p.equipo);
    }

    let mut a: Vec<String> = ["-hide_banner", "-loglevel", "error", "-y", "-ss"].map(String::from).to_vec();
    a.extend([format!("{:.3}", p.ini), "-t".into(), format!("{:.3}", p.fin - p.ini), "-i".into(), e.archivo.into()]);
    a.extend(["-filter_complex".into(), f]);
    a.extend(["-map", "[v]", "-map", "[a]"].map(String::from));
    a.extend(codificador.iter().map(|s| s.to_string()));
    if let Some(k) = kbps {
        a.extend(["-b:v".into(), format!("{k}k"), "-maxrate".into(), format!("{k}k"), "-bufsize".into(), format!("{k}k")]);
    }
    let sonido = if kbps.is_some() { "112k" } else { "192k" };
    a.extend(["-c:a", "aac", "-b:a", sonido, "-movflags", "+faststart", salida].map(String::from));
    a
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pedido() -> Pedido {
        Pedido { ini: 2.0, fin: 12.0, formato: Formato::Completo, texto: String::new(), equipo: 1.0, microfono: 1.0, max_mb: None, marca: false }
    }

    #[test]
    fn el_texto_cabe_a_lo_ancho() {
        let largo = "la remontada más loca que vas a ver en toda la temporada ya";
        for tam in [(1920, 1080), (1080, 1920), (1080, 1080)] {
            for t in [largo, "gg", "sinningunespacioparapoderpartirloenpedazos"] {
                let (l, letra) = renglones(t, tam);
                assert_eq!(l.join(" "), t);
                assert!(l.iter().all(|l| l.chars().count() as f32 * 0.6 * letra <= 0.881 * tam.0 as f32), "{tam:?} {l:?} {letra}");
            }
        }
        assert!(renglones("  ", (1920, 1080)).0.is_empty());
        assert_eq!(renglones("gg", (1080, 1920)), (vec!["gg".to_string()], 1920.0 / 18.0));
        assert_eq!(renglones(largo, (1080, 1920)).0.len(), 2);
    }

    #[test]
    fn solo_recodifica_si_hace_falta() {
        assert!(pedido().intacto());
        assert!(!Pedido { texto: "gg".into(), ..pedido() }.intacto());
        assert!(!Pedido { microfono: 0.0, ..pedido() }.intacto());
        assert!(!Pedido { marca: true, ..pedido() }.intacto());
    }

    #[test]
    fn reparte_el_peso_disponible() {
        let k = Pedido { max_mb: Some(10.0), ..pedido() }.kbps().unwrap();
        assert!((7000..7500).contains(&k), "{k}");
        assert_eq!(pedido().kbps(), None);
    }

    #[test]
    fn comparte_a_60_como_maximo() {
        let con = |fps| {
            let e = Entrada { archivo: "a.mp4", ancho: 1920, alto: 1080, fps, pistas: 3, leer: &[] };
            argumentos(&pedido(), &e, "", "b.mp4", &[], Some(4800)).join(" ")
        };
        assert!(con(120).contains("fps=60,scale=1280:720"));
        assert!(!con(60).contains("fps="));
    }

    #[test]
    fn rechaza_recortes_imposibles() {
        assert!(Pedido { ini: 5.0, fin: 5.1, ..pedido() }.revisar(30.0).is_err());
        assert!(Pedido { ini: f64::NAN, ..pedido() }.revisar(30.0).is_err());
        assert_eq!(pedido().revisar(8.0).unwrap().fin, 8.0);
    }
}
