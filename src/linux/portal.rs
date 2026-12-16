//! Portal de escritorio (xdg-desktop-portal) por D-Bus: la forma estándar en Wayland de pedir
//! al sistema una captura de pantalla o un diálogo «Guardar como», con permiso del usuario.

use std::collections::HashMap;

use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

const DESTINO: &str = "org.freedesktop.portal.Desktop";
const RUTA: &str = "/org/freedesktop/portal/desktop";

/// Respuesta de una petición al portal.
pub type Resultados = HashMap<String, OwnedValue>;

#[derive(Debug)]
pub enum ErrorPortal {
    /// El usuario canceló (o denegó el permiso).
    Cancelado,
    Fallo(String),
}

impl std::fmt::Display for ErrorPortal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorPortal::Cancelado => write!(f, "cancelado por el usuario"),
            ErrorPortal::Fallo(e) => write!(f, "{e}"),
        }
    }
}

fn fallo(e: impl std::fmt::Display) -> ErrorPortal {
    ErrorPortal::Fallo(e.to_string())
}

/// Ruta del objeto «Request» que el portal crea para una petición con este `token`
/// (según la especificación: /org/freedesktop/portal/desktop/request/REMITENTE/TOKEN).
pub fn ruta_peticion(remitente: &str, token: &str) -> String {
    let remitente = remitente.trim_start_matches(':').replace('.', "_");
    format!("{RUTA}/request/{remitente}/{token}")
}

/// Hace una petición al portal y espera su respuesta (señal `Response`).
/// `llamar` hace la llamada con la conexión y el `handle_token` que debe ir en las opciones.
fn pedir(
    llamar: impl FnOnce(&Connection, String) -> zbus::Result<zbus::Message>,
) -> Result<Resultados, ErrorPortal> {
    let conexion = Connection::session().map_err(fallo)?;
    let remitente = conexion
        .unique_name()
        .ok_or_else(|| fallo("sin nombre en el bus"))?
        .to_string();
    let token = format!("encuadre{}_{}", std::process::id(), contador());
    // Escuchar la respuesta ANTES de pedir, para no perderla.
    let peticion = Proxy::new(
        &conexion,
        DESTINO,
        ruta_peticion(&remitente, &token),
        "org.freedesktop.portal.Request",
    )
    .map_err(fallo)?;
    let mut respuestas = peticion.receive_signal("Response").map_err(fallo)?;
    llamar(&conexion, token).map_err(fallo)?;
    let mensaje = respuestas
        .next()
        .ok_or_else(|| fallo("el portal no respondió"))?;
    let (codigo, resultados): (u32, Resultados) = mensaje.body().deserialize().map_err(fallo)?;
    match codigo {
        0 => Ok(resultados),
        1 => Err(ErrorPortal::Cancelado),
        _ => Err(fallo("el portal rechazó la petición")),
    }
}

fn contador() -> u32 {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}

/// `file:///home/ana/Im%C3%A1genes/x.png` → `/home/ana/Imágenes/x.png`.
pub fn ruta_de_uri(uri: &str) -> Option<std::path::PathBuf> {
    let resto = uri.strip_prefix("file://")?;
    let bytes = resto.as_bytes();
    let mut v = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(b) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?, 16)
        {
            v.push(b);
            i += 3;
            continue;
        }
        v.push(bytes[i]);
        i += 1;
    }
    use std::os::unix::ffi::OsStringExt;
    Some(std::ffi::OsString::from_vec(v).into())
}

/// Captura de toda la pantalla (todos los monitores). Devuelve el archivo PNG que crea el portal.
/// La primera vez, GNOME pregunta si Encuadre puede hacer capturas.
pub fn captura() -> Result<std::path::PathBuf, ErrorPortal> {
    let resultados = pedir(|conexion, token| {
        let mut opciones: HashMap<&str, Value> = HashMap::new();
        opciones.insert("handle_token", Value::from(token));
        opciones.insert("interactive", Value::from(false));
        conexion.call_method(
            Some(DESTINO),
            RUTA,
            Some("org.freedesktop.portal.Screenshot"),
            "Screenshot",
            &("", opciones),
        )
    })?;
    let uri: String = resultados
        .get("uri")
        .and_then(|v| String::try_from(v.clone()).ok())
        .ok_or_else(|| fallo("el portal no devolvió la imagen"))?;
    ruta_de_uri(&uri).ok_or_else(|| fallo(format!("ruta no válida: {uri}")))
}

/// Diálogo «Guardar como» del sistema. Devuelve la ruta elegida.
pub fn guardar_como(
    carpeta: &std::path::Path,
    nombre: &str,
) -> Result<std::path::PathBuf, ErrorPortal> {
    use std::os::unix::ffi::OsStrExt;
    let mut carpeta_bytes = carpeta.as_os_str().as_bytes().to_vec();
    carpeta_bytes.push(0); // el portal la espera terminada en NUL
    let resultados = pedir(move |conexion, token| {
        let mut opciones: HashMap<&str, Value> = HashMap::new();
        opciones.insert("handle_token", Value::from(token));
        opciones.insert("current_name", Value::from(nombre.to_string()));
        opciones.insert("current_folder", Value::from(carpeta_bytes));
        opciones.insert("modal", Value::from(true));
        let cuerpo = ("", "Guardar captura como", opciones);
        conexion.call_method(
            Some(DESTINO),
            RUTA,
            Some("org.freedesktop.portal.FileChooser"),
            "SaveFile",
            &cuerpo,
        )
    })?;
    let uris: Vec<String> = resultados
        .get("uris")
        .and_then(|v| Vec::<String>::try_from(v.clone()).ok())
        .unwrap_or_default();
    uris.first()
        .and_then(|u| ruta_de_uri(u))
        .ok_or_else(|| fallo("no se eligió ningún archivo"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ruta_de_la_peticion() {
        assert_eq!(
            ruta_peticion(":1.234", "encuadre5_0"),
            "/org/freedesktop/portal/desktop/request/1_234/encuadre5_0"
        );
    }

    #[test]
    fn uri_a_ruta() {
        assert_eq!(
            ruta_de_uri("file:///home/ana/Im%C3%A1genes/Captura%201.png").unwrap(),
            std::path::PathBuf::from("/home/ana/Imágenes/Captura 1.png")
        );
        assert!(ruta_de_uri("https://x").is_none());
    }
}
