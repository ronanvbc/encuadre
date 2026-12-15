//! Encuadre: capturas de pantalla rápidas para Windows, escrito en Rust.

#![cfg_attr(not(test), windows_subsystem = "windows")]

mod anotaciones;
mod app;
mod captura;
mod dialogos;
mod geometria;
mod iconos;
mod imagen;
mod nube;
mod pasos;
mod portapapeles;
mod rutas;
mod superposicion;
mod texto;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::{CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, SetEvent};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::w;

fn main() {
    unsafe {
        // Píxeles reales en cada monitor (sin escalado borroso).
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        // Una sola instancia: si ya hay una, se le pide una captura y se sale.
        let _mutex = CreateMutexW(None, true, w!("Local\\EncuadreRs.Instancia"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(evento) =
                OpenEventW(EVENT_MODIFY_STATE, false, w!("Local\\EncuadreRs.Capturar"))
            {
                let _ = SetEvent(evento);
                let _ = CloseHandle(evento);
            }
            return;
        }
    }

    if let Err(e) = app::ejecutar() {
        rutas::error(&format!("Error fatal: {e}"));
        let texto = texto::Ancho::nuevo(&format!("Encuadre no pudo iniciarse:\n{e}"));
        unsafe {
            MessageBoxW(None, texto.pcwstr(), w!("Encuadre"), MB_OK | MB_ICONERROR);
        }
    }
}
