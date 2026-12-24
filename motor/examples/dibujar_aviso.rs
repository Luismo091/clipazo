//! Guarda en PNG cinco momentos del aviso, sin mostrarlo: `cargo run -p clipazo-motor --example dibujar_aviso -- VALORANT 1 aviso.png`

use clipazo_motor::placa::{componer, Noticia};
use clipazo_nucleo::placa::Signo;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [juego, escala, salida] = args.as_slice() else { anyhow::bail!("uso: dibujar_aviso <juego> <escala> <archivo.png>") };
    let mal = juego == "error";
    let n = Noticia {
        titulo: if mal { "No se guardó el clip" } else { "Clip guardado" }.into(),
        detalle: if mal { "El disco está lleno".into() } else { format!("30 s · {juego}") },
        juego: juego.clone(),
        acento: [255, 122, 69],
        signo: if mal { Signo::Problema } else { Signo::Visto },
    };
    let p = componer(&n, escala.parse()?);
    let tiempos = [40.0, 170.0, 300.0, 520.0, 1000.0];
    let mut rgba = Vec::new();
    for ms in tiempos {
        let mut i = vec![0; p.ancho * p.alto];
        let reloj = std::time::Instant::now();
        p.cuadro(ms, &mut i);
        println!("{ms} ms: {:?}", reloj.elapsed());
        for c in i {
            let [b, g, r, a] = c.to_le_bytes();
            // Viene multiplicado por la opacidad; PNG lo quiere suelto.
            let suelto = |x: u8| (x as u32 * 255 / a.max(1) as u32).min(255) as u8;
            rgba.extend([suelto(r), suelto(g), suelto(b), a]);
        }
    }
    let mut c = png::Encoder::new(std::fs::File::create(salida)?, p.ancho as u32, (p.alto * tiempos.len()) as u32);
    c.set_color(png::ColorType::Rgba);
    c.set_depth(png::BitDepth::Eight);
    c.write_header()?.write_image_data(&rgba)?;
    Ok(())
}
