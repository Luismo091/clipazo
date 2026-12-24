//! La marca de agua: el logo y el nombre de quien juega, en una esquina del video.
//!
//! Se dibuja una sola vez, al tamaño exacto en que se va a ver, y ffmpeg solo la pone encima.
//! `Marcagua.tsx` la imita en la ventana: las medidas deben ser las mismas.

use crate::ajustes::Esquina;
use crate::placa::{redonda, Mascara};

/// Puntos RGBA. El color va sin multiplicar por su transparencia, como lo pide PNG.
pub struct Imagen {
    pub ancho: usize,
    pub alto: usize,
    pub rgba: Vec<u8>,
    /// Lo que ocupa la sombra alrededor del dibujo.
    aire: usize,
}

/// Lado del logo en un video de ese tamaño. En vertical un nombre largo se achica para no
/// llegar a los botones.
pub fn lado(ancho: u32, alto: u32, letras: usize) -> f32 {
    if alto > ancho {
        0.036 * alto as f32 * (12.0 / letras.max(12) as f32).sqrt()
    } else {
        0.045 * alto as f32
    }
}

/// Tamaño de la letra que acompaña a un logo de ese lado.
pub fn letra(lado: f32) -> f32 {
    0.74 * lado
}

/// Distancia a las dos flechas de rebobinar, en el cuadro de 30 del logo.
fn flechas(x: f32, y: f32) -> f32 {
    let una = |x: f32| (x - 14.0).max((7.5 * (y - 15.0).abs() - 6.0 * (x - 6.5)) / 9.605);
    una(x).min(una(x - 9.0))
}

/// Promedio con los vecinos, primero a lo ancho y después a lo alto.
fn difuminar(p: &[f32], ancho: usize, radio: f32) -> Vec<f32> {
    let (n, w, h) = ((radio * 2.5).ceil() as isize, ancho as isize, (p.len() / ancho) as isize);
    let pesos: Vec<f32> = (-n..=n).map(|k| (-(k * k) as f32 / (2.0 * radio * radio)).exp()).collect();
    let total: f32 = pesos.iter().sum();
    let pasar = |p: &[f32], (dx, dy): (isize, isize)| -> Vec<f32> {
        let vecino = |x: isize, y: isize| if (0..w).contains(&x) && (0..h).contains(&y) { p[(y * w + x) as usize] } else { 0.0 };
        (0..w * h).map(|i| pesos.iter().zip(-n..).map(|(v, k)| v * vecino(i % w + k * dx, i / w + k * dy)).sum::<f32>() / total).collect()
    };
    pasar(&pasar(p, (1, 0)), (0, 1))
}

/// El logo, calado, y a su derecha el nombre ya dibujado con el tamaño de [`letra`].
pub fn dibujar(nombre: &Mascara, lado: f32, fuerza: f32) -> Imagen {
    let aire = (0.3 * lado).ceil();
    let (ancho, alto) = ((lado * 1.28 + nombre.ancho as f32 + 2.0 * aire).ceil() as usize, (lado + 2.0 * aire).ceil() as usize);
    let punto = |i: usize| ((i % ancho) as f32 + 0.5 - aire, (i / ancho) as f32 + 0.5 - aire);
    let cubre: Vec<f32> = (0..ancho * alto)
        .map(|i| {
            let (x, y) = punto(i);
            let k = lado / 30.0;
            let logo = (0.5 - redonda(x, y, lado, 0.25 * lado)).min(0.5 + flechas(x / k, y / k) * k).clamp(0.0, 1.0);
            let (tx, ty) = (x - 1.28 * lado, y - (lado - nombre.alto as f32) / 2.0);
            let dentro = tx >= 0.0 && ty >= 0.0 && (tx as usize) < nombre.ancho && (ty as usize) < nombre.alto;
            if dentro { nombre.datos[ty as usize * nombre.ancho + tx as usize] as f32 / 255.0 } else { logo }
        })
        .collect();
    // Una sombra pegada dibuja el contorno sobre fondos claros; la otra lo separa del juego.
    let (cerca, lejos) = (difuminar(&cubre, ancho, 0.03 * lado), difuminar(&cubre, ancho, 0.1 * lado));
    let baja = (0.035 * lado).round() as usize * ancho;
    let rgba = (0..ancho * alto)
        .flat_map(|i| {
            let blanco = cubre[i] * fuerza;
            let sombra = i.checked_sub(baja).map_or(0.0, |j| 0.4 * cerca[j] + 0.5 * lejos[j]);
            // Debajo del blanco no hay sombra: se vería sucio. Con poca fuerza ella baja menos, para que se siga leyendo.
            let a = blanco + (1.0 - cubre[i]) * sombra * fuerza.sqrt();
            let gris = if a > 0.0 { blanco / a } else { 0.0 };
            [gris, gris, gris, a].map(|v| (v * 255.0).round() as u8)
        })
        .collect();
    Imagen { ancho, alto, rgba, aire: aire as usize }
}

/// Dónde va la imagen dentro del video. En vertical se aparta de lo que TikTok y Reels dibujan
/// encima: las pestañas arriba, el texto abajo y los botones a la derecha.
pub fn sitio(e: Esquina, (ancho, alto): (u32, u32), i: &Imagen) -> (i32, i32) {
    let (w, h) = (ancho as f32, alto as f32);
    // En horizontal cabe justo debajo del texto que se escribe sobre el video.
    let (arriba, abajo, lados, botones) = if alto > ancho { (0.13 * h, 0.25 * h, 0.055 * w, 0.14 * w) } else { (0.032 * h, 0.032 * h, 0.037 * h, 0.037 * h) };
    // La sombra no cuenta: lo que se alinea es el dibujo.
    let aire = i.aire as f32;
    let (derecha, bajo) = (w - i.ancho as f32 + aire, h - abajo - i.alto as f32 + aire);
    let (x, y) = match e {
        Esquina::ArribaIzquierda => (lados - aire, arriba - aire),
        Esquina::ArribaDerecha => (derecha - lados, arriba - aire),
        Esquina::AbajoIzquierda => (lados - aire, bajo),
        Esquina::AbajoDerecha => (derecha - botones, bajo),
    };
    // El color del video va de a dos puntos.
    (x as i32 & !1, y as i32 & !1)
}

/// Agrega la imagen a unos argumentos de ffmpeg que dejan el video final en `[v]`. Si el video
/// termina yéndose a negro, `cierre` es el segundo en que empieza y la marca se va con él.
pub fn superponer(mut args: Vec<String>, png: &str, (x, y): (i32, i32), cierre: Option<f64>) -> Vec<String> {
    let n = args.iter().filter(|a| *a == "-i").count();
    let Some(f) = args.iter().position(|a| a == "-filter_complex") else { return args };
    let fin = cierre.map_or(String::new(), |t| format!(",fade=t=out:st={t:.3}:d=0.35"));
    args[f + 1] += &format!(";[v][{n}:v]overlay={x}:{y}{fin}[marcado]");
    args.iter_mut().filter(|a| *a == "[v]").for_each(|a| *a = "[marcado]".into());
    args.splice(f..f, ["-i".into(), png.into()]);
    args
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn imagen(ancho: u32, alto: u32) -> Imagen {
        let l = lado(ancho, alto, 7);
        let (w, h) = ((3.0 * l) as usize, l as usize);
        dibujar(&Mascara { ancho: w, alto: h, datos: vec![255; w * h] }, l, 0.6)
    }

    #[test]
    fn queda_dentro_del_video_y_lejos_de_los_botones() {
        for (w, h) in [(1920, 1080), (3840, 2160), (1280, 720), (1080, 1920), (1080, 1080), (480, 480)] {
            let i = imagen(w, h);
            for e in [Esquina::ArribaIzquierda, Esquina::ArribaDerecha, Esquina::AbajoIzquierda, Esquina::AbajoDerecha] {
                let (x, y) = sitio(e, (w, h), &i);
                assert!(x >= 0 && y >= 0 && x as usize + i.ancho <= w as usize && y as usize + i.alto <= h as usize, "{w}x{h} {e:?}: {x} {y}");
                assert_eq!((x & 1, y & 1), (0, 0));
            }
        }
        let i = imagen(1080, 1920);
        let (x, y) = sitio(Esquina::AbajoDerecha, (1080, 1920), &i);
        assert!(x as usize + i.ancho < 960 && y as usize + i.alto < 1500);
        // Un nombre largo se achica solo donde el video es angosto.
        assert!(lado(1080, 1920, 24) < lado(1080, 1920, 7));
        assert_eq!(lado(1920, 1080, 24), lado(1920, 1080, 7));
    }

    #[test]
    fn es_blanca_con_sombra_y_transparente_alrededor() {
        let i = imagen(1920, 1080);
        let punto = |x: f32, y: f32| {
            let l = lado(1920, 1080, 7);
            let (x, y) = ((x / 30.0 * l) as usize + i.aire, (y / 30.0 * l) as usize + i.aire);
            i.rgba[(y * i.ancho + x) * 4..][..4].to_vec()
        };
        assert_eq!(i.rgba[3], 0);
        assert_eq!(punto(3.0, 15.0), [255, 255, 255, 153]);
        // Las flechas son huecos: ahí solo queda la sombra.
        assert!(punto(11.5, 15.0)[0] < 60 && punto(20.5, 15.0)[0] < 60);
        assert!(i.rgba.chunks_exact(4).all(|p| p[0] == p[1] && p[1] == p[2]));
    }

    #[test]
    fn se_suma_al_final_de_los_argumentos() {
        let args = |t: &str| t.split(' ').map(String::from).collect::<Vec<_>>();
        let a = superponer(args("-i a.mp4 -filter_complex [0:v]null[v] -map [v] -map [a] b.mp4"), "m.png", (10, 20), None);
        assert_eq!(a, args("-i a.mp4 -i m.png -filter_complex [0:v]null[v];[v][1:v]overlay=10:20[marcado] -map [marcado] -map [a] b.mp4"));
        let a = superponer(args("-i a.mp4 -filter_complex [0:v]null[v] -map [v] b.mp4"), "m.png", (0, 0), Some(9.65));
        assert!(a.iter().any(|x| x.ends_with("overlay=0:0,fade=t=out:st=9.650:d=0.35[marcado]")));
    }
}
