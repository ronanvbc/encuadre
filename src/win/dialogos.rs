//! Diálogos de Windows: elegir color, guardar como e imprimir.

use std::path::PathBuf;

use windows::Win32::Foundation::{COLORREF, GlobalFree, HWND};
use windows::Win32::Graphics::Gdi::{
    DIB_RGB_COLORS, DeleteDC, GetDeviceCaps, HALFTONE, HORZRES, LOGPIXELSX, SRCCOPY,
    SetStretchBltMode, StretchDIBits, VERTRES,
};
use windows::Win32::Storage::Xps::{DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::UI::Controls::Dialogs::{
    CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW, ChooseColorW, GetSaveFileNameW,
    OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW, PD_NOPAGENUMS,
    PD_NOSELECTION, PD_RETURNDC, PRINTDLGW, PrintDlgW,
};
use windows::core::{PWSTR, w};

use crate::anotaciones::Color;
use crate::imagen::Imagen;
use crate::win::captura::cabecera_32;
use crate::win::texto::Ancho;

/// Colores personalizados del selector (se recuerdan mientras la app está abierta).
static mut PERSONALIZADOS: [COLORREF; 16] = [COLORREF(0x00FF_FFFF); 16];

/// Selector de color de Windows. Devuelve el color en BGRA si se acepta.
pub fn elegir_color(dueno: HWND, inicial: Color) -> Option<Color> {
    let mut cc = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as u32,
        hwndOwner: dueno,
        rgbResult: COLORREF(
            inicial[2] as u32 | (inicial[1] as u32) << 8 | (inicial[0] as u32) << 16,
        ),
        lpCustColors: &raw mut PERSONALIZADOS as *mut COLORREF,
        Flags: CC_RGBINIT | CC_FULLOPEN | CC_ANYCOLOR,
        ..Default::default()
    };
    unsafe { ChooseColorW(&mut cc) }.as_bool().then(|| {
        let c = cc.rgbResult.0;
        [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]
    })
}

/// Diálogo «Guardar como» (PNG). Devuelve la ruta elegida, con extensión .png.
pub fn guardar_como(carpeta: &std::path::Path, nombre: &str) -> Option<PathBuf> {
    let mut bufer = [0u16; 1024];
    for (i, c) in nombre.encode_utf16().take(1000).enumerate() {
        bufer[i] = c;
    }
    let inicial = Ancho::nuevo(&carpeta.to_string_lossy());
    let mut ofn = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        lpstrFilter: w!("Imagen PNG (*.png)\0*.png\0"),
        lpstrFile: PWSTR(bufer.as_mut_ptr()),
        nMaxFile: bufer.len() as u32,
        lpstrInitialDir: inicial.pcwstr(),
        lpstrTitle: w!("Guardar captura como"),
        lpstrDefExt: w!("png"),
        Flags: OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR,
        ..Default::default()
    };
    if !unsafe { GetSaveFileNameW(&mut ofn) }.as_bool() {
        return None;
    }
    let n = bufer.iter().position(|c| *c == 0).unwrap_or(bufer.len());
    let mut ruta = PathBuf::from(String::from_utf16_lossy(&bufer[..n]));
    if !ruta
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        ruta.set_extension("png");
    }
    Some(ruta)
}

/// Tamaño y posición de la imagen en la página: cabe entera, centrada, sin agrandarse más
/// allá de su tamaño real (a 96 ppp en pantalla → ppp de la impresora).
pub fn encajar(imagen: (i32, i32), pagina: (i32, i32), ppp_impresora: i32) -> (i32, i32, i32, i32) {
    let natural = ppp_impresora.max(96) as f64 / 96.0;
    let escala = (pagina.0 as f64 / imagen.0 as f64)
        .min(pagina.1 as f64 / imagen.1 as f64)
        .min(natural);
    let (ancho, alto) = (
        (imagen.0 as f64 * escala) as i32,
        (imagen.1 as f64 * escala) as i32,
    );
    ((pagina.0 - ancho) / 2, (pagina.1 - alto) / 2, ancho, alto)
}

/// Muestra el diálogo de impresión e imprime la imagen en una página.
/// `Ok(false)` si el usuario cancela.
pub fn imprimir(imagen: &Imagen) -> Result<bool, String> {
    let mut pd = PRINTDLGW {
        lStructSize: size_of::<PRINTDLGW>() as u32,
        Flags: PD_RETURNDC | PD_NOPAGENUMS | PD_NOSELECTION,
        nCopies: 1,
        ..Default::default()
    };
    unsafe {
        if !PrintDlgW(&mut pd).as_bool() {
            return Ok(false);
        }
        let hdc = pd.hDC;
        let resultado = (|| {
            let doc = DOCINFOW {
                cbSize: size_of::<DOCINFOW>() as i32,
                lpszDocName: w!("Captura de Encuadre"),
                ..Default::default()
            };
            if StartDocW(hdc, &doc) <= 0 {
                return Err("La impresora no aceptó el documento".to_string());
            }
            StartPage(hdc);
            let pagina = (
                GetDeviceCaps(Some(hdc), HORZRES),
                GetDeviceCaps(Some(hdc), VERTRES),
            );
            let (x, y, ancho, alto) = encajar(
                (imagen.ancho, imagen.alto),
                pagina,
                GetDeviceCaps(Some(hdc), LOGPIXELSX),
            );
            SetStretchBltMode(hdc, HALFTONE);
            let copiadas = StretchDIBits(
                hdc,
                x,
                y,
                ancho,
                alto,
                0,
                0,
                imagen.ancho,
                imagen.alto,
                Some(imagen.datos.as_ptr() as *const _),
                &cabecera_32(imagen.ancho, imagen.alto),
                DIB_RGB_COLORS,
                SRCCOPY,
            );
            EndPage(hdc);
            EndDoc(hdc);
            if copiadas == 0 {
                Err("No se pudo enviar la imagen a la impresora".to_string())
            } else {
                Ok(true)
            }
        })();
        let _ = DeleteDC(hdc);
        if !pd.hDevMode.is_invalid() {
            let _ = GlobalFree(Some(pd.hDevMode));
        }
        if !pd.hDevNames.is_invalid() {
            let _ = GlobalFree(Some(pd.hDevNames));
        }
        resultado
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn encajar_en_la_pagina() {
        // A4 a 600 ppp: 4960×7016. Una captura de 1920×1080 a tamaño real (×6,25) no cabe: se reduce.
        let (x, y, ancho, alto) = encajar((1920, 1080), (4960, 7016), 600);
        assert_eq!(ancho, 4960);
        assert_eq!((x, alto), (0, 2790));
        assert!(y > 0);
        // Una captura pequeña se imprime a su tamaño real, centrada.
        let (x, _, ancho, _) = encajar((200, 100), (4960, 7016), 600);
        assert_eq!(ancho, 1250);
        assert_eq!(x, (4960 - 1250) / 2);
    }
}
