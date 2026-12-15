//! Copia de imágenes al portapapeles: mapa de bits (CF_DIB) y PNG para las apps que lo aceptan.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_DIB;
use windows::core::w;

use crate::imagen::Imagen;

/// Entrega un bloque de bytes al portapapeles (que pasa a ser su dueño).
unsafe fn poner(formato: u32, datos: &[u8]) -> windows::core::Result<()> {
    unsafe {
        let memoria = GlobalAlloc(GMEM_MOVEABLE, datos.len())?;
        let destino = GlobalLock(memoria) as *mut u8;
        if destino.is_null() {
            let _ = GlobalFree(Some(memoria));
            return Err(windows::core::Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(datos.as_ptr(), destino, datos.len());
        let _ = GlobalUnlock(memoria);
        if let Err(e) = SetClipboardData(formato, Some(HANDLE(memoria.0))) {
            let _ = GlobalFree(Some(memoria));
            return Err(e);
        }
        Ok(())
    }
}

pub fn copiar(dueno: HWND, imagen: &Imagen, png: &[u8]) -> windows::core::Result<()> {
    unsafe {
        // Otra aplicación puede tener el portapapeles abierto un instante: reintentar.
        let mut abierto = OpenClipboard(Some(dueno));
        for _ in 0..10 {
            if abierto.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
            abierto = OpenClipboard(Some(dueno));
        }
        abierto?;
        let resultado = (|| {
            EmptyClipboard()?;
            poner(CF_DIB.0 as u32, &imagen.a_dib24())?;
            let formato_png = RegisterClipboardFormatW(w!("PNG"));
            if formato_png != 0 {
                let _ = poner(formato_png, png);
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        resultado
    }
}

const CF_UNICODETEXT: u32 = 13;

/// Copia un texto (p. ej. un enlace) al portapapeles.
pub fn copiar_texto(dueno: HWND, texto: &str) -> windows::core::Result<()> {
    let mut bytes: Vec<u8> = texto
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    bytes.shrink_to_fit();
    unsafe {
        OpenClipboard(Some(dueno))?;
        let resultado = EmptyClipboard().and_then(|_| poner(CF_UNICODETEXT, &bytes));
        let _ = CloseClipboard();
        resultado
    }
}

/// Texto del portapapeles, si lo hay.
pub fn leer_texto(dueno: HWND) -> Option<String> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{GetClipboardData, IsClipboardFormatAvailable};
    use windows::Win32::System::Memory::GlobalSize;
    unsafe {
        IsClipboardFormatAvailable(CF_UNICODETEXT).ok()?;
        OpenClipboard(Some(dueno)).ok()?;
        let texto = (|| {
            let datos = GetClipboardData(CF_UNICODETEXT).ok()?;
            let memoria = HGLOBAL(datos.0);
            let p = GlobalLock(memoria) as *const u16;
            if p.is_null() {
                return None;
            }
            let maximo = GlobalSize(memoria) / 2;
            let s = std::slice::from_raw_parts(p, maximo);
            let n = s.iter().position(|c| *c == 0).unwrap_or(maximo);
            let t = String::from_utf16_lossy(&s[..n]);
            let _ = GlobalUnlock(memoria);
            Some(t)
        })();
        let _ = CloseClipboard();
        texto
    }
}
