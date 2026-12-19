//! Encuadre en Windows: API nativa (windows-rs), bandeja, atajo global y diálogos del sistema.

pub mod app;
pub mod captura;
pub mod dialogos;
pub mod pasos;
pub mod portapapeles;
pub mod texto;
pub mod ventana;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::{CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, SetEvent};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::w;

/// Arranque en Windows: una sola instancia (si ya hay una, se le pide una captura).
///
/// Opciones (las usa el instalador):
/// - `--inicio`: arranque con Windows, sin el aviso de bienvenida.
/// - `--salir`: cierra la instancia abierta (para actualizar o desinstalar) y termina.
pub fn main() {
    let opcion = std::env::args().nth(1);
    if opcion.as_deref() == Some("--salir") {
        unsafe {
            if let Ok(evento) = OpenEventW(EVENT_MODIFY_STATE, false, w!("Local\\EncuadreRs.Salir"))
            {
                let _ = SetEvent(evento);
                let _ = CloseHandle(evento);
            }
        }
        return;
    }
    let al_iniciar_windows = opcion.as_deref() == Some("--inicio");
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

    if let Err(e) = app::ejecutar(al_iniciar_windows) {
        crate::rutas::error(&format!("Error fatal: {e}"));
        let texto = texto::Ancho::nuevo(&format!("Encuadre no pudo iniciarse:\n{e}"));
        unsafe {
            MessageBoxW(None, texto.pcwstr(), w!("Encuadre"), MB_OK | MB_ICONERROR);
        }
    }
}
