//! Portapapeles en Linux.
//!
//! En Linux el contenido del portapapeles lo «sirve» el programa que copió, mientras siga abierto.
//! Por eso, al copiar, Encuadre lanza una copia de sí mismo en segundo plano
//! (`encuadre --portapapeles`) que guarda la imagen hasta que otra aplicación copie algo; así la
//! captura se puede pegar aunque la ventana ya se haya cerrado.
//! En GNOME (Wayland) se usa el portapapeles de X11, que GNOME comparte con las apps Wayland.

use std::io::{Read, Write};
use std::process::{Command, Stdio};

use crate::imagen::Imagen;

/// Copia la imagen al portapapeles (la sirve un proceso en segundo plano).
pub fn copiar(imagen: &Imagen) -> Result<(), String> {
    let ejecutable = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut hijo = {
        use std::os::unix::process::CommandExt;
        Command::new(ejecutable)
            .arg("--portapapeles")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0) // que no se cierre con Ctrl+C en la terminal que lo lanzó
            .spawn()
            .map_err(|e| e.to_string())?
    };
    let mut entrada = hijo.stdin.take().ok_or("sin entrada")?;
    entrada
        .write_all(&(imagen.ancho as u32).to_le_bytes())
        .map_err(|e| e.to_string())?;
    entrada
        .write_all(&(imagen.alto as u32).to_le_bytes())
        .map_err(|e| e.to_string())?;
    entrada
        .write_all(&imagen.datos)
        .map_err(|e| e.to_string())?;
    drop(entrada);
    // Si falla, falla enseguida (sin pantalla, sin portapapeles…).
    std::thread::sleep(std::time::Duration::from_millis(400));
    match hijo.try_wait() {
        Ok(Some(estado)) if !estado.success() => Err("no se pudo acceder al portapapeles".into()),
        _ => Ok(()),
    }
}

/// Proceso en segundo plano: lee la imagen de la entrada estándar y la mantiene en el
/// portapapeles hasta que otra aplicación copie algo.
pub fn servir() -> Result<(), String> {
    let mut datos = Vec::new();
    std::io::stdin()
        .read_to_end(&mut datos)
        .map_err(|e| e.to_string())?;
    if datos.len() < 8 {
        return Err("no llegó ninguna imagen".into());
    }
    let ancho = u32::from_le_bytes(datos[0..4].try_into().unwrap()) as usize;
    let alto = u32::from_le_bytes(datos[4..8].try_into().unwrap()) as usize;
    let bgra = &datos[8..];
    if bgra.len() != ancho * alto * 4 {
        return Err("tamaño de imagen incorrecto".into());
    }
    let mut rgba = bgra.to_vec();
    for p in rgba.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    use arboard::SetExtLinux;
    arboard::Clipboard::new()
        .map_err(|e| e.to_string())?
        .set()
        .wait()
        .image(arboard::ImageData {
            width: ancho,
            height: alto,
            bytes: rgba.into(),
        })
        .map_err(|e| e.to_string())
}

/// Texto del portapapeles (para pegar en un texto o en el cuadro de los pasos).
pub fn leer_texto() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}
