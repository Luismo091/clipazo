//! Escribe el MP4 directo desde la RAM, sin recodificar.
//!
//! El índice va al comienzo, para que el clip se pueda ver mientras se sube,
//! y cada fuente de sonido queda en su propia pista.

use crate::audio::{BLOQUE, HZ};
use crate::cinta::Paquete;
use crate::SEGUNDO;
use std::io::{self, Write};

const ESCALA_VIDEO: i64 = 90_000;

pub struct Video<'a> {
    pub ancho: u16,
    pub alto: u16,
    pub fps: u32,
    pub sps: &'a [u8],
    pub pps: &'a [u8],
    pub paquetes: &'a [Paquete],
}

pub struct Audio<'a> {
    pub nombre: &'a str,
    /// AudioSpecificConfig que entrega el codificador AAC.
    pub config: &'a [u8],
    pub bps: u32,
    pub paquetes: &'a [Paquete],
}

/// Un cuadro H.264 listo para guardar, con los parámetros que venían adentro.
#[derive(Debug, Default, PartialEq)]
pub struct Cuadro {
    pub datos: Vec<u8>,
    pub sps: Option<Vec<u8>>,
    pub pps: Option<Vec<u8>>,
    pub clave: bool,
}

/// Convierte la salida del codificador (Annex B) al formato del MP4.
/// Se hace cuadro por cuadro mientras se graba: así guardar es solo copiar memoria.
pub fn convertir(annex_b: &[u8]) -> Cuadro {
    let mut c = Cuadro { datos: Vec::with_capacity(annex_b.len() + 16), ..Default::default() };
    for nal in nales(annex_b) {
        match nal[0] & 0x1F {
            7 => c.sps = Some(nal.to_vec()),
            8 => c.pps = Some(nal.to_vec()),
            9 => {}
            tipo => {
                c.clave |= tipo == 5;
                c.datos.extend_from_slice(&(nal.len() as u32).to_be_bytes());
                c.datos.extend_from_slice(nal);
            }
        }
    }
    c
}

fn nales(b: &[u8]) -> Vec<&[u8]> {
    let mut inicios = Vec::new();
    let mut i = 0;
    while i + 3 <= b.len() {
        if b[i + 2] > 1 {
            i += 3;
        } else if b[i] == 0 && b[i + 1] == 0 && b[i + 2] == 1 {
            inicios.push(i + 3);
            i += 3;
        } else {
            i += 1;
        }
    }
    let mut salida = Vec::with_capacity(inicios.len());
    for (n, &a) in inicios.iter().enumerate() {
        let mut z = inicios.get(n + 1).map_or(b.len(), |s| s - 3);
        while z > a && b[z - 1] == 0 {
            z -= 1;
        }
        if z > a {
            salida.push(&b[a..z]);
        }
    }
    salida
}

/// Devuelve los bytes escritos.
pub fn escribir<W: Write>(w: &mut W, video: &Video, audios: &[Audio]) -> io::Result<u64> {
    let falta = |que: &str| io::Error::new(io::ErrorKind::InvalidInput, que.to_string());
    let base = video.paquetes.first().ok_or_else(|| falta("no hay video para guardar"))?.pts;
    if video.sps.len() < 4 || video.pps.is_empty() {
        return Err(falta("faltan los parámetros del video"));
    }

    let mut pistas = vec![pista_video(video, base)];
    for a in audios {
        // Empieza en el bloque que suena justo cuando arranca el video.
        let inicio = a.paquetes.iter().rposition(|p| p.pts <= base).unwrap_or(0);
        let paquetes = &a.paquetes[inicio..];
        if !paquetes.is_empty() {
            pistas.push(pista_audio(a, paquetes, base));
        }
    }

    // Trozos de un segundo, intercalados entre pistas.
    let mut orden: Vec<(i64, usize, usize)> = Vec::new();
    for (p, pista) in pistas.iter().enumerate() {
        orden.extend(pista.trozos.iter().enumerate().map(|(t, x)| (x.segundo, p, t)));
    }
    orden.sort_unstable();

    let ftyp = caja(b"ftyp", &[b"isom".as_slice(), &0x200u32.to_be_bytes(), b"isomiso2avc1mp41"].concat());
    let datos: u64 = pistas.iter().flat_map(|p| p.paquetes).map(|p| p.datos.len() as u64).sum();
    // El tamaño del índice no depende de las posiciones, así que se calcula dos veces.
    let mut pos = ftyp.len() as u64 + indice(&pistas).len() as u64 + 16;
    for &(_, p, t) in &orden {
        let trozo = &mut pistas[p].trozos[t];
        trozo.pos = pos;
        pos += trozo.bytes;
    }
    let moov = indice(&pistas);

    w.write_all(&ftyp)?;
    w.write_all(&moov)?;
    w.write_all(&1u32.to_be_bytes())?;
    w.write_all(b"mdat")?;
    w.write_all(&(datos + 16).to_be_bytes())?;
    for &(_, p, t) in &orden {
        let trozo = &pistas[p].trozos[t];
        for paquete in &pistas[p].paquetes[trozo.primero..trozo.primero + trozo.cuantos] {
            w.write_all(&paquete.datos)?;
        }
    }
    w.flush()?;
    Ok(pos)
}

struct Trozo {
    segundo: i64,
    primero: usize,
    cuantos: usize,
    bytes: u64,
    pos: u64,
}

struct Pista<'a> {
    paquetes: &'a [Paquete],
    trozos: Vec<Trozo>,
    escala: i64,
    /// Duración de cada paquete, en unidades de `escala`.
    duraciones: Vec<u32>,
    /// Cuánto del primer paquete se salta para arrancar sincronizado.
    salto: i64,
    /// Silencio inicial, si la pista empieza después que el video.
    espera: i64,
    /// stsd ya armado.
    muestra: Vec<u8>,
    /// Ancho y alto; `None` en audio.
    imagen: Option<(u16, u16)>,
    nombre: &'a str,
}

fn trocear(paquetes: &[Paquete], base: i64) -> Vec<Trozo> {
    let mut trozos: Vec<Trozo> = Vec::new();
    for (i, p) in paquetes.iter().enumerate() {
        let segundo = ((p.pts - base) / SEGUNDO).max(0);
        match trozos.last_mut() {
            Some(t) if t.segundo == segundo => {
                t.cuantos += 1;
                t.bytes += p.datos.len() as u64;
            }
            _ => trozos.push(Trozo { segundo, primero: i, cuantos: 1, bytes: p.datos.len() as u64, pos: 0 }),
        }
    }
    trozos
}

fn pista_video<'a>(v: &Video<'a>, base: i64) -> Pista<'a> {
    let a_escala = |pts: i64| ((pts - base) as i128 * ESCALA_VIDEO as i128 / SEGUNDO as i128) as i64;
    let mut duraciones: Vec<u32> =
        v.paquetes.windows(2).map(|p| (a_escala(p[1].pts) - a_escala(p[0].pts)).max(1) as u32).collect();
    duraciones.push(ESCALA_VIDEO as u32 / v.fps.max(1));

    let mut avcc = vec![1, v.sps[1], v.sps[2], v.sps[3], 0xFF, 0xE1];
    avcc.extend((v.sps.len() as u16).to_be_bytes());
    avcc.extend(v.sps);
    avcc.push(1);
    avcc.extend((v.pps.len() as u16).to_be_bytes());
    avcc.extend(v.pps);
    if matches!(v.sps[1], 100 | 110 | 122 | 144) {
        avcc.extend([0xFD, 0xF8, 0xF8, 0]);
    }

    let mut e = vec![0, 0, 0, 0, 0, 0, 0, 1];
    e.extend([0; 16]);
    e.extend(v.ancho.to_be_bytes());
    e.extend(v.alto.to_be_bytes());
    e.extend([0, 0x48, 0, 0, 0, 0x48, 0, 0, 0, 0, 0, 0, 0, 1]);
    e.extend([0; 32]);
    e.extend([0, 0x18, 0xFF, 0xFF]);
    e.extend(caja(b"avcC", &avcc));
    // Color BT.709 de rango limitado, para que no se vea lavado.
    e.extend(caja(b"colr", &[b"nclx".as_slice(), &[0, 1, 0, 1, 0, 1, 0]].concat()));

    Pista {
        paquetes: v.paquetes,
        trozos: trocear(v.paquetes, base),
        escala: ESCALA_VIDEO,
        duraciones,
        salto: 0,
        espera: 0,
        muestra: caja(b"avc1", &e),
        imagen: Some((v.ancho, v.alto)),
        nombre: "Video",
    }
}

fn pista_audio<'a>(a: &Audio<'a>, paquetes: &'a [Paquete], base: i64) -> Pista<'a> {
    let desfase = (base - paquetes[0].pts) as i128 * HZ as i128 / SEGUNDO as i128;
    let mut dec = vec![0x40, 0x15, 0, 0, 0];
    dec.extend(a.bps.to_be_bytes());
    dec.extend(a.bps.to_be_bytes());
    dec.extend(descriptor(5, a.config));
    let mut es = vec![0, 0, 0];
    es.extend(descriptor(4, &dec));
    es.extend(descriptor(6, &[2]));

    let mut e = vec![0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 16, 0, 0, 0, 0];
    e.extend(((HZ as u32) << 16).to_be_bytes());
    e.extend(completa(b"esds", 0, 0, &descriptor(3, &es)));

    Pista {
        paquetes,
        trozos: trocear(paquetes, base),
        escala: HZ,
        duraciones: vec![BLOQUE as u32; paquetes.len()],
        salto: desfase.max(0) as i64,
        espera: (-desfase).max(0) as i64,
        muestra: caja(b"mp4a", &e),
        imagen: None,
        nombre: a.nombre,
    }
}

fn indice(pistas: &[Pista]) -> Vec<u8> {
    let en_ms = |n: i64, escala: i64| (n * 1000 / escala) as u32;
    let largo = |p: &Pista| p.duraciones.iter().map(|d| *d as i64).sum::<i64>();
    let total = pistas.iter().map(|p| en_ms(largo(p) - p.salto + p.espera, p.escala)).max().unwrap_or(0);

    let mut m = [0u8; 96];
    m[8..12].copy_from_slice(&1000u32.to_be_bytes());
    m[12..16].copy_from_slice(&total.to_be_bytes());
    m[16..20].copy_from_slice(&0x10000u32.to_be_bytes());
    m[20..22].copy_from_slice(&0x100u16.to_be_bytes());
    m[32..68].copy_from_slice(&matriz());
    m[92..96].copy_from_slice(&(pistas.len() as u32 + 1).to_be_bytes());
    let mut moov = completa(b"mvhd", 0, 0, &m);

    for (i, p) in pistas.iter().enumerate() {
        let util = en_ms(largo(p) - p.salto, p.escala);
        let es_video = p.imagen.is_some();

        let mut t = [0u8; 80];
        t[8..12].copy_from_slice(&(i as u32 + 1).to_be_bytes());
        t[16..20].copy_from_slice(&(util + en_ms(p.espera, p.escala)).to_be_bytes());
        if !es_video {
            t[30..32].copy_from_slice(&1u16.to_be_bytes());
            t[32..34].copy_from_slice(&0x100u16.to_be_bytes());
        }
        t[36..72].copy_from_slice(&matriz());
        if let Some((ancho, alto)) = p.imagen {
            t[72..76].copy_from_slice(&((ancho as u32) << 16).to_be_bytes());
            t[76..80].copy_from_slice(&((alto as u32) << 16).to_be_bytes());
        }
        // Solo el video y la primera pista de audio (la mezcla) suenan por defecto.
        let tkhd = completa(b"tkhd", 0, if i < 2 { 3 } else { 2 }, &t);

        let mut elst = Vec::new();
        let mut entradas = 0u32;
        if p.espera > 0 {
            elst.extend(en_ms(p.espera, p.escala).to_be_bytes());
            elst.extend((-1i32).to_be_bytes());
            elst.extend(0x10000u32.to_be_bytes());
            entradas += 1;
        }
        elst.extend(util.to_be_bytes());
        elst.extend((p.salto as i32).to_be_bytes());
        elst.extend(0x10000u32.to_be_bytes());
        entradas += 1;
        let edts = caja(b"edts", &completa(b"elst", 0, 0, &[&entradas.to_be_bytes(), elst.as_slice()].concat()));

        let mut md = vec![0u8; 8];
        md.extend((p.escala as u32).to_be_bytes());
        md.extend((largo(p) as u32).to_be_bytes());
        md.extend([0x55, 0xC4, 0, 0]);
        let mut hd = vec![0u8; 4];
        hd.extend(if es_video { b"vide" } else { b"soun" });
        hd.extend([0; 12]);
        hd.extend(p.nombre.as_bytes());
        hd.push(0);

        let cabeza = if es_video { completa(b"vmhd", 0, 1, &[0; 8]) } else { completa(b"smhd", 0, 0, &[0; 4]) };
        let dref = completa(b"dref", 0, 0, &[1u32.to_be_bytes().as_slice(), &completa(b"url ", 0, 1, &[])].concat());
        let minf = caja(b"minf", &[cabeza, caja(b"dinf", &dref), tabla(p)].concat());
        let mdia = caja(b"mdia", &[completa(b"mdhd", 0, 0, &md), completa(b"hdlr", 0, 0, &hd), minf].concat());
        moov.extend(caja(b"trak", &[tkhd, edts, mdia].concat()));
    }
    caja(b"moov", &moov)
}

fn tabla(p: &Pista) -> Vec<u8> {
    let stsd = completa(b"stsd", 0, 0, &[1u32.to_be_bytes().as_slice(), &p.muestra].concat());

    let mut tiempos: Vec<(u32, u32)> = Vec::new();
    for &d in &p.duraciones {
        match tiempos.last_mut() {
            Some(t) if t.1 == d => t.0 += 1,
            _ => tiempos.push((1, d)),
        }
    }
    let stts = lista(b"stts", tiempos.iter().map(|t| vec![t.0, t.1]));

    let mut grupos: Vec<Vec<u32>> = Vec::new();
    for (i, t) in p.trozos.iter().enumerate() {
        if grupos.last().is_none_or(|g| g[1] != t.cuantos as u32) {
            grupos.push(vec![i as u32 + 1, t.cuantos as u32, 1]);
        }
    }
    let stsc = lista(b"stsc", grupos.into_iter());

    let mut z = vec![0u8; 4];
    z.extend((p.paquetes.len() as u32).to_be_bytes());
    z.extend(p.paquetes.iter().flat_map(|x| (x.datos.len() as u32).to_be_bytes()));
    let stsz = completa(b"stsz", 0, 0, &z);

    let mut o = (p.trozos.len() as u32).to_be_bytes().to_vec();
    o.extend(p.trozos.iter().flat_map(|t| t.pos.to_be_bytes()));
    let co64 = completa(b"co64", 0, 0, &o);

    let mut partes = vec![stsd, stts];
    if p.imagen.is_some() {
        let claves = p.paquetes.iter().enumerate().filter(|(_, x)| x.clave).map(|(i, _)| vec![i as u32 + 1]);
        partes.push(lista(b"stss", claves));
    }
    partes.extend([stsc, stsz, co64]);
    caja(b"stbl", &partes.concat())
}

fn lista(tipo: &[u8; 4], filas: impl Iterator<Item = Vec<u32>>) -> Vec<u8> {
    let mut cuerpo = vec![0u8; 4];
    let mut n = 0u32;
    for fila in filas {
        n += 1;
        cuerpo.extend(fila.iter().flat_map(|v| v.to_be_bytes()));
    }
    cuerpo[..4].copy_from_slice(&n.to_be_bytes());
    completa(tipo, 0, 0, &cuerpo)
}

fn matriz() -> [u8; 36] {
    let mut m = [0u8; 36];
    m[0..4].copy_from_slice(&0x10000u32.to_be_bytes());
    m[16..20].copy_from_slice(&0x10000u32.to_be_bytes());
    m[32..36].copy_from_slice(&0x4000_0000u32.to_be_bytes());
    m
}

fn caja(tipo: &[u8; 4], cuerpo: &[u8]) -> Vec<u8> {
    let mut c = Vec::with_capacity(cuerpo.len() + 8);
    c.extend((cuerpo.len() as u32 + 8).to_be_bytes());
    c.extend(tipo);
    c.extend(cuerpo);
    c
}

fn completa(tipo: &[u8; 4], version: u8, marcas: u32, cuerpo: &[u8]) -> Vec<u8> {
    let cabeza = ((version as u32) << 24 | marcas).to_be_bytes();
    caja(tipo, &[cabeza.as_slice(), cuerpo].concat())
}

fn descriptor(tipo: u8, cuerpo: &[u8]) -> Vec<u8> {
    debug_assert!(cuerpo.len() < 128);
    let mut d = vec![tipo, cuerpo.len() as u8];
    d.extend(cuerpo);
    d
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn separa_los_nales_y_saca_los_parametros() {
        let flujo = [
            0, 0, 0, 1, 0x09, 0x10, 0, 0, 0, 1, 0x67, 100, 0, 40, 1, 0, 0, 0, 1, 0x68, 0xEE, 0, 0, 1, 0x65, 1, 2, 3, 0, 0, 1,
            0x65, 9,
        ];
        let c = convertir(&flujo);
        assert_eq!(c.sps.as_deref(), Some([0x67, 100, 0, 40, 1].as_slice()));
        assert_eq!(c.pps.as_deref(), Some([0x68, 0xEE].as_slice()));
        assert_eq!(c.datos, [0, 0, 0, 4, 0x65, 1, 2, 3, 0, 0, 0, 2, 0x65, 9]);
        assert!(c.clave);
        assert!(!convertir(&[0, 0, 1, 0x41, 7]).clave);
    }

    #[test]
    fn las_posiciones_apuntan_a_los_datos() {
        let paquetes: Vec<Paquete> = (0..90)
            .map(|i| Paquete { datos: vec![i as u8; 10 + i as usize].into(), pts: i * SEGUNDO / 30, clave: i % 30 == 0 })
            .collect();
        let v = Video { ancho: 1920, alto: 1080, fps: 30, sps: &[0x67, 100, 0, 40], pps: &[0x68, 1], paquetes: &paquetes };
        let mut salida = Vec::new();
        let n = escribir(&mut salida, &v, &[]).unwrap();
        assert_eq!(n, salida.len() as u64);
        let co = salida.windows(4).position(|x| x == b"co64").unwrap() + 8;
        assert_eq!(u32::from_be_bytes(salida[co..co + 4].try_into().unwrap()), 3);
        for (t, primero) in [0u8, 30, 60].into_iter().enumerate() {
            let a = co + 4 + t * 8;
            let pos = u64::from_be_bytes(salida[a..a + 8].try_into().unwrap()) as usize;
            assert_eq!(salida[pos], primero);
        }
    }

    #[test]
    fn sin_video_da_error_y_no_un_archivo_roto() {
        let v = Video { ancho: 2, alto: 2, fps: 30, sps: &[0x67, 100, 0, 40], pps: &[0x68], paquetes: &[] };
        assert!(escribir(&mut Vec::new(), &v, &[]).is_err());
    }
}
