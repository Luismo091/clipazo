//! Edición automática: a partir de las reacciones decide qué cortar,
//! dónde va la cámara lenta y dónde acercar la imagen.
//!
//! El plan se calcula aquí; ffmpeg solo lo ejecuta, y nunca mientras se juega.

use crate::biblioteca::Marca;
use crate::detector::Tipo;
use crate::emocion::Emocion;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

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
    /// Carpeta con un dibujo por emoción (`Risa.bgra`…), si se ponen sobre el video.
    pub emojis: Option<String>,
    pub intensidad: f32,
}

/// Un pedazo del clip original que se conserva. Si `lenta` dice un segundo del clip, ahí el tiempo
/// se va frenando hasta casi un tercio y vuelve a correr, sin saltos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tramo {
    pub ini: f64,
    pub fin: f64,
    pub lenta: Option<f64>,
}

/// Un movimiento de la imagen, en segundos del video ya editado: un golpe seco o, con la risa,
/// unos rebotes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Golpe {
    pub t: f64,
    pub fuerza: f64,
    pub rebota: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub tramos: Vec<Tramo>,
    pub golpes: Vec<Golpe>,
    /// Qué emoji aparece y en qué segundo del video ya editado.
    pub emojis: Vec<(f64, Emocion)>,
}

/// La jugada pasa un poco antes del grito.
const REFLEJO: f64 = 0.35;
/// Segundos del clip que toma la cámara lenta y cuánto se alargan.
const LENTA: f64 = 1.2;
const FRENO: f64 = 0.8;
const GOLPE: f64 = 0.5;
/// Puntos por lado de cada dibujo y segundos que dura en pantalla.
pub const LADO_EMOJI: u32 = 320;
const EMOJI: f64 = 1.4;

impl Tramo {
    fn dura(&self) -> f64 {
        self.fin - self.ini + self.lenta.map_or(0.0, |_| LENTA * FRENO)
    }
}

impl Plan {
    pub fn duracion(&self) -> f64 {
        self.tramos.iter().map(Tramo::dura).sum()
    }

    /// Pasa un segundo del clip original al video editado.
    pub fn salida(&self, t: f64) -> Option<f64> {
        let mut antes = 0.0;
        for x in &self.tramos {
            if t >= x.ini && t < x.fin {
                let demora = x.lenta.map_or(0.0, |c| {
                    let p = (t - c + LENTA / 2.0).clamp(0.0, LENTA);
                    FRENO * (p - LENTA / TAU * (TAU * p / LENTA).sin())
                });
                return Some(antes + t - x.ini + demora);
            }
            antes += x.dura();
        }
        None
    }
}

/// Cuándo pasó lo que se marcó.
fn jugada(m: &Marca) -> f64 {
    if m.tipo == Tipo::Juego { m.t } else { (m.t - REFLEJO).max(0.0) }
}

/// Cuánto merece la cámara lenta. A una risa le quita la gracia.
fn merece(m: &Marca) -> f64 {
    match (m.tipo, m.emocion) {
        (_, Some(Emocion::Risa)) => 0.0,
        (Tipo::Voz, _) => m.fuerza,
        // La marca del jugador llega tarde y un ruido del juego dice poco.
        _ => 0.3 * m.fuerza,
    }
}

pub fn planear(duracion: f64, momentos: &[Marca], o: &Opciones) -> Plan {
    let mut m: Vec<&Marca> = momentos.iter().filter(|x| (0.0..=duracion).contains(&x.t)).collect();
    m.sort_by(|a, b| a.t.total_cmp(&b.t));
    let mut tramos: Vec<Tramo> = Vec::new();
    for x in &m {
        // Se conserva esto alrededor de cada reacción; lo demás es tiempo muerto.
        let (antes, despues) = if x.tipo == Tipo::Juego { (2.0, 1.5) } else { (4.5, 2.5) };
        let (ini, fin) = ((x.t - antes).max(0.0), (x.t + despues).min(duracion));
        match tramos.last_mut() {
            // Un corte que ahorra menos de un segundo solo distrae.
            Some(z) if ini <= z.fin + 1.0 => (z.ini, z.fin) = (z.ini.min(ini), z.fin.max(fin)),
            _ => tramos.push(Tramo { ini, fin, lenta: None }),
        }
    }
    if tramos.is_empty() {
        tramos.push(Tramo { ini: 0.0, fin: duracion, lenta: None });
    }

    let mejor = m.iter().filter(|x| o.camara_lenta && merece(x) > 0.0).max_by(|a, b| merece(a).total_cmp(&merece(b)));
    if let Some(c) = mejor.map(|x| jugada(x)) {
        let cabe = |t: &&mut Tramo| c - LENTA / 2.0 > t.ini + 0.2 && c + LENTA / 2.0 < t.fin - 0.2;
        if let Some(t) = tramos.iter_mut().find(cabe) {
            t.lenta = Some(c);
        }
    }

    let mut plan = Plan { tramos, golpes: vec![], emojis: vec![] };
    let mueven = m.iter().filter(|x| o.acercar && x.tipo != Tipo::Juego);
    plan.golpes = mueven
        .filter_map(|x| {
            let rebota = x.emocion == Some(Emocion::Risa);
            // La risa rebota mientras se oye; el golpe cae sobre la jugada.
            let t = plan.salida(if rebota { x.t } else { jugada(x) })?;
            Some(Golpe { t, fuerza: x.fuerza * o.intensidad as f64, rebota })
        })
        .collect();
    for x in m.iter().filter(|_| o.emojis.is_some()) {
        let (Some(e), Some(t)) = (x.emocion.filter(|e| *e != Emocion::Otra), plan.salida(x.t)) else { continue };
        // De a uno: dos juntos se taparían.
        if plan.emojis.last().is_none_or(|a| t > a.0 + EMOJI) && t + EMOJI < plan.duracion() {
            plan.emojis.push((t, e));
        }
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
    /// Lo que ffmpeg necesita para leer el video con la tarjeta gráfica. Vacío: lo lee el procesador.
    pub leer: &'a [&'a str],
}

/// Argumentos completos para ffmpeg.
pub fn argumentos(plan: &Plan, e: &Entrada, o: &Opciones, salida: &str, codificador: &[&str]) -> Vec<String> {
    let mut f = String::new();
    let separadas = e.pistas >= 3;
    let fuentes: &[u32] = if separadas { &[1, 2] } else { &[0] };
    let mut args: Vec<String> = ["-hide_banner", "-loglevel", "error", "-y"].map(String::from).to_vec();

    for (i, t) in plan.tramos.iter().enumerate() {
        // Cada tramo se abre por separado: lo que se corta ni siquiera se descomprime.
        args.extend(e.leer.iter().map(|a| a.to_string()));
        args.extend(["-ss", &format!("{:.3}", t.ini), "-t", &format!("{:.3}", t.fin - t.ini), "-i", e.archivo].map(String::from));
        let Some(c) = t.lenta else {
            f += &format!("[{i}:v]null[v{i}];");
            for a in fuentes {
                f += &format!("[{i}:a:{a}]anull[a{a}_{i}];");
            }
            continue;
        };
        let (x, y) = (c - t.ini - LENTA / 2.0, c - t.ini + LENTA / 2.0);
        f += &format!("[{i}:v]setpts='PTS+{FRENO}*(st(0,clip(T-{x:.3},0,{LENTA}))-{LENTA}/(2*PI)*sin(2*PI*ld(0)/{LENTA}))/TB'[v{i}];");
        for a in fuentes {
            let n = format!("{a}_{i}");
            f += &format!("[{i}:a:{a}]asplit=3[p{n}][q{n}][r{n}];[p{n}]atrim=end={x:.3}[s{n}];");
            // `atempo` se come unos 30 ms de lo que recibe: se estira un poco más y se corta justo.
            let largo = LENTA * (1.0 + FRENO);
            let ritmo = format!("atempo={:.4},apad=whole_dur={largo:.3},atrim=end={largo:.3}", (LENTA - 0.03) / largo);
            f += &format!("[q{n}]atrim={x:.3}:{y:.3},asetpts=PTS-STARTPTS,{ritmo}[t{n}];");
            f += &format!("[r{n}]atrim=start={y:.3},asetpts=PTS-STARTPTS[u{n}];[s{n}][t{n}][u{n}]concat=n=3:v=0:a=1[a{n}];");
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
        Formato::Completo => ("", e.ancho, e.alto),
        Formato::Vertical => ("crop='min(iw,trunc(ih*9/32)*2)':'min(ih,trunc(iw*8/9)*2)',", 1080, 1920),
        Formato::Cuadrado => ("crop='min(iw,ih)':'min(iw,ih)',", 1080, 1080),
    };
    f += &format!(";[vc]{corte}fps={},", e.fps);
    if plan.golpes.is_empty() {
        f += &format!("scale={ancho}:{alto}:flags=bicubic,");
    } else {
        let mut z = "1".to_string();
        for g in &plan.golpes {
            let (t, fz) = (g.t, g.fuerza);
            z += &if g.rebota {
                format!("+{:.3}*between(it,{t:.3},{:.3})*abs(sin(PI*(it-{t:.3})/0.26))*(1-(it-{t:.3})/1.04)", 0.13 * fz, t + 1.04)
            } else {
                // Entra en cuatro cuadros y suelta despacio.
                format!("+{:.3}*between(it,{t:.3},{:.3})*min((it-{t:.3})/0.07,1)*pow(1-(it-{t:.3})/{GOLPE},2)", 0.3 * fz, t + GOLPE)
            };
        }
        f += &format!("zoompan=z='min({z},1.5)':x='iw/2-iw/zoom/2':y='ih/2-ih/zoom/2':d=1:s={ancho}x{alto}:fps={},", e.fps);
    }
    if !plan.emojis.is_empty() {
        f.pop();
        // A un lado y a media altura: arriba va el marcador del juego y abajo, la mira y la vida.
        let (x, y) = if o.formato == Formato::Completo { (0.8, 0.42) } else { (0.5, 0.24) };
        let (x, y, lado) = (x * ancho as f64, y * alto as f64, 0.27 * ancho.min(alto) as f64);
        for (k, (t, que)) in plan.emojis.iter().enumerate() {
            let n = plan.tramos.len() + k;
            let carpeta = o.emojis.as_deref().unwrap_or(".");
            args.extend(["-f", "rawvideo", "-pixel_format", "bgra", "-framerate", "60", "-video_size"].map(String::from));
            args.extend([format!("{LADO_EMOJI}x{LADO_EMOJI}"), "-i".into(), format!("{carpeta}/{que:?}.bgra")]);
            // Entra pasándose un poco, se queda y se encoge.
            let crece = format!("if(lt(t,0.35),1-exp(-14*t)*cos(20*t),max(0.02,min(1,({EMOJI}-t)/0.18)))");
            let lado = format!("max(2,2*trunc({lado:.1}*({crece})/2))");
            f += &format!("[f{k}];[{n}:v]loop={}:1:0,setpts=N,scale='{lado}':'{lado}':eval=frame,setpts=PTS+{t:.3}/TB[e{k}];", (EMOJI * 60.0) as u32 - 1);
            f += &format!("[f{k}][e{k}]overlay={x:.0}-overlay_w/2:{y:.0}-overlay_h/2:eof_action=pass");
        }
        f += ",";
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
        Opciones { formato: Formato::Completo, camara_lenta: true, acercar: true, bajar_juego: true, emojis: None, intensidad: 0.6 }
    }

    fn voz(t: f64, fuerza: f64) -> Marca {
        Marca { t, tipo: Tipo::Voz, fuerza, emocion: Some(Emocion::Grito) }
    }

    #[test]
    fn corta_el_tiempo_muerto() {
        let p = planear(60.0, &[voz(10.0, 0.5), voz(45.0, 1.0)], &Opciones { camara_lenta: false, ..opciones() });
        assert_eq!(p.tramos.len(), 2);
        assert_eq!((p.tramos[0].ini, p.tramos[0].fin), (5.5, 12.5));
        assert!((p.duracion() - 14.0).abs() < 1e-9);
        // Un ruido del juego conserva menos.
        let p = planear(60.0, &[Marca { tipo: Tipo::Juego, emocion: None, ..voz(30.0, 1.0) }], &opciones());
        assert_eq!((p.tramos[0].ini, p.tramos[0].fin, p.golpes.len()), (28.0, 31.5, 0));
    }

    #[test]
    fn la_camara_lenta_va_en_la_mejor_reaccion_y_no_salta() {
        let p = planear(60.0, &[voz(10.0, 0.5), voz(45.0, 1.0)], &opciones());
        assert_eq!(p.tramos.iter().map(|t| t.lenta).collect::<Vec<_>>(), [None, Some(44.65)]);
        assert!((p.duracion() - 14.96).abs() < 1e-9);
        let paso = |t: f64| (p.salida(t + 0.001).unwrap() - p.salida(t).unwrap()) / 0.001;
        // Corre normal, se frena a menos de la mitad y vuelve, siempre poco a poco.
        assert!((paso(43.0) - 1.0).abs() < 1e-6 && (paso(46.0) - 1.0).abs() < 1e-6);
        assert!((paso(44.65) - 2.6).abs() < 0.01);
        assert!((0..300).all(|i| (paso(43.5 + i as f64 * 0.01) - paso(43.51 + i as f64 * 0.01)).abs() < 0.06));
    }

    #[test]
    fn la_risa_rebota_y_no_lleva_camara_lenta() {
        let risa = |t, fuerza| Marca { emocion: Some(Emocion::Risa), ..voz(t, fuerza) };
        let p = planear(30.0, &[risa(12.0, 1.0)], &opciones());
        assert!(p.tramos[0].lenta.is_none() && p.golpes[0].rebota);
        // Aunque sea lo más fuerte, la cámara lenta se queda con el grito.
        let p = planear(30.0, &[voz(8.0, 0.4), risa(12.0, 1.0)], &opciones());
        assert_eq!(p.tramos[0].lenta, Some(7.65));
    }

    #[test]
    fn los_emojis_van_de_a_uno_y_solo_si_se_piden() {
        let que = |t, e| Marca { emocion: Some(e), ..voz(t, 0.8) };
        let m = [que(5.0, Emocion::Grito), que(5.8, Emocion::Risa), que(9.0, Emocion::Otra), que(12.0, Emocion::Risa), que(19.5, Emocion::Rabia)];
        assert!(planear(20.0, &m, &opciones()).emojis.is_empty());
        let p = planear(20.0, &m, &Opciones { camara_lenta: false, emojis: Some("x".into()), ..opciones() });
        // El último no alcanza a verse antes de que termine el video.
        assert_eq!(p.emojis, [(4.5, Emocion::Grito), (11.5, Emocion::Risa)]);
    }

    #[test]
    fn los_acercamientos_caen_dentro_del_video() {
        let p = planear(30.0, &[voz(0.1, 1.0), voz(12.0, 0.7), voz(29.9, 0.9)], &opciones());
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
