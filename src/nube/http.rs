//! Cliente HTTPS mínimo sobre WinHTTP (el de Windows): TLS y proxy del sistema sin dependencias.

use std::ffi::c_void;

use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts,
};
use windows::core::PCWSTR;

use crate::win::texto::Ancho;

const WINHTTP_QUERY_STATUS_CODE: u32 = 19;
const WINHTTP_QUERY_FLAG_NUMBER: u32 = 0x2000_0000;

pub struct Respuesta {
    pub estado: u16,
    pub cuerpo: Vec<u8>,
}

impl Respuesta {
    pub fn texto(&self) -> String {
        String::from_utf8_lossy(&self.cuerpo).into_owned()
    }

    pub fn correcta(&self) -> bool {
        (200..300).contains(&self.estado)
    }
}

/// Cierra el identificador de WinHTTP al salir del ámbito.
struct Asa(*mut c_void);

impl Drop for Asa {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn asa(p: *mut c_void, que: &str) -> Result<Asa, String> {
    if p.is_null() {
        Err(format!("{que}: {}", windows::core::Error::from_thread()))
    } else {
        Ok(Asa(p))
    }
}

/// Separa `https://host/ruta?consulta` en (host, ruta con consulta).
pub fn separar_url(url: &str) -> Result<(&str, &str), String> {
    let resto = url
        .strip_prefix("https://")
        .ok_or_else(|| format!("Solo se admite HTTPS: {url}"))?;
    Ok(match resto.find('/') {
        Some(i) => (&resto[..i], &resto[i..]),
        None => (resto, "/"),
    })
}

/// Envía una petición HTTPS y devuelve el estado y el cuerpo, sea cual sea el código.
/// Solo falla si no hay conexión (sin red, DNS, TLS, tiempo agotado…).
pub fn enviar(
    metodo: &str,
    url: &str,
    cabeceras: &[(&str, &str)],
    cuerpo: &[u8],
) -> Result<Respuesta, String> {
    let (host, ruta) = separar_url(url)?;
    let agente = Ancho::nuevo(concat!("Encuadre/", env!("CARGO_PKG_VERSION")));
    let host_w = Ancho::nuevo(host);
    let metodo_w = Ancho::nuevo(metodo);
    let ruta_w = Ancho::nuevo(ruta);
    let mut lineas = String::new();
    for (k, v) in cabeceras {
        lineas.push_str(&format!("{k}: {v}\r\n"));
    }
    let mut cabeceras_w = Ancho::nuevo(&lineas);

    unsafe {
        let sesion = asa(
            WinHttpOpen(
                agente.pcwstr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ),
            "WinHttpOpen",
        )?;
        WinHttpSetTimeouts(sesion.0, 15_000, 15_000, 60_000, 60_000).map_err(|e| e.to_string())?;
        let conexion = asa(
            WinHttpConnect(sesion.0, host_w.pcwstr(), 443, 0),
            "WinHttpConnect",
        )?;
        let peticion = asa(
            WinHttpOpenRequest(
                conexion.0,
                metodo_w.pcwstr(),
                ruta_w.pcwstr(),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                WINHTTP_FLAG_SECURE,
            ),
            "WinHttpOpenRequest",
        )?;
        let cab = if lineas.is_empty() {
            None
        } else {
            Some(&*cabeceras_w.sin_nulo())
        };
        let datos = if cuerpo.is_empty() {
            None
        } else {
            Some(cuerpo.as_ptr() as *const c_void)
        };
        WinHttpSendRequest(
            peticion.0,
            cab,
            datos,
            cuerpo.len() as u32,
            cuerpo.len() as u32,
            0,
        )
        .map_err(|e| format!("No se pudo conectar con {host}: {e}"))?;
        WinHttpReceiveResponse(peticion.0, std::ptr::null_mut())
            .map_err(|e| format!("Sin respuesta de {host}: {e}"))?;

        let mut estado = 0u32;
        let mut tamano = 4u32;
        WinHttpQueryHeaders(
            peticion.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut estado as *mut u32 as *mut c_void),
            &mut tamano,
            std::ptr::null_mut(),
        )
        .map_err(|e| e.to_string())?;

        let mut respuesta = Vec::new();
        let mut bufer = vec![0u8; 64 * 1024];
        loop {
            let mut leidos = 0u32;
            WinHttpReadData(
                peticion.0,
                bufer.as_mut_ptr() as *mut c_void,
                bufer.len() as u32,
                &mut leidos,
            )
            .map_err(|e| format!("Error leyendo la respuesta de {host}: {e}"))?;
            if leidos == 0 {
                break;
            }
            respuesta.extend_from_slice(&bufer[..leidos as usize]);
        }
        Ok(Respuesta {
            estado: estado as u16,
            cuerpo: respuesta,
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn separar_url() {
        assert_eq!(
            super::separar_url("https://oauth2.googleapis.com/token").unwrap(),
            ("oauth2.googleapis.com", "/token")
        );
        assert_eq!(
            super::separar_url("https://a.b/c?d=e").unwrap(),
            ("a.b", "/c?d=e")
        );
        assert_eq!(super::separar_url("https://a.b").unwrap(), ("a.b", "/"));
        assert!(super::separar_url("http://a.b/").is_err());
    }

    /// Comprueba WinHTTP contra el Google real: un cliente inexistente devuelve 401 invalid_client.
    /// Necesita internet: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn google_real_rechaza_un_cliente_falso() {
        let cuerpo = "grant_type=refresh_token&refresh_token=x&client_id=falso.apps.googleusercontent.com&client_secret=x";
        let r = enviar(
            "POST",
            "https://oauth2.googleapis.com/token",
            &[("Content-Type", "application/x-www-form-urlencoded")],
            cuerpo.as_bytes(),
        )
        .unwrap();
        assert_eq!(r.estado, 401);
        assert_eq!(
            crate::nube::json::texto(&r.texto(), "error").as_deref(),
            Some("invalid_client")
        );
    }
}
