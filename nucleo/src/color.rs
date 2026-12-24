//! El color de un juego, sacado de su propio icono.

/// Recorta los bordes transparentes. Devuelve los puntos RGBA y el lado del cuadrado que queda.
pub fn recortar(rgba: &[u8], lado: usize) -> Option<(Vec<u8>, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (lado, lado, 0, 0);
    for (i, p) in rgba.chunks_exact(4).enumerate().filter(|(_, p)| p[3] > 12) {
        let _ = p;
        let (x, y) = (i % lado, i / lado);
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    // Cuadrado y centrado, para que el dibujo no se deforme.
    let nuevo = (x1 - x0).max(y1 - y0);
    let (dx, dy) = ((nuevo - (x1 - x0)) / 2, (nuevo - (y1 - y0)) / 2);
    let mut salida = vec![0; nuevo * nuevo * 4];
    for y in y0..y1 {
        let de = (y * lado + x0) * 4;
        let a = ((y - y0 + dy) * nuevo + dx) * 4;
        salida[a..a + (x1 - x0) * 4].copy_from_slice(&rgba[de..de + (x1 - x0) * 4]);
    }
    Some((salida, nuevo))
}

fn matiz([r, g, b]: [f32; 3]) -> (f32, f32, f32) {
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, if max == 0.0 { 0.0 } else { d / max }, max)
}

fn luz(c: [f32; 3]) -> f32 {
    let l = c.map(|x| if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) });
    0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
}

/// El color vivo que más pesa en la imagen. Nada si es blanca, negra o gris.
pub fn acento(rgba: &[u8]) -> Option<[u8; 3]> {
    const N: usize = 24;
    let mut casillas = [[0.0f32; 4]; N];
    let mut visibles = 0.0;
    for p in rgba.chunks_exact(4).filter(|p| p[3] > 128) {
        visibles += 1.0;
        let c = [p[0], p[1], p[2]].map(|x| x as f32 / 255.0);
        let (h, s, v) = matiz(c);
        if s < 0.25 || v < 0.2 {
            continue;
        }
        let peso = s * s * v;
        let k = &mut casillas[((h * N as f32) as usize).min(N - 1)];
        (0..3).for_each(|i| k[i] += c[i] * peso);
        k[3] += peso;
    }
    // Un mismo color suele repartirse entre casillas vecinas.
    let vecinas = |i: usize| [(i + N - 1) % N, i, (i + 1) % N];
    let peso = |i: usize| vecinas(i).iter().map(|&j| casillas[j][3]).sum::<f32>();
    let mejor = (0..N).max_by(|&a, &b| peso(a).total_cmp(&peso(b)))?;
    let total = peso(mejor);
    if total < visibles * 0.02 || total <= 0.0 {
        return None;
    }
    let mut c = std::array::from_fn(|i| vecinas(mejor).iter().map(|&j| casillas[j][i]).sum::<f32>() / total);
    // Sobre un fondo oscuro, un color muy apagado no se vería.
    while luz(c) < 0.16 {
        c = c.map(|x| x + (1.0 - x) * 0.08);
    }
    Some(c.map(|x| (x * 255.0).round() as u8))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cuadro(lado: usize, color: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..lado * lado).flat_map(|i| color(i % lado, i / lado)).collect()
    }

    #[test]
    fn encuentra_el_color_vivo_y_no_el_fondo() {
        // Un logo rojo pequeño sobre un fondo casi negro.
        let i = cuadro(32, |x, y| if (10..20).contains(&x) && (10..20).contains(&y) { [255, 70, 85, 255] } else { [15, 25, 35, 255] });
        assert_eq!(acento(&i), Some([255, 70, 85]));
    }

    #[test]
    fn un_logo_gris_no_tiene_color_y_uno_oscuro_se_aclara() {
        assert_eq!(acento(&cuadro(16, |_, _| [200, 200, 200, 255])), None);
        assert_eq!(acento(&[]), None);
        let c = acento(&cuadro(16, |_, _| [10, 10, 90, 255])).unwrap();
        assert!(c[2] > 150 && c[0] < c[2], "{c:?}");
    }

    #[test]
    fn recorta_el_aire_y_deja_un_cuadrado() {
        let i = cuadro(16, |x, y| if (4..12).contains(&x) && (6..10).contains(&y) { [255, 0, 0, 255] } else { [0; 4] });
        let (r, lado) = recortar(&i, 16).unwrap();
        assert_eq!((lado, r.len()), (8, 8 * 8 * 4));
        assert_eq!((r[3], r[(2 * 8) * 4 + 3], r[(7 * 8) * 4 + 3]), (0, 255, 0));
        assert_eq!(recortar(&cuadro(16, |_, _| [0; 4]), 16), None);
    }
}
