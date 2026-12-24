//! Comprueba con ffmpeg que los archivos se pueden abrir y reproducir de verdad.
//! Se ejecuta con `cargo test -- --ignored` porque necesita ffmpeg instalado.

use clipazo_nucleo::audio::{de_muestras, BLOQUE};
use clipazo_nucleo::biblioteca::Marca;
use clipazo_nucleo::cinta::Paquete;
use clipazo_nucleo::edicion::{argumentos, planear, Entrada, Formato, Opciones};
use clipazo_nucleo::exportar::{argumentos as exportar, cortar, renglones, tamano, Pedido};
use clipazo_nucleo::mp4::{convertir, escribir, Audio, Video};
use clipazo_nucleo::SEGUNDO;
use std::path::{Path, PathBuf};
use std::process::Command;

fn correr(programa: &str, args: &[&str]) -> String {
    let s = Command::new(programa).args(args).output().unwrap_or_else(|e| panic!("{programa}: {e}"));
    let error = String::from_utf8_lossy(&s.stderr);
    assert!(s.status.success() && error.trim().is_empty(), "{programa} {args:?}\n{error}");
    String::from_utf8(s.stdout).unwrap()
}

/// 12 segundos de video y sonido sintéticos, comprimidos por ffmpeg y guardados por nuestro escritor.
fn clip(dir: &Path) -> PathBuf {
    let (h264, adts) = (dir.join("v.h264"), dir.join("a.aac"));
    let comun = ["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i"];
    let mut v = comun.to_vec();
    v.extend(["testsrc2=s=1280x720:r=60:d=12", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p"]);
    v.extend(["-bf", "0", "-g", "60", "-x264-params", "aud=1:repeat-headers=1", h264.to_str().unwrap()]);
    correr("ffmpeg", &v);
    let mut a = comun.to_vec();
    a.extend(["sine=f=440:r=48000:d=12", "-ac", "2", "-c:a", "aac", adts.to_str().unwrap()]);
    correr("ffmpeg", &a);

    // Con aud=1 cada cuadro empieza con el NAL 9.
    let flujo = std::fs::read(&h264).unwrap();
    let marca = [0, 0, 0, 1, 9];
    let mut cortes: Vec<usize> = flujo.windows(5).enumerate().filter(|(_, x)| **x == marca).map(|(i, _)| i).collect();
    cortes.push(flujo.len());
    let (mut sps, mut pps, mut video) = (vec![], vec![], vec![]);
    for (i, c) in cortes.windows(2).enumerate() {
        let q = convertir(&flujo[c[0]..c[1]]);
        sps = q.sps.unwrap_or(sps);
        pps = q.pps.unwrap_or(pps);
        video.push(Paquete { datos: q.datos.into(), pts: 5 * SEGUNDO + i as i64 * SEGUNDO / 60, clave: q.clave });
    }
    assert_eq!(video.len(), 720);

    let bytes = std::fs::read(&adts).unwrap();
    let (mut audio, mut p) = (vec![], 0);
    while p + 7 <= bytes.len() {
        let largo = (bytes[p + 3] as usize & 3) << 11 | (bytes[p + 4] as usize) << 3 | bytes[p + 5] as usize >> 5;
        let pts = 5 * SEGUNDO - SEGUNDO / 100 + de_muestras((audio.len() * BLOQUE) as i64);
        audio.push(Paquete { datos: bytes[p + 7..p + largo].to_vec().into(), pts, clave: true });
        p += largo;
    }

    let salida = dir.join("clip.mp4");
    let pista = |nombre| Audio { nombre, config: &[0x11, 0x90], bps: 128_000, paquetes: &audio };
    let v = Video { ancho: 1280, alto: 720, fps: 60, sps: &sps, pps: &pps, paquetes: &video };
    let mut w = std::fs::File::create(&salida).unwrap();
    escribir(&mut w, &v, &[pista("Mezcla"), pista("Juego"), pista("Micrófono")]).unwrap();
    salida
}

fn carpeta(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("clipazo-{nombre}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn dato(archivo: &Path, pista: &str, campo: &str) -> String {
    let entradas = format!("stream={campo}");
    let args = ["-v", "error", "-select_streams", pista, "-show_entries", &entradas, "-of", "csv=p=0", archivo.to_str().unwrap()];
    correr("ffprobe", &args).trim().to_string()
}

#[test]
#[ignore]
fn el_mp4_se_reproduce_sin_errores() {
    let d = carpeta("mp4");
    let c = clip(&d);
    correr("ffmpeg", &["-v", "error", "-xerror", "-i", c.to_str().unwrap(), "-map", "0", "-f", "null", "-"]);
    assert_eq!(dato(&c, "v:0", "nb_frames"), "720");
    assert_eq!(dato(&c, "a", "codec_name").lines().count(), 3);
    let dura: f64 = dato(&c, "v:0", "duration").parse().unwrap();
    assert!((dura - 12.0).abs() < 0.05, "dura {dura}");
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
#[ignore]
fn los_edits_salen_con_la_duracion_y_el_tamano_planeados() {
    use clipazo_nucleo::{detector::Tipo, edicion::LADO_EMOJI, emocion::Emocion};
    let d = carpeta("edit");
    let c = clip(&d);
    std::fs::write(d.join("Risa.bgra"), vec![255; (LADO_EMOJI * LADO_EMOJI * 4) as usize]).unwrap();
    for (formato, medidas) in [(Formato::Completo, "1280,720"), (Formato::Vertical, "1080,1920"), (Formato::Cuadrado, "1080,1080")] {
        let emojis = Some(d.to_str().unwrap().into());
        let o = Opciones { formato, camara_lenta: true, acercar: true, bajar_juego: true, emojis, intensidad: 0.6 };
        let voz = |t, fuerza| Marca { t, tipo: Tipo::Voz, fuerza, emocion: Some(Emocion::Risa) };
        let plan = planear(12.0, &[voz(3.0, 0.6), voz(8.0, 1.0)], &o);
        let salida = d.join("edit.mp4");
        let e = Entrada { archivo: c.to_str().unwrap(), ancho: 1280, alto: 720, fps: 60, pistas: 3, leer: &[] };
        let args = argumentos(&plan, &e, &o, salida.to_str().unwrap(), &["-c:v", "libx264", "-preset", "ultrafast"]);
        correr("ffmpeg", &args.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(dato(&salida, "v:0", "width,height"), medidas);
        for pista in ["v:0", "a:0"] {
            let dura: f64 = dato(&salida, pista, "duration").parse().unwrap();
            assert!((dura - plan.duracion()).abs() < 0.05, "{formato:?} {pista}: {dura} y no {}", plan.duracion());
        }
        // El dibujo de la prueba es blanco: se tiene que ver mientras dura, y no antes.
        let lugar = if formato == Formato::Completo { "20:20:iw*0.8-10:ih*0.42-10" } else { "20:20:iw/2-10:ih*0.24-10" };
        let brillo = |t: f64| {
            let (t, filtro) = (t.to_string(), format!("crop={lugar},scale=1:1"));
            let args = ["-v", "error", "-ss", &t, "-i", salida.to_str().unwrap(), "-vf", &filtro, "-frames:v", "1", "-pix_fmt", "gray", "-f", "rawvideo", "-"];
            Command::new("ffmpeg").args(args).output().unwrap().stdout[0]
        };
        let t = plan.emojis[0].0;
        assert!(brillo(t + 0.7) > 230 && brillo(t - 0.2) < 230, "{formato:?}: el emoji no se ve");
    }
    // Un clip más angosto que un celular también se puede recortar.
    let angosto = d.join("angosto.mp4");
    let filtro = ["-vf", "crop=320:720", "-map", "0", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "copy"];
    correr("ffmpeg", &[&["-v", "error", "-y", "-i", c.to_str().unwrap()], &filtro[..], &[angosto.to_str().unwrap()]].concat());
    for (formato, tamano) in [(Formato::Vertical, "1080,1920"), (Formato::Cuadrado, "1080,1080")] {
        let o = Opciones { formato, camara_lenta: false, acercar: false, bajar_juego: false, emojis: None, intensidad: 0.6 };
        let salida = d.join("angosto edit.mp4");
        let e = Entrada { archivo: angosto.to_str().unwrap(), ancho: 320, alto: 720, fps: 60, pistas: 3, leer: &[] };
        let args = argumentos(&planear(3.0, &[], &o), &e, &o, salida.to_str().unwrap(), &["-c:v", "libx264", "-preset", "ultrafast"]);
        correr("ffmpeg", &args.iter().map(String::as_str).collect::<Vec<_>>());
        assert_eq!(dato(&salida, "v:0", "width,height"), tamano);
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
#[ignore]
fn la_exportacion_respeta_forma_texto_y_peso() {
    let d = carpeta("exportar");
    let c = clip(&d);
    let e = Entrada { archivo: c.to_str().unwrap(), ancho: 1280, alto: 720, fps: 60, pistas: 3, leer: &[] };
    let salida = d.join("salida.mp4");
    let destino = salida.to_str().unwrap();
    let fuente =
        if cfg!(windows) { "C:\\Windows\\Fonts\\arialbd.ttf" } else { "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf" };
    // Caracteres que rompen un filtro si no se tratan bien.
    let texto = "¡100% real: 'gg', [ñ]; {x}\\n!";
    let base = Pedido { ini: 2.0, fin: 8.0, formato: Formato::Completo, texto: String::new(), equipo: 1.0, microfono: 1.0, max_mb: None, marca: false };

    correr("ffmpeg", &cortar(&base, e.archivo, destino).iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(dato(&salida, "a", "codec_name").lines().count(), 3);

    for (formato, max_mb, medidas) in [
        (Formato::Completo, None, "1280,720"),
        (Formato::Vertical, None, "1080,1920"),
        (Formato::Cuadrado, Some(1.0), "480,480"),
    ] {
        let p = Pedido { formato, texto: texto.into(), microfono: 0.5, max_mb, ..base.clone() };
        for (i, l) in renglones(texto, tamano(formato, &e, None)).0.iter().enumerate() {
            std::fs::write(d.join(format!("texto{i}.txt")), l).unwrap();
        }
        let args = exportar(&p, &e, fuente, destino, &["-c:v", "libx264", "-preset", "veryfast"], p.kbps());
        let r = Command::new("ffmpeg").args(&args).current_dir(&d).output().unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        assert_eq!(dato(&salida, "v:0", "width,height"), medidas);
        let dura: f64 = dato(&salida, "v:0", "duration").parse().unwrap();
        assert!((dura - 6.0).abs() < 0.1, "dura {dura}");
        if let Some(mb) = max_mb {
            let pesa = std::fs::metadata(&salida).unwrap().len() as f64 / 1e6;
            assert!(pesa <= mb * 1.05, "pesa {pesa} MB");
        }
    }
    std::fs::remove_dir_all(d).unwrap();
}
