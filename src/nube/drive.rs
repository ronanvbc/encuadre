//! Google Drive v3: carpeta de Encuadre, subida de capturas y correo de la cuenta.

use super::codificacion::codificar;
use super::http::{Respuesta, enviar};
use super::{ErrorNube, json};

pub const URL_ARCHIVOS: &str = "https://www.googleapis.com/drive/v3/files";
pub const URL_SUBIDA: &str =
    "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id";
pub const URL_CUENTA: &str = "https://www.googleapis.com/drive/v3/about?fields=user(emailAddress)";
pub const TIPO_CARPETA: &str = "application/vnd.google-apps.folder";
pub const NOMBRE_CARPETA: &str = "Encuadre";
const LIMITE: &str = "encuadre_limite_7d1f0b";

/// Resultado de una operación: 401 indica que el token de acceso ya no vale (se refresca y se repite).
fn comprobar(r: Respuesta) -> Result<Respuesta, ErrorNube> {
    match r.estado {
        200..=299 => Ok(r),
        401 => Err(ErrorNube::TokenCaducado),
        404 => Err(ErrorNube::NoEncontrado),
        e => Err(ErrorNube::Red(format!(
            "Google Drive respondió {e}: {}",
            r.texto().trim()
        ))),
    }
}

fn autorizacion(acceso: &str) -> String {
    format!("Bearer {acceso}")
}

/// Consulta de búsqueda de la carpeta (las comillas simples del nombre se escapan).
pub fn consulta_carpeta(nombre: &str) -> String {
    let nombre = nombre.replace('\\', "\\\\").replace('\'', "\\'");
    format!("mimeType='{TIPO_CARPETA}' and name='{nombre}' and trashed=false")
}

/// Busca la carpeta de Encuadre (creada por la propia app) o la crea. Devuelve su ID.
pub fn buscar_o_crear_carpeta(acceso: &str) -> Result<String, ErrorNube> {
    let url = format!(
        "{URL_ARCHIVOS}?q={}&spaces=drive&fields=files(id)&pageSize=1",
        codificar(&consulta_carpeta(NOMBRE_CARPETA))
    );
    let auth = autorizacion(acceso);
    let r =
        comprobar(enviar("GET", &url, &[("Authorization", &auth)], &[]).map_err(ErrorNube::Red)?)?;
    if let Some(id) = json::texto(&r.texto(), "id") {
        return Ok(id);
    }
    let cuerpo = format!(
        r#"{{"name":"{}","mimeType":"{TIPO_CARPETA}"}}"#,
        json::escapar(NOMBRE_CARPETA)
    );
    let r = comprobar(
        enviar(
            "POST",
            &format!("{URL_ARCHIVOS}?fields=id"),
            &[
                ("Authorization", &auth),
                ("Content-Type", "application/json; charset=UTF-8"),
            ],
            cuerpo.as_bytes(),
        )
        .map_err(ErrorNube::Red)?,
    )?;
    json::texto(&r.texto(), "id")
        .ok_or_else(|| ErrorNube::Red("Drive no devolvió el ID de la carpeta".into()))
}

/// Cuerpo `multipart/related`: metadatos JSON + contenido del archivo.
pub fn cuerpo_multipart(nombre: &str, carpeta: &str, tipo: &str, datos: &[u8]) -> Vec<u8> {
    let metadatos = format!(
        r#"{{"name":"{}","parents":["{}"]}}"#,
        json::escapar(nombre),
        json::escapar(carpeta)
    );
    let mut cuerpo = format!(
        "--{LIMITE}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{metadatos}\r\n--{LIMITE}\r\nContent-Type: {tipo}\r\n\r\n"
    )
    .into_bytes();
    cuerpo.extend_from_slice(datos);
    cuerpo.extend_from_slice(format!("\r\n--{LIMITE}--\r\n").as_bytes());
    cuerpo
}

/// Sube un archivo a la carpeta indicada. Devuelve el ID del archivo en Drive.
pub fn subir(
    acceso: &str,
    carpeta: &str,
    nombre: &str,
    tipo: &str,
    datos: &[u8],
) -> Result<String, ErrorNube> {
    let tipo_cuerpo = format!("multipart/related; boundary={LIMITE}");
    let r = comprobar(
        enviar(
            "POST",
            URL_SUBIDA,
            &[
                ("Authorization", &autorizacion(acceso)),
                ("Content-Type", &tipo_cuerpo),
            ],
            &cuerpo_multipart(nombre, carpeta, tipo, datos),
        )
        .map_err(ErrorNube::Red)?,
    )?;
    Ok(json::texto(&r.texto(), "id").unwrap_or_default())
}

/// Permite ver el archivo a cualquiera que tenga el enlace (solo lectura).
pub fn compartir_publico(acceso: &str, id: &str) -> Result<(), ErrorNube> {
    comprobar(
        enviar(
            "POST",
            &format!("{URL_ARCHIVOS}/{}/permissions?fields=id", codificar(id)),
            &[
                ("Authorization", &autorizacion(acceso)),
                ("Content-Type", "application/json; charset=UTF-8"),
            ],
            br#"{"role":"reader","type":"anyone"}"#,
        )
        .map_err(ErrorNube::Red)?,
    )?;
    Ok(())
}

/// Enlace para ver un archivo de Drive en el navegador.
pub fn enlace(id: &str) -> String {
    format!("https://drive.google.com/file/d/{id}/view?usp=sharing")
}

/// Correo de la cuenta conectada (para mostrarlo en el menú).
pub fn correo(acceso: &str) -> Result<String, ErrorNube> {
    let r = comprobar(
        enviar(
            "GET",
            URL_CUENTA,
            &[("Authorization", &autorizacion(acceso))],
            &[],
        )
        .map_err(ErrorNube::Red)?,
    )?;
    Ok(json::texto(&r.texto(), "emailAddress").unwrap_or_else(|| "tu cuenta de Google".into()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn consulta_escapa_comillas() {
        assert_eq!(
            consulta_carpeta("Capturas O'Brien"),
            "mimeType='application/vnd.google-apps.folder' and name='Capturas O\\'Brien' and trashed=false"
        );
    }

    #[test]
    fn multipart_con_metadatos_y_datos() {
        let c = cuerpo_multipart(
            "Captura \"1\".png",
            "CARPETA1",
            "image/png",
            &[0x89, b'P', b'N', b'G'],
        );
        let t = String::from_utf8_lossy(&c);
        assert!(t.starts_with(&format!("--{LIMITE}\r\nContent-Type: application/json")));
        assert!(t.contains(r#"{"name":"Captura \"1\".png","parents":["CARPETA1"]}"#));
        assert!(t.contains("Content-Type: image/png\r\n\r\n"));
        assert!(c.windows(4).any(|w| w == [0x89, b'P', b'N', b'G']));
        assert!(t.ends_with(&format!("\r\n--{LIMITE}--\r\n")));
    }

    #[test]
    fn enlace_para_ver() {
        assert_eq!(
            enlace("1AbC"),
            "https://drive.google.com/file/d/1AbC/view?usp=sharing"
        );
    }

    #[test]
    fn codigos_de_estado() {
        let r = |e: u16| Respuesta {
            estado: e,
            cuerpo: b"{}".to_vec(),
        };
        assert!(comprobar(r(200)).is_ok());
        assert!(matches!(comprobar(r(401)), Err(ErrorNube::TokenCaducado)));
        assert!(matches!(comprobar(r(404)), Err(ErrorNube::NoEncontrado)));
        assert!(matches!(comprobar(r(503)), Err(ErrorNube::Red(_))));
    }
}
