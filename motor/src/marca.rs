//! La marca de agua lista para ffmpeg: una imagen pequeña, dibujada una vez por video.

use crate::{logos, placa};
use anyhow::{Context, Result};
use clipazo_nucleo::ajustes::MarcaDeAgua;
use clipazo_nucleo::marca::{dibujar, lado, letra, sitio, superponer, Imagen};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// La imagen vive en un archivo temporal que se borra solo.
pub struct Sello {
    png: PathBuf,
    sitio: (i32, i32),
}

/// La imagen para un video de ese tamaño.
pub fn componer(m: &MarcaDeAgua, ancho: u32, alto: u32) -> Imagen {
    let nombre = if m.texto.is_empty() { "Clipazo" } else { &m.texto };
    let l = lado(ancho, alto, nombre.chars().count());
    dibujar(&placa::letrero(nombre, letra(l)), l, m.fuerza)
}

impl Sello {
    pub fn nuevo(m: &MarcaDeAgua, (ancho, alto): (u32, u32)) -> Result<Self> {
        static CUENTA: AtomicU32 = AtomicU32::new(0);
        let i = componer(m, ancho, alto);
        let png = std::env::temp_dir().join(format!("clipazo-marca-{}-{}.png", std::process::id(), CUENTA.fetch_add(1, Ordering::Relaxed)));
        std::fs::write(&png, logos::png(&i.rgba, i.ancho, i.alto)?).context("no pude preparar la marca de agua")?;
        Ok(Self { png, sitio: sitio(m.lugar, (ancho, alto), &i) })
    }

    pub fn poner(&self, args: Vec<String>, cierre: Option<f64>) -> Vec<String> {
        superponer(args, &self.png.to_string_lossy(), self.sitio, cierre)
    }
}

impl Drop for Sello {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.png);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::editor::{editar, exportar};
    use clipazo_nucleo::ajustes::Edicion;
    use clipazo_nucleo::biblioteca::{escribir_ficha, leer_ficha, Ficha};
    use clipazo_nucleo::edicion::Formato;
    use clipazo_nucleo::exportar::Pedido;
    use std::path::Path;
    use std::process::Command;

    fn ffmpeg(antes: &str, archivo: &Path, despues: &str) -> Vec<u8> {
        let r = Command::new("ffmpeg").args(["-loglevel", "error"]).args(antes.split(' ')).arg(archivo).args(despues.split_whitespace()).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        r.stdout
    }

    /// Cuánto cambió cada punto, en promedio, dentro de la marca y fuera de ella.
    fn cambio(sin: &[u8], con: &[u8], marca: &MarcaDeAgua, (ancho, alto): (u32, u32)) -> (f64, f64) {
        assert_eq!((sin.len(), con.len()), ((ancho * alto) as usize, (ancho * alto) as usize));
        let i = componer(marca, ancho, alto);
        let (x, y) = sitio(marca.lugar, (ancho, alto), &i);
        let (x, y, w) = (x as usize, y as usize, ancho as usize);
        let (mut dentro, mut fuera) = ((0.0, 0.0), (0.0, 0.0));
        for (k, (a, b)) in sin.iter().zip(con).enumerate() {
            let suya = (x..x + i.ancho).contains(&(k % w)) && (y..y + i.alto).contains(&(k / w));
            let s = if suya { &mut dentro } else { &mut fuera };
            *s = (s.0 + a.abs_diff(*b) as f64, s.1 + 1.0);
        }
        (dentro.0 / dentro.1, fuera.0 / fuera.1)
    }

    #[test]
    #[ignore = "necesita ffmpeg"]
    fn solo_cambia_su_esquina() {
        let d = std::env::temp_dir().join(format!("clipazo-prueba-marca-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let clip = d.join("Barras.mp4");
        ffmpeg("-y -f lavfi -i smptehdbars=s=1920x1080:r=60 -f lavfi -i sine=300 -t 4 -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac", &clip, "");
        escribir_ficha(&clip, &Ficha { titulo: "Barras".into(), segundos: 4.0, ancho: 1920, alto: 1080, fps: 60, pistas: 1, ..Default::default() }).unwrap();
        let ver = |a: &Path| ffmpeg("-ss 1 -i", a, "-frames:v 1 -f rawvideo -pix_fmt gray -");
        let mut marca = MarcaDeAgua { activa: true, texto: "ñandú_33".into(), ..Default::default() };
        let hacer = |clip: &Path, m: &MarcaDeAgua, formato, max_mb, marca| {
            let p = Pedido { ini: 0.0, fin: 4.0, formato, texto: String::new(), equipo: 1.0, microfono: 1.0, max_mb, marca };
            exportar(clip, p, &d, m).unwrap()
        };

        for (formato, max_mb, tamano) in [(Formato::Completo, None, (1920, 1080)), (Formato::Vertical, None, (1080, 1920)), (Formato::Completo, Some(1.0), (1280, 720))] {
            let [sin, con] = [false, true].map(|m| ver(&hacer(&clip, &marca, formato, max_mb, m)));
            let (dentro, fuera) = cambio(&sin, &con, &marca, tamano);
            assert!(dentro > 10.0 && fuera < 0.4, "{formato:?} {max_mb:?}: {dentro:.2} dentro y {fuera:.2} fuera");
        }

        // Un edit la trae puesta: volver a exportarlo entero no la repite, y recortado la lleva otra vez.
        let vertical = editar(&clip, &Edicion { formato: Formato::Vertical, ..Default::default() }, &marca).unwrap();
        let (dentro, _) = cambio(&ver(&vertical), &ver(&hacer(&vertical, &marca, Formato::Vertical, None, true)), &marca, (1080, 1920));
        assert!(dentro < 2.0, "la marca se repitió: {dentro:.2}");
        let edit = editar(&clip, &Edicion::default(), &marca).unwrap();
        assert!(leer_ficha(&edit).unwrap().marcado);
        let (dentro, fuera) = cambio(&ver(&clip), &ver(&edit), &marca, (1920, 1080));
        assert!(dentro > 10.0 && fuera < 1.0, "edit: {dentro:.2} dentro y {fuera:.2} fuera");
        assert_eq!(ver(&edit), ver(&hacer(&edit, &marca, Formato::Completo, None, true)));
        let [sin, con] = [false, true].map(|m| ver(&hacer(&edit, &marca, Formato::Vertical, None, m)));
        assert!(cambio(&sin, &con, &marca, (1080, 1920)).0 > 10.0);

        // Apagada en los ajustes no se pone aunque el pedido la traiga.
        marca.activa = false;
        assert_eq!(ver(&clip), ver(&hacer(&clip, &marca, Formato::Completo, None, true)));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
