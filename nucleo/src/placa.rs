//! El aviso que aparece un instante sobre el juego: «Clip guardado».
//!
//! Se dibuja con el procesador y una sola vez. Mientras se mueve solo cambian el borde y el visto,
//! unos pocos miles de puntos; quieto no se dibuja nada.

/// Milisegundos en que termina cada parte.
pub const ENTRA: f32 = 260.0;
const BRILLA: f32 = 820.0;
const ESPERA: f32 = 2200.0;
pub const FIN: f32 = 2400.0;

const ALTO: f32 = 60.0;
/// Aire alrededor para el resplandor.
const MARGEN: f32 = 18.0;
const LOGO: f32 = 40.0;

/// Texto ya dibujado: cuánto cubre cada punto.
#[derive(Clone, Default)]
pub struct Mascara {
    pub ancho: usize,
    pub alto: usize,
    pub datos: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Signo {
    Visto,
    Problema,
}

pub struct Contenido<'a> {
    pub titulo: Mascara,
    pub detalle: Mascara,
    /// Puntos RGBA y lado.
    pub logo: Option<(&'a [u8], usize)>,
    pub acento: [u8; 3],
    pub juego: [u8; 3],
    pub signo: Signo,
}

pub struct Placa {
    pub ancho: usize,
    pub alto: usize,
    /// Dónde empieza la placa dentro de la imagen, sin el aire.
    pub margen: usize,
    base: Vec<u32>,
    /// Punto, cuánto cubre el borde ahí y a qué altura del recorrido está.
    borde: Vec<(u32, f32, f32)>,
    /// Punto y su lugar respecto al centro del signo.
    signo: Vec<(u32, f32, f32)>,
    trazo: Vec<[f32; 2]>,
    tinta: [f32; 3],
}

fn f(c: [u8; 3]) -> [f32; 3] {
    c.map(|x| x as f32 / 255.0)
}

fn mezcla(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t.clamp(0.0, 1.0))
}

/// Pone un color encima. Todo va multiplicado por su transparencia, como lo pide Windows.
fn encima(p: &mut [f32; 4], c: [f32; 3], a: f32) {
    let a = a.clamp(0.0, 1.0);
    (0..3).for_each(|i| p[i] = c[i] * a + p[i] * (1.0 - a));
    p[3] = a + p[3] * (1.0 - a);
}

fn cerrar(p: [f32; 4]) -> u32 {
    let [r, g, b, a] = p.map(|x| (x.clamp(0.0, 1.0) * 255.0 + 0.5) as u32);
    a << 24 | r.min(a) << 16 | g.min(a) << 8 | b.min(a)
}

fn abrir(c: u32) -> [f32; 4] {
    [16, 8, 0, 24].map(|n| (c >> n & 255) as f32 / 255.0)
}

/// Distancia a la placa: dos esquinas redondas y dos cortadas, igual que en la interfaz.
fn forma(x: f32, y: f32, w: f32, h: f32, s: f32) -> f32 {
    let (px, py) = (x - w / 2.0, y - h / 2.0);
    let r = if px * py > 0.0 { 12.0 * s } else { 0.0 };
    let (qx, qy) = (px.abs() - w / 2.0 + r, py.abs() - h / 2.0 + r);
    let caja = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
    let corte = 16.0 * s;
    let punta = ((px - py).abs() - (w + h) / 2.0 + corte) / std::f32::consts::SQRT_2;
    caja.max(punta)
}

pub(crate) fn redonda(x: f32, y: f32, lado: f32, r: f32) -> f32 {
    let (qx, qy) = ((x - lado / 2.0).abs() - lado / 2.0 + r, (y - lado / 2.0).abs() - lado / 2.0 + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Promedio de los puntos del logo que caen en este.
fn achicar(rgba: &[u8], lado: usize, x: f32, y: f32, paso: f32) -> [f32; 4] {
    let tramo = |v: f32| ((v.max(0.0) as usize).min(lado - 1), ((v + paso).ceil() as usize).clamp(1, lado));
    let ((x0, x1), (y0, y1)) = (tramo(x), tramo(y));
    let (mut s, mut n) = ([0.0; 4], 0.0);
    for j in y0..y1.max(y0 + 1) {
        for i in x0..x1.max(x0 + 1) {
            let p = &rgba[(j * lado + i) * 4..][..4];
            let a = p[3] as f32 / 255.0;
            (0..3).for_each(|k| s[k] += p[k] as f32 / 255.0 * a);
            s[3] += a;
            n += 1.0;
        }
    }
    s.map(|v| v / n)
}

impl Placa {
    /// `escala` 1 es para una pantalla de 1080 líneas.
    pub fn nueva(c: &Contenido, escala: f32) -> Self {
        let s = escala;
        let (acento, juego) = (f(c.acento), f(c.juego));
        let tinta = if c.signo == Signo::Problema { [1.0, 0.36, 0.36] } else { acento };
        let texto = c.titulo.ancho.max(c.detalle.ancho) as f32;
        let hueco = 10.0 * s;
        let x_texto = if c.logo.is_some() { hueco + LOGO * s + 13.0 * s } else { 20.0 * s };
        let (w, h) = ((x_texto + texto + 62.0 * s).ceil(), ALTO * s);
        let m = (MARGEN * s).ceil();
        let (ancho, alto) = ((w + 2.0 * m) as usize, (h + 2.0 * m) as usize);
        let (mut base, mut borde) = (Vec::with_capacity(ancho * alto), Vec::new());

        for i in 0..ancho * alto {
            let (x, y) = ((i % ancho) as f32 + 0.5 - m, (i / ancho) as f32 + 0.5 - m);
            let d = forma(x, y, w, h, s);
            let mut p = [0.0; 4];
            // Resplandor: sombra oscura y encima el color, que pasa del acento al del juego.
            let color = mezcla(juego, tinta, x / w);
            let fuera = d.max(0.0) / s;
            let borra = (1.0 - fuera / (MARGEN - 2.0)).clamp(0.0, 1.0);
            encima(&mut p, [0.0; 3], 0.42 * (-fuera * fuera / 60.0).exp() * borra);
            encima(&mut p, color, 0.34 * (-fuera / 4.5).exp() * borra);

            let dentro = (0.5 - d).clamp(0.0, 1.0);
            if dentro > 0.0 {
                let mut fondo = mezcla([0.055, 0.066, 0.092], [0.032, 0.040, 0.058], y / h);
                fondo = mezcla(fondo, juego, 0.36 * (-(x / (0.42 * w)).powi(2)).exp());
                fondo = mezcla(fondo, tinta, 0.13 * (-((w - x) / (0.3 * w)).powi(2)).exp());
                encima(&mut p, fondo, dentro * 0.97);

                let ancho_borde = 1.5 * s;
                let raya = (0.5 - ((d + ancho_borde / 2.0).abs() - ancho_borde / 2.0)).clamp(0.0, 1.0);
                if raya > 0.0 {
                    encima(&mut p, mezcla(color, [1.0; 3], 0.12 * (1.0 - y / h)), raya * 0.95);
                    borde.push((i as u32, raya, (x + y * 0.5) / (w + h * 0.5)));
                }
                if let Some((rgba, lado)) = c.logo {
                    let l = LOGO * s;
                    let (lx, ly) = (x - hueco, y - (h - l) / 2.0);
                    let cubre = (0.5 - redonda(lx, ly, l, 9.0 * s)).clamp(0.0, 1.0);
                    if cubre > 0.0 {
                        let k = lado as f32 / l;
                        let [r, g, b, a] = achicar(rgba, lado, (lx - 0.5) * k, (ly - 0.5) * k, k);
                        if a > 0.0 {
                            encima(&mut p, [r / a, g / a, b / a], a * cubre);
                        }
                    }
                }
                for (t, arriba, color) in [(&c.titulo, 0.38, [0.97, 0.96, 0.94]), (&c.detalle, 0.70, [0.70, 0.73, 0.79])] {
                    let (tx, ty) = (x - x_texto, y - (h * arriba - t.alto as f32 / 2.0));
                    if tx >= 0.0 && ty >= 0.0 && (tx as usize) < t.ancho && (ty as usize) < t.alto {
                        encima(&mut p, color, t.datos[ty as usize * t.ancho + tx as usize] as f32 / 255.0);
                    }
                }
            }
            base.push(cerrar(p));
        }

        // El signo vive en un círculo a la derecha y se dibuja aparte porque se mueve.
        let (cx, cy, r) = (w - 32.0 * s + m, h / 2.0 + m, 14.0 * s);
        let mut signo = Vec::new();
        for j in (cy - r - 1.0) as usize..=(cy + r + 1.0) as usize {
            for i in (cx - r - 1.0) as usize..=(cx + r + 1.0) as usize {
                let (x, y) = (i as f32 + 0.5 - cx, j as f32 + 0.5 - cy);
                let cubre = (r - x.hypot(y) + 0.5).clamp(0.0, 1.0);
                if cubre > 0.0 {
                    let k = j * ancho + i;
                    let mut p = abrir(base[k]);
                    encima(&mut p, tinta, cubre * 0.2);
                    base[k] = cerrar(p);
                    signo.push((k as u32, x / s, y / s));
                }
            }
        }
        let trazo = match c.signo {
            Signo::Visto => vec![[-5.6, 0.4], [-1.6, 4.4], [6.0, -4.2]],
            Signo::Problema => vec![[0.0, -6.0], [0.0, 1.4]],
        };
        Self { ancho, alto, margen: m as usize, base, borde, signo, trazo, tinta }
    }

    /// La imagen en ese instante, con el mismo orden de colores que usa Windows.
    pub fn cuadro(&self, ms: f32, salida: &mut [u32]) {
        salida.copy_from_slice(&self.base);
        // Una luz recorre el borde de izquierda a derecha.
        let luz = -0.25 + 1.5 * ((ms - 60.0) / (BRILLA - 120.0)).clamp(0.0, 1.0);
        if luz < 1.25 {
            for &(i, cubre, u) in &self.borde {
                let fuerza = (-((u - luz) / 0.13).powi(2)).exp();
                if fuerza > 0.02 {
                    let mut p = abrir(salida[i as usize]);
                    encima(&mut p, [1.0, 0.98, 0.94], cubre * fuerza);
                    salida[i as usize] = cerrar(p);
                }
            }
        }
        let largo: f32 = self.trazo.windows(2).map(|t| (t[1][0] - t[0][0]).hypot(t[1][1] - t[0][1])).sum();
        let avance = suave((ms - 90.0) / 260.0) * largo;
        if avance <= 0.0 {
            return;
        }
        for &(i, x, y) in &self.signo {
            let mut d = f32::MAX;
            let mut queda = avance;
            for t in self.trazo.windows(2) {
                let (vx, vy) = (t[1][0] - t[0][0], t[1][1] - t[0][1]);
                let l = vx.hypot(vy);
                let hasta = (queda / l).clamp(0.0, 1.0);
                let k = (((x - t[0][0]) * vx + (y - t[0][1]) * vy) / (l * l)).clamp(0.0, hasta);
                d = d.min((x - t[0][0] - vx * k).hypot(y - t[0][1] - vy * k));
                queda -= l;
                if queda <= 0.0 {
                    break;
                }
            }
            if self.trazo.len() == 2 {
                // El punto del signo de admiración.
                d = d.min((x).hypot(y - 5.6) - 0.2);
            }
            let escala = self.margen as f32 / MARGEN;
            let cubre = ((1.35 - d) * escala + 0.5).clamp(0.0, 1.0);
            if cubre > 0.0 {
                let mut p = abrir(salida[i as usize]);
                encima(&mut p, mezcla(self.tinta, [1.0; 3], 0.35), cubre);
                salida[i as usize] = cerrar(p);
            }
        }
    }
}

fn suave(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Opacidad y cuánto falta para llegar a su sitio, de -1 (arriba) a 0. Nada cuando ya terminó.
pub fn pose(ms: f32) -> Option<(f32, f32)> {
    if ms >= FIN {
        return None;
    }
    if ms > ESPERA {
        let t = (ms - ESPERA) / (FIN - ESPERA);
        return Some((1.0 - t, -0.6 * t * t));
    }
    let t = (ms / ENTRA).clamp(0.0, 1.0);
    // Se pasa un poco y vuelve.
    let k = t - 1.0;
    Some((suave(t * 1.6), 2.4 * k * k * k + 1.4 * k * k))
}

/// Milisegundos que puede dormir sin que cambie nada.
pub fn descanso(ms: f32) -> f32 {
    if (BRILLA..ESPERA).contains(&ms) { ESPERA - ms } else { 0.0 }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn placa(signo: Signo, escala: f32) -> Placa {
        let texto = Mascara { ancho: 90, alto: 18, datos: vec![128; 90 * 18] };
        let logo = [255u8, 70, 85, 255].repeat(64);
        let c = Contenido { titulo: texto.clone(), detalle: texto, logo: Some((&logo, 8)), acento: [255, 122, 69], juego: [255, 70, 85], signo };
        Placa::nueva(&c, escala)
    }

    #[test]
    fn las_esquinas_son_transparentes_y_el_centro_no() {
        for escala in [1.0, 1.5, 2.0] {
            let p = placa(Signo::Visto, escala);
            let mut i = vec![0; p.ancho * p.alto];
            p.cuadro(1000.0, &mut i);
            assert_eq!(i[0], 0);
            assert_eq!(i[p.ancho * p.alto - 1], 0);
            assert!(i[p.alto / 2 * p.ancho + p.ancho / 2] >> 24 > 240);
            // Windows exige que ningún color supere a la transparencia.
            assert!(i.iter().all(|c| [16, 8, 0].iter().all(|n| (c >> n & 255) <= c >> 24)));
        }
    }

    #[test]
    fn se_anima_y_luego_descansa() {
        let p = placa(Signo::Problema, 1.0);
        let ver = |ms| {
            let mut i = vec![0; p.ancho * p.alto];
            p.cuadro(ms, &mut i);
            i
        };
        assert_ne!(ver(100.0), ver(300.0));
        assert_eq!(ver(BRILLA), ver(ESPERA));
        assert!(descanso(BRILLA + 1.0) > 1000.0);
        assert_eq!((descanso(100.0), descanso(ESPERA + 10.0)), (0.0, 0.0));
        let (opaca, sube) = pose(0.0).unwrap();
        assert!(opaca == 0.0 && (sube + 1.0).abs() < 1e-4);
        assert_eq!(pose(1000.0).unwrap(), (1.0, 0.0));
        assert!(pose(FIN).is_none());
    }
}
