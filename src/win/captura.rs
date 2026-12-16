//! Captura de la pantalla completa (todos los monitores) y lista de monitores.

use std::ffi::c_void;

use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, EnumDisplayMonitors, GetDC, HDC, HMONITOR, ReleaseDC,
    SRCCOPY, SelectObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};
use windows::core::BOOL;

use crate::geometria::Rect;
use crate::imagen::Imagen;

/// Rectángulo que abarca todos los monitores (puede empezar en negativo).
pub fn pantalla_virtual() -> Rect {
    unsafe {
        Rect::nuevo(
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}

/// Rectángulos de los monitores en coordenadas de pantalla.
pub fn monitores() -> Vec<Rect> {
    unsafe extern "system" fn uno(_: HMONITOR, _: HDC, r: *mut RECT, datos: LPARAM) -> BOOL {
        unsafe {
            let lista = &mut *(datos.0 as *mut Vec<Rect>);
            let r = &*r;
            lista.push(Rect::nuevo(
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
            ));
        }
        BOOL(1)
    }
    let mut lista: Vec<Rect> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(uno), LPARAM(&mut lista as *mut _ as isize));
    }
    lista
}

/// Cabecera de un mapa de bits de 32 bits de arriba abajo.
pub fn cabecera_32(ancho: i32, alto: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ancho,
            biHeight: -alto, // negativo: filas de arriba abajo, como `Imagen`
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// Copia la zona indicada de la pantalla. Con 24 bits efectivos: el alfa se fuerza a 255
/// (la pantalla no tiene transparencia y así el PNG nunca sale transparente).
pub fn capturar(zona: &Rect) -> windows::core::Result<Imagen> {
    unsafe {
        let pantalla = GetDC(None);
        let memoria = CreateCompatibleDC(Some(pantalla));
        let mut bits: *mut c_void = std::ptr::null_mut();
        let resultado = CreateDIBSection(
            Some(memoria),
            &cabecera_32(zona.ancho, zona.alto),
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        );
        let imagen = match resultado {
            Ok(mapa) => {
                let anterior = SelectObject(memoria, mapa.into());
                let copia = BitBlt(
                    memoria,
                    0,
                    0,
                    zona.ancho,
                    zona.alto,
                    Some(pantalla),
                    zona.x,
                    zona.y,
                    SRCCOPY | CAPTUREBLT,
                );
                let mut datos = std::slice::from_raw_parts(
                    bits as *const u8,
                    (zona.ancho * zona.alto * 4) as usize,
                )
                .to_vec();
                SelectObject(memoria, anterior);
                let _ = DeleteObject(mapa.into());
                copia.map(|_| {
                    for p in datos.as_chunks_mut::<4>().0 {
                        p[3] = 255;
                    }
                    Imagen {
                        ancho: zona.ancho,
                        alto: zona.alto,
                        datos,
                    }
                })
            }
            Err(e) => Err(e),
        };
        let _ = DeleteDC(memoria);
        ReleaseDC(None, pantalla);
        imagen
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn captura_una_zona_opaca() {
        let r = Rect::nuevo(0, 0, 32, 16);
        let img = capturar(&r).unwrap();
        assert_eq!(
            (img.ancho, img.alto, img.datos.len()),
            (32, 16, 32 * 16 * 4)
        );
        assert!(img.datos.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    }

    #[test]
    fn hay_al_menos_un_monitor_dentro_de_la_pantalla_virtual() {
        let v = pantalla_virtual();
        let m = monitores();
        assert!(!m.is_empty());
        assert!(m.iter().all(|r| v.interseccion(r) == *r));
    }
}
