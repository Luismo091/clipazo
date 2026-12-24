//! Traduce "Alt+F8" a lo que espera Windows.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Atajo {
    pub modificadores: u32,
    pub tecla: u32,
}

pub fn leer(texto: &str) -> Result<Atajo, String> {
    let mut modificadores = 0;
    let mut tecla = None;
    for parte in texto.split('+').map(|p| p.trim().to_uppercase()) {
        match parte.as_str() {
            "ALT" => modificadores |= 1,
            "CTRL" | "CONTROL" => modificadores |= 2,
            "SHIFT" | "MAYUS" => modificadores |= 4,
            otra if tecla.is_none() => {
                tecla = Some(codigo(otra).ok_or_else(|| format!("No conozco la tecla «{otra}» en «{texto}»"))?)
            }
            _ => return Err(format!("El atajo «{texto}» tiene más de una tecla")),
        }
    }
    let tecla = tecla.ok_or_else(|| format!("Al atajo «{texto}» le falta la tecla"))?;
    Ok(Atajo { modificadores, tecla })
}

fn codigo(t: &str) -> Option<u32> {
    if let Some(n) = t.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then_some(0x6F + n);
    }
    let mut letras = t.chars();
    if let (Some(c), None) = (letras.next(), letras.next()) {
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            return Some(c as u32);
        }
    }
    Some(match t {
        "INSERT" => 0x2D,
        "HOME" | "INICIO" => 0x24,
        "END" | "FIN" => 0x23,
        "PAUSE" | "PAUSA" => 0x13,
        _ => return None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_atajos() {
        assert_eq!(leer("F8"), Ok(Atajo { modificadores: 0, tecla: 0x77 }));
        assert_eq!(leer("alt + c"), Ok(Atajo { modificadores: 1, tecla: 0x43 }));
        assert_eq!(leer("Ctrl+Shift+F12"), Ok(Atajo { modificadores: 6, tecla: 0x7B }));
        assert_eq!(leer("F"), Ok(Atajo { modificadores: 0, tecla: 0x46 }));
    }

    #[test]
    fn rechaza_atajos_malos() {
        for malo in ["", "Alt", "F25", "A+B", "Alt+Ñ"] {
            assert!(leer(malo).is_err(), "{malo}");
        }
    }
}
