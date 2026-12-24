//! Dibuja los emojis que se ponen sobre un edit, con la letra a color de Windows.

use anyhow::{Context, Result};
use clipazo_nucleo::edicion::LADO_EMOJI as LADO;
use clipazo_nucleo::emocion::Emocion;
use windows::core::w;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

/// Los mismos que muestra la ventana (`EMOCION` en `Iconos.tsx`).
fn letra(e: Emocion) -> &'static str {
    match e {
        Emocion::Grito => "😱",
        Emocion::Risa => "😂",
        Emocion::Felicidad => "🥳",
        Emocion::Sorpresa => "🤯",
        Emocion::Rabia => "😡",
        Emocion::Otra => "💬",
    }
}

/// Puntos BGRA de un cuadrado de `LADO`.
pub fn dibujar(e: Emocion) -> Result<Vec<u8>> {
    let lado = LADO as f32;
    let texto: Vec<u16> = letra(e).encode_utf16().collect();
    let mut puntos = vec![0; (LADO * LADO * 4) as usize];
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let imagenes: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let imagen = imagenes.CreateBitmap(LADO, LADO, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnDemand)?;
        let dibujo: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let lienzo = dibujo.CreateWicBitmapRenderTarget(&imagen, &D2D1_RENDER_TARGET_PROPERTIES::default())?;
        let letras: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let normal = (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
        let formato = letras.CreateTextFormat(w!("Segoe UI Emoji"), None, normal.0, normal.1, normal.2, lado * 0.7, w!("es"))?;
        formato.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        formato.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let blanco = lienzo.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
        let hoja = D2D_RECT_F { left: 0.0, top: 0.0, right: lado, bottom: lado };
        lienzo.BeginDraw();
        lienzo.Clear(None);
        lienzo.DrawText(&texto, &formato, &hoja, &blanco, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
        lienzo.EndDraw(None, None).context("no pude dibujar el emoji")?;
        imagen.CopyPixels(std::ptr::null(), LADO * 4, &mut puntos)?;
    }
    // Windows entrega el color multiplicado por la transparencia y ffmpeg lo espera aparte.
    for p in puntos.chunks_exact_mut(4).filter(|p| p[3] > 0) {
        let a = p[3] as u32;
        p[..3].iter_mut().for_each(|c| *c = (*c as u32 * 255 / a).min(255) as u8);
    }
    Ok(puntos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn salen_a_color_centrados_y_sin_fondo() {
        for e in [Emocion::Grito, Emocion::Risa, Emocion::Felicidad, Emocion::Sorpresa, Emocion::Rabia] {
            let p = dibujar(e).unwrap();
            let punto = |x: u32, y: u32| <[u8; 4]>::try_from(&p[((y * LADO + x) * 4) as usize..][..4]).unwrap();
            for (x, y) in [(0, 0), (LADO - 1, 0), (0, LADO - 1), (LADO - 1, LADO - 1), (LADO / 2, 2), (LADO / 2, LADO - 3)] {
                assert_eq!(punto(x, y)[3], 0, "{e:?} se sale en {x},{y}");
            }
            assert_eq!(punto(LADO / 2, LADO / 2)[3], 255);
            let vivos = p.chunks_exact(4).filter(|c| c[2].abs_diff(c[0]) > 60).count() as u32;
            assert!(vivos > LADO * LADO / 6, "{e:?} salió sin color: {vivos}");
        }
    }
}
