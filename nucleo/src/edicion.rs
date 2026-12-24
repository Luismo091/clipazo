//! Edición automática: a partir de las reacciones decide qué cortar,
//! dónde va la cámara lenta y dónde acercar la imagen.
//!
//! El plan se calcula aquí; ffmpeg solo lo ejecuta, y nunca mientras se juega.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Formato {
    Completo,
    Vertical,
    Cuadrado,
}

#[derive(Clone, Debug)]
pub struct Opciones {
    pub formato: Formato,
    pub camara_lenta: bool,
    pub acercar: bool,
    pub bajar_juego: bool,
    pub intensidad: f32,
}

/// Un pedazo del clip original. `velocidad` 0.5 es cámara lenta.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tramo {
    pub ini: f64,
    pub fin: f64,
    pub velocidad: f64,
}

/// Un acercamiento rápido, en segundos del video ya editado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Golpe {
    pub t: f64,
    pub fuerza: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub tramos: Vec<Tramo>,
    pub golpes: Vec<Golpe>,
}

/// Se conserva esto alrededor de cada reacción; lo demás es tiempo muerto.
const ANTES: f64 = 4.5;
const DESPUES: f64 = 2.5;
/// La jugada pasa un poco antes del grito.
const REFLEJO: f64 = 0.35;
const LENTA: f64 = 0.8;
const GOLPE: f64 = 0.45;

impl Plan {
    pub fn duracion(&self) -> f64 {
        self.tramos.iter().map(|t| (t.fin - t.ini) / t.velocidad).sum()
    }

    /// Pasa un segundo del clip original al video editado.
    pub fn salida(&self, t: f64) -> Option<f64> {
        let mut antes = 0.0;
        for x in &self.tramos {
            if t >= x.ini && t < x.fin {
                return Some(antes + (t - x.ini) / x.velocidad);
            }
            antes += (x.fin - x.ini) / x.velocidad;
        }
        None
    }
}

/// `momentos` son pares (segundo, fuerza) dentro del clip.
pub fn planear(duracion: f64, momentos: &[(f64, f64)], o: &Opciones) -> Plan {
    let mut m: Vec<(f64, f64)> = momentos.iter().copied().filter(|x| x.0 >= 0.0 && x.0 <= duracion).collect();
    m.sort_by(|a, b| a.0.total_cmp(&b.0));
    if m.is_empty() {
        return Plan { tramos: vec![Tramo { ini: 0.0, fin: duracion, velocidad: 1.0 }], golpes: vec![] };
    }

    let mut zonas: Vec<(f64, f64)> = Vec::new();
    for (t, _) in &m {
        let (a, b) = ((t - ANTES).max(0.0), (t + DESPUES).min(duracion));
        match zonas.last_mut() {
            // Un corte que ahorra menos de un segundo solo distrae.
            Some(z) if a <= z.1 + 1.0 => z.1 = z.1.max(b),
            _ => zonas.push((a, b)),
        }
    }

    let mejor = m.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
    let fin_lenta = mejor - REFLEJO + LENTA / 2.0;
    let ini_lenta = fin_lenta - LENTA;
    let mut tramos = Vec::new();
    for (a, b) in zonas {
        if o.camara_lenta && ini_lenta > a + 0.2 && fin_lenta < b - 0.2 {
            tramos.push(Tramo { ini: a, fin: ini_lenta, velocidad: 1.0 });
            tramos.push(Tramo { ini: ini_lenta, fin: fin_lenta, velocidad: 0.5 });
            tramos.push(Tramo { ini: fin_lenta, fin: b, velocidad: 1.0 });
        } else {
            tramos.push(Tramo { ini: a, fin: b, velocidad: 1.0 });
        }
    }

    let mut plan = Plan { tramos, golpes: vec![] };
    if o.acercar {
        plan.golpes = m
            .iter()
            .filter_map(|(t, f)| Some(Golpe { t: plan.salida((t - REFLEJO).max(0.0))?, fuerza: f * o.intensidad as f64 }))
            .collect();
    }
    plan
}

/// Lo que hay que saber del clip para editarlo.
pub struct Entrada<'a> {
    pub archivo: &'a str,
    pub ancho: u32,
    pub alto: u32,
    pub fps: u32,
    /// 3 = mezcla, juego y micrófono; 1 = solo mezcla.
    pub pistas: u32,
}

/// Argumentos completos para ffmpeg.
pub fn argumentos(plan: &Plan, e: &Entrada, o: &Opciones, salida: &str, codificador: &[&str]) -> Vec<String> {
    let mut f = String::new();
    let separadas = e.pistas >= 3;
    let fuentes: &[u32] = if separadas { &[1, 2] } else { &[0] };

    for (i, t) in plan.tramos.iter().enumerate() {
        f += &format!("[0:v]trim={:.3}:{:.3},setpts=(PTS-STARTPTS)/{}[v{i}];", t.ini, t.fin, t.velocidad);
        for a in fuentes {
            let ritmo = if t.velocidad == 1.0 { String::new() } else { format!(",atempo={}", t.velocidad) };
            f += &format!("[0:a:{a}]atrim={:.3}:{:.3},asetpts=PTS-STARTPTS{ritmo}[a{a}_{i}];", t.ini, t.fin);
        }
    }
    for i in 0..plan.tramos.len() {
        f += &format!("[v{i}]");
        for a in fuentes {
            f += &format!("[a{a}_{i}]");
        }
    }
    f += &format!("concat=n={}:v=1:a={}[vc]", plan.tramos.len(), fuentes.len());
    for a in fuentes {
        f += &format!("[c{a}]");
    }

    let (corte, ancho, alto) = match o.formato {
        Formato::Completo => (String::new(), e.ancho, e.alto),
        Formato::Vertical => ("crop=trunc(ih*9/32)*2:ih,".into(), 1080, 1920),
        Formato::Cuadrado => ("crop=ih:ih,".into(), 1080, 1080),
    };
    f += &format!(";[vc]{corte}fps={},", e.fps);
    if plan.golpes.is_empty() {
        f += &format!("scale={ancho}:{alto}:flags=bicubic,");
    } else {
        let mut z = "1".to_string();
        for g in &plan.golpes {
            z += &format!("+{:.3}*between(it,{t:.3},{:.3})*(1-(it-{t:.3})/{GOLPE})", 0.22 * g.fuerza, g.t + GOLPE, t = g.t);
        }
        f += &format!("zoompan=z='min({z},1.5)':x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2':d=1:s={ancho}x{alto}:fps={},", e.fps);
    }
    let fin = (plan.duracion() - 0.35).max(0.0);
    f += &format!("setsar=1,fade=t=out:st={fin:.3}:d=0.35,format=yuv420p[v];");

    if separadas && o.bajar_juego {
        // El juego baja cuando hablas y vuelve cuando callas.
        f += "[c2]asplit[voz][guia];[c1][guia]sidechaincompress=threshold=0.04:ratio=5:attack=15:release=350[juego];";
        f += "[juego][voz]amix=inputs=2:normalize=0,";
    } else if separadas {
        f += "[c1][c2]amix=inputs=2:normalize=0,";
    } else {
        f += "[c0]";
    }
    f += &format!("alimiter=limit=0.95,afade=t=out:st={fin:.3}:d=0.35[a]");

    let mut args: Vec<String> = ["-hide_banner", "-loglevel", "error", "-y", "-i", e.archivo].map(String::from).to_vec();
    args.extend(["-filter_complex".into(), f]);
    args.extend(["-map", "[v]", "-map", "[a]"].map(String::from));
    args.extend(codificador.iter().map(|s| s.to_string()));
    args.extend(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", salida].map(String::from));
    args
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn opciones() -> Opciones {
        Opciones { formato: Formato::Completo, camara_lenta: true, acercar: true, bajar_juego: true, intensidad: 0.6 }
    }

    #[test]
    fn corta_el_tiempo_muerto() {
        let p = planear(60.0, &[(10.0, 0.5), (45.0, 1.0)], &Opciones { camara_lenta: false, ..opciones() });
        assert_eq!(p.tramos.len(), 2);
        assert_eq!((p.tramos[0].ini, p.tramos[0].fin), (5.5, 12.5));
        assert!((p.duracion() - 14.0).abs() < 1e-9);
    }

    #[test]
    fn la_camara_lenta_va_en_la_mejor_reaccion() {
        let p = planear(60.0, &[(10.0, 0.5), (45.0, 1.0)], &opciones());
        let lentas: Vec<_> = p.tramos.iter().filter(|t| t.velocidad < 1.0).collect();
        assert_eq!(lentas.len(), 1);
        assert!(lentas[0].ini < 44.65 && lentas[0].fin > 44.65);
        assert!((p.duracion() - 14.8).abs() < 1e-9);
    }

    #[test]
    fn los_acercamientos_caen_dentro_del_video() {
        let p = planear(30.0, &[(0.1, 1.0), (12.0, 0.7), (29.9, 0.9)], &opciones());
        assert_eq!(p.golpes.len(), 3);
        assert!(p.golpes.iter().all(|g| g.t >= 0.0 && g.t < p.duracion()));
        assert!(p.golpes.windows(2).all(|g| g[0].t < g[1].t));
    }

    #[test]
    fn sin_reacciones_el_clip_queda_entero() {
        let p = planear(30.0, &[], &opciones());
        assert_eq!(p.duracion(), 30.0);
        assert!(p.golpes.is_empty());
    }
}
