//! Encuadre en Linux (Wayland y X11).
//!
//! No hay proceso residente ni atajo global propio (Wayland no lo permite): el atajo se crea en
//! la configuración del sistema y ejecuta `encuadre`, que captura, muestra la superposición y
//! termina. La captura se pide al portal de escritorio, como hacen las apps de GNOME.

mod aviso;
mod captura;
mod portal;
mod portapapeles;
mod ventana;

use crate::rutas;
use crate::superposicion::{Accion, Resultado};

const AYUDA: &str = "Encuadre: capturas de pantalla libres y sin telemetría.

Uso:
  encuadre                 Captura la pantalla (lo normal: asígnalo a una tecla)
  encuadre --version       Muestra la versión
  encuadre --ayuda         Muestra esta ayuda

Para usar la tecla Impr Pant en GNOME: Configuración → Teclado → Atajos de teclado →
Ver y personalizar atajos → Atajos personalizados → «+», con el comando `encuadre`.
Si Impr Pant ya la usa la captura de GNOME, quítasela primero en «Capturas de pantalla».";

pub fn main() {
    // Un fallo inesperado no debe cerrar Encuadre sin decir nada: se anota y se avisa.
    std::panic::set_hook(Box::new(|info| {
        let texto = format!("Error inesperado: {info}");
        rutas::error(&texto);
        eprintln!("{texto}");
        if std::env::args().nth(1).as_deref() != Some("--portapapeles") {
            aviso::mostrar("Encuadre tuvo un error", &texto, true);
        }
    }));
    let argumento = std::env::args().nth(1);
    let codigo = match argumento.as_deref() {
        None | Some("--capturar") => capturar(),
        Some("--portapapeles") => match portapapeles::servir() {
            Ok(()) => 0,
            Err(e) => {
                rutas::error(&format!("Portapapeles: {e}"));
                1
            }
        },
        Some("--version" | "-V") => {
            println!("Encuadre {}", env!("CARGO_PKG_VERSION"));
            0
        }
        Some("--ayuda" | "--help" | "-h") => {
            println!("{AYUDA}");
            0
        }
        Some(otro) => {
            eprintln!("Opción desconocida: {otro}\n\n{AYUDA}");
            2
        }
    };
    std::process::exit(codigo);
}

/// Evita dos capturas a la vez (si se pulsa el atajo dos veces seguidas).
fn una_sola_captura() -> Option<std::fs::File> {
    use std::os::fd::AsRawFd;
    let carpeta = std::env::var_os("XDG_RUNTIME_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let archivo = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(carpeta.join("encuadre.bloqueo"))
        .ok()?;
    let libre = unsafe { libc::flock(archivo.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
    libre.then_some(archivo)
}

fn capturar() -> i32 {
    let Some(_bloqueo) = una_sola_captura() else {
        rutas::info("Ya hay una captura en curso");
        return 0;
    };
    rutas::info(&format!(
        "Encuadre {} (Linux): captura",
        env!("CARGO_PKG_VERSION")
    ));
    let imagen = match captura::pantalla() {
        Ok(i) => i,
        Err(e) => {
            rutas::error(&e);
            aviso::mostrar("No se pudo capturar la pantalla", &e, true);
            return 1;
        }
    };
    match ventana::ejecutar(imagen) {
        Ok(Some(resultado)) => terminar(resultado),
        Ok(None) => 0,
        Err(e) => {
            rutas::error(&e);
            aviso::mostrar("Encuadre no pudo abrirse", &e, true);
            1
        }
    }
}

fn guardar_en(ruta: &std::path::Path, png: &[u8]) -> i32 {
    let resultado = ruta
        .parent()
        .map(std::fs::create_dir_all)
        .unwrap_or(Ok(()))
        .and_then(|_| std::fs::write(ruta, png));
    match resultado {
        Ok(()) => {
            rutas::info(&format!("Captura guardada: {}", ruta.display()));
            aviso::mostrar("Captura guardada", &ruta.display().to_string(), false);
            0
        }
        Err(e) => {
            rutas::error(&format!("No se pudo guardar {}: {e}", ruta.display()));
            aviso::mostrar("No se pudo guardar la captura", &e.to_string(), true);
            1
        }
    }
}

fn terminar(r: Resultado) -> i32 {
    let png = match r.imagen.a_png() {
        Ok(p) => p,
        Err(e) => {
            rutas::error(&format!("No se pudo codificar el PNG: {e}"));
            return 1;
        }
    };
    let nombre = rutas::nombre_captura(rutas::ahora());
    match r.accion {
        Accion::Copiar => match portapapeles::copiar(&r.imagen) {
            Ok(()) => 0,
            Err(e) => {
                rutas::error(&format!("No se pudo copiar: {e}"));
                aviso::mostrar("No se pudo copiar al portapapeles", &e, true);
                1
            }
        },
        Accion::Guardar => guardar_en(&rutas::ruta_libre(&rutas::capturas(), &nombre), &png),
        Accion::GuardarComo => {
            let _ = std::fs::create_dir_all(rutas::capturas());
            match portal::guardar_como(&rutas::capturas(), &nombre) {
                Ok(ruta) => guardar_en(&ruta, &png),
                Err(portal::ErrorPortal::Cancelado) => 0,
                Err(e) => {
                    rutas::error(&format!("Guardar como: {e}"));
                    aviso::mostrar("No se pudo abrir «Guardar como»", &e.to_string(), true);
                    1
                }
            }
        }
        // Ocultos en Linux por ahora.
        Accion::Imprimir | Accion::Compartir => 0,
    }
}
