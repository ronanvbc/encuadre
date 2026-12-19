//! Encuadre en Windows: API nativa (windows-rs), bandeja, atajo global y diálogos del sistema.

pub mod app;
pub mod captura;
pub mod dialogos;
pub mod opciones;
pub mod pasos;
pub mod portapapeles;
pub mod texto;
pub mod ventana;
pub mod ventana_opciones;

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::{CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, SetEvent};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::w;

/// Nombre de los objetos con los que se comunican las copias de Encuadre (instancia única,
/// «captura», «salir»). Con ENCUADRE_RS_DATOS (pruebas) llevan además una marca de esa carpeta:
/// así una prueba nunca cierra ni manda capturar a la copia que el usuario tiene abierta.
pub fn nombre_local(base: &str) -> texto::Ancho {
    texto::Ancho::nuevo(&nombre_para(
        base,
        std::env::var("ENCUADRE_RS_DATOS").ok().as_deref(),
    ))
}

fn nombre_para(base: &str, datos: Option<&str>) -> String {
    let marca = datos
        .filter(|d| !d.is_empty())
        .map(|d| {
            // FNV-1a: estable entre procesos (a diferencia del hash de la biblioteca estándar).
            let h = d
                .to_lowercase()
                .bytes()
                .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                    (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
                });
            format!(".{h:016x}")
        })
        .unwrap_or_default();
    format!("Local\\EncuadreRs.{base}{marca}")
}

/// Arranque en Windows: una sola instancia (si ya hay una, se le pide una captura).
///
/// Opciones (las usa el instalador):
/// - `--inicio`: arranque con Windows, sin el aviso de bienvenida.
/// - `--salir`: cierra la instancia abierta (para actualizar o desinstalar) y termina.
pub fn main() {
    let opcion = std::env::args().nth(1);
    if opcion.as_deref() == Some("--salir") {
        unsafe {
            if let Ok(evento) =
                OpenEventW(EVENT_MODIFY_STATE, false, nombre_local("Salir").pcwstr())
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
        let _mutex = CreateMutexW(None, true, nombre_local("Instancia").pcwstr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(evento) =
                OpenEventW(EVENT_MODIFY_STATE, false, nombre_local("Capturar").pcwstr())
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

#[cfg(test)]
mod pruebas {
    use super::nombre_para;

    #[test]
    fn las_pruebas_no_usan_los_nombres_de_la_copia_del_usuario() {
        // Sin carpeta de pruebas: los nombres de siempre (los conoce el instalador).
        assert_eq!(nombre_para("Salir", None), "Local\\EncuadreRs.Salir");
        assert_eq!(nombre_para("Salir", Some("")), "Local\\EncuadreRs.Salir");
        let a = nombre_para("Salir", Some(r"C:\Temp\prueba"));
        assert!(
            a.starts_with("Local\\EncuadreRs.Salir.") && a.len() > 30,
            "{a}"
        );
        assert_eq!(a, nombre_para("Salir", Some(r"c:\temp\PRUEBA")));
        assert_ne!(a, nombre_para("Salir", Some(r"C:\Temp\otra")));
    }
}
