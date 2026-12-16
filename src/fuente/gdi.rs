//! Textos con GDI (Windows): Segoe UI en escala de grises, que sirve directamente como opacidad.

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CALCRECT, DT_CENTER, DT_EXPANDTABS,
    DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW,
    OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::core::w;

use crate::anotaciones::{Disposicion, Mascara};
use crate::win::captura::cabecera_32;
use crate::win::texto::Ancho;

pub fn rasterizar(texto: &str, px: i32, peso: i32, disposicion: Disposicion) -> Mascara {
    let (formato, ancho_max): (DRAW_TEXT_FORMAT, i32) = match disposicion {
        Disposicion::Linea => (DT_SINGLELINE | DT_NOPREFIX | DT_CENTER, 10_000),
        Disposicion::Parrafo(ancho) => (DT_WORDBREAK | DT_NOPREFIX, ancho),
        Disposicion::Lineas => (DT_NOPREFIX | DT_EXPANDTABS, 10_000),
    };
    unsafe {
        let dc = CreateCompatibleDC(None);
        let fuente = CreateFontW(
            -px,
            0,
            0,
            0,
            peso,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY, // escala de grises (no ClearType): sirve como opacidad
            0,
            w!("Segoe UI"),
        );
        let fuente_anterior = SelectObject(dc, fuente.into());
        // Una línea vacía al final también ocupa alto (para el cursor del texto).
        let base = if texto.is_empty() {
            " ".to_string()
        } else if texto.ends_with('\n') {
            format!("{texto} ")
        } else {
            texto.to_string()
        };
        let mut t = Ancho::nuevo(&base);
        let mut medida = RECT {
            left: 0,
            top: 0,
            right: ancho_max,
            bottom: 0,
        };
        DrawTextW(dc, t.sin_nulo(), &mut medida, formato | DT_CALCRECT);
        let ancho = (medida.right - medida.left).max(1) + 2;
        let alto = (medida.bottom - medida.top).max(1);

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut alfa = vec![0u8; (ancho * alto) as usize];
        if let Ok(mapa) = CreateDIBSection(
            Some(dc),
            &cabecera_32(ancho, alto),
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        ) {
            let anterior = SelectObject(dc, mapa.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00FF_FFFF));
            let mut r = RECT {
                left: 1,
                top: 0,
                right: ancho - 1,
                bottom: alto,
            };
            DrawTextW(dc, t.sin_nulo(), &mut r, formato);
            let px_bgra =
                std::slice::from_raw_parts(bits as *const u8, (ancho * alto * 4) as usize);
            for (i, p) in px_bgra.as_chunks::<4>().0.iter().enumerate() {
                alfa[i] = p[1]; // canal verde: blanco sobre negro = opacidad
            }
            SelectObject(dc, anterior);
            let _ = DeleteObject(mapa.into());
        }
        SelectObject(dc, fuente_anterior);
        let _ = DeleteObject(fuente.into());
        let _ = DeleteDC(dc);
        Mascara { ancho, alto, alfa }
    }
}
