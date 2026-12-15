//! Inicio de sesión con Google para apps de escritorio (RFC 8252): navegador del sistema,
//! redirección a 127.0.0.1 en un puerto libre y PKCE. Encuadre nunca ve la contraseña.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use super::codificacion::{base64url, codificar, formulario, parsear_consulta, valor};
use super::http::{Respuesta, enviar};
use super::{ErrorNube, json};

pub const URL_AUTORIZACION: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const URL_TOKEN: &str = "https://oauth2.googleapis.com/token";
pub const URL_REVOCACION: &str = "https://oauth2.googleapis.com/revoke";
/// Solo los archivos que crea Encuadre: no puede ver el resto del Drive.
pub const ALCANCE: &str = "https://www.googleapis.com/auth/drive.file";

/// Cliente OAuth de Encuadre. Lo registra una sola vez quien compila la aplicación
/// (ver docs/GOOGLE-DRIVE.md); se incorpora al ejecutable, así que el usuario solo inicia sesión.
/// En aplicaciones de escritorio Google no considera secreto el «client_secret».
#[derive(Clone, Copy, Debug)]
pub struct Cliente {
    pub id: &'static str,
    pub secreto: &'static str,
}

pub fn cliente() -> Option<Cliente> {
    match (
        option_env!("ENCUADRE_GOOGLE_ID"),
        option_env!("ENCUADRE_GOOGLE_SECRETO"),
    ) {
        (Some(id), Some(secreto)) if !id.is_empty() => Some(Cliente { id, secreto }),
        _ => None,
    }
}

#[derive(Clone, Debug)]
pub struct Tokens {
    pub acceso: String,
    pub caduca: Instant,
    pub refresco: Option<String>,
}

/// Verificador PKCE: 32 bytes aleatorios en base64url (43 caracteres).
pub fn nuevo_verificador() -> String {
    base64url(&super::cripto::aleatorio(32))
}

/// Desafío PKCE S256: base64url(SHA-256(verificador)).
pub fn desafio(verificador: &str) -> String {
    base64url(&super::cripto::sha256(verificador.as_bytes()))
}

pub fn url_consentimiento(
    cliente_id: &str,
    redireccion: &str,
    desafio: &str,
    estado: &str,
) -> String {
    format!(
        "{URL_AUTORIZACION}?client_id={}&redirect_uri={}&response_type=code&scope={}&code_challenge={}\
         &code_challenge_method=S256&state={}&access_type=offline&prompt=consent",
        codificar(cliente_id),
        codificar(redireccion),
        codificar(ALCANCE),
        codificar(desafio),
        codificar(estado)
    )
}

/// Interpreta la respuesta del punto de tokens de Google.
pub fn interpretar_token(r: &Respuesta) -> Result<Tokens, ErrorNube> {
    let texto = r.texto();
    if r.correcta() {
        let acceso = json::texto(&texto, "access_token")
            .ok_or_else(|| ErrorNube::Red("Respuesta de Google sin access_token".into()))?;
        let segundos = json::numero(&texto, "expires_in").unwrap_or(3600).max(60) as u64;
        return Ok(Tokens {
            acceso,
            // Margen de un minuto para no usar un token a punto de caducar.
            caduca: Instant::now() + Duration::from_secs(segundos - 30),
            refresco: json::texto(&texto, "refresh_token"),
        });
    }
    let error = json::texto(&texto, "error").unwrap_or_default();
    match error.as_str() {
        // Permiso revocado, caducado (7 días en apps en modo «Prueba») o cliente borrado.
        "invalid_grant" | "invalid_client" | "unauthorized_client" => {
            Err(ErrorNube::Autorizacion(error))
        }
        _ => Err(ErrorNube::Red(format!(
            "Google respondió {}: {}",
            r.estado,
            texto.trim()
        ))),
    }
}

fn pedir_token(pares: &[(&str, &str)]) -> Result<Tokens, ErrorNube> {
    let r = enviar(
        "POST",
        URL_TOKEN,
        &[("Content-Type", "application/x-www-form-urlencoded")],
        formulario(pares).as_bytes(),
    )
    .map_err(ErrorNube::Red)?;
    interpretar_token(&r)
}

pub fn canjear(
    c: Cliente,
    codigo: &str,
    verificador: &str,
    redireccion: &str,
) -> Result<Tokens, ErrorNube> {
    pedir_token(&[
        ("grant_type", "authorization_code"),
        ("code", codigo),
        ("code_verifier", verificador),
        ("client_id", c.id),
        ("client_secret", c.secreto),
        ("redirect_uri", redireccion),
    ])
}

pub fn refrescar(c: Cliente, refresco: &str) -> Result<Tokens, ErrorNube> {
    pedir_token(&[
        ("grant_type", "refresh_token"),
        ("refresh_token", refresco),
        ("client_id", c.id),
        ("client_secret", c.secreto),
    ])
}

/// Revoca el permiso en Google (al cerrar sesión). Los errores se ignoran.
pub fn revocar(token: &str) {
    let _ = enviar(
        "POST",
        URL_REVOCACION,
        &[("Content-Type", "application/x-www-form-urlencoded")],
        formulario(&[("token", token)]).as_bytes(),
    );
}

const PAGINA_OK: &str = "<!doctype html><meta charset=utf-8><title>Encuadre</title>\
<body style=\"font-family:Segoe UI,sans-serif;text-align:center;padding-top:15vh\">\
<h2>&#10004; Encuadre ya est&aacute; conectado a tu Google Drive</h2><p>Puedes cerrar esta pesta&ntilde;a.</p>";
const PAGINA_ERROR: &str = "<!doctype html><meta charset=utf-8><title>Encuadre</title>\
<body style=\"font-family:Segoe UI,sans-serif;text-align:center;padding-top:15vh\">\
<h2>No se pudo conectar Encuadre</h2><p>Vuelve a intentarlo desde el icono de Encuadre.</p>";

/// Servidor HTTP mínimo en 127.0.0.1 que recibe la redirección de Google con el código.
pub struct Receptor {
    escucha: TcpListener,
    pub puerto: u16,
}

impl Receptor {
    pub fn nuevo() -> std::io::Result<Self> {
        let escucha = TcpListener::bind("127.0.0.1:0")?;
        escucha.set_nonblocking(true)?;
        let puerto = escucha.local_addr()?.port();
        Ok(Self { escucha, puerto })
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/", self.puerto)
    }

    /// Espera la redirección (como mucho `limite`) y devuelve el código de autorización.
    pub fn esperar_codigo(&self, estado: &str, limite: Duration) -> Result<String, ErrorNube> {
        let fin = Instant::now() + limite;
        while Instant::now() < fin {
            match self.escucha.accept() {
                Ok((conexion, _)) => {
                    if let Some(resultado) = atender(conexion, estado) {
                        return resultado;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100))
                }
                Err(e) => return Err(ErrorNube::Red(e.to_string())),
            }
        }
        Err(ErrorNube::Cancelado)
    }
}

/// Atiende una conexión. `None` si no era la redirección (favicon, conexión vacía…).
fn atender(mut conexion: TcpStream, estado: &str) -> Option<Result<String, ErrorNube>> {
    let _ = conexion.set_nonblocking(false);
    let _ = conexion.set_read_timeout(Some(Duration::from_secs(5)));
    // Leer la petición completa antes de responder: si quedan datos sin leer, Windows
    // cierra con RST y el navegador muestra una página en blanco.
    let mut peticion = Vec::new();
    let mut bufer = [0u8; 2048];
    while !peticion.windows(4).any(|w| w == b"\r\n\r\n") && peticion.len() < 16 * 1024 {
        match conexion.read(&mut bufer) {
            Ok(0) | Err(_) => break,
            Ok(n) => peticion.extend_from_slice(&bufer[..n]),
        }
    }
    let texto = String::from_utf8_lossy(&peticion);
    let ruta = texto.lines().next()?.split_whitespace().nth(1)?.to_string();
    let responder = |mut c: &TcpStream, codigo: &str, html: &str| {
        let _ = write!(
            c,
            "HTTP/1.1 {codigo}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
            html.len()
        );
        let _ = c.flush();
    };

    let consulta = match ruta.strip_prefix("/?") {
        Some(c) => c,
        None if ruta == "/" => "",
        None => {
            responder(&conexion, "404 Not Found", "");
            return None;
        }
    };
    let pares = parsear_consulta(consulta);
    if valor(&pares, "state") != Some(estado) {
        responder(&conexion, "400 Bad Request", PAGINA_ERROR);
        return Some(Err(ErrorNube::Autorizacion(
            "respuesta con un estado distinto".into(),
        )));
    }
    if let Some(error) = valor(&pares, "error") {
        responder(&conexion, "200 OK", PAGINA_ERROR);
        return Some(Err(if error == "access_denied" {
            ErrorNube::Cancelado
        } else {
            ErrorNube::Autorizacion(error.to_string())
        }));
    }
    match valor(&pares, "code") {
        Some(codigo) if !codigo.is_empty() => {
            responder(&conexion, "200 OK", PAGINA_OK);
            Some(Ok(codigo.to_string()))
        }
        _ => {
            responder(&conexion, "400 Bad Request", PAGINA_ERROR);
            None
        }
    }
}

/// Flujo completo: abre el navegador, espera el permiso (hasta 5 minutos) y canjea el código.
pub fn iniciar_sesion(c: Cliente, abrir_navegador: impl FnOnce(&str)) -> Result<Tokens, ErrorNube> {
    let receptor = Receptor::nuevo().map_err(|e| ErrorNube::Red(e.to_string()))?;
    let verificador = nuevo_verificador();
    let estado = base64url(&super::cripto::aleatorio(16));
    let redireccion = receptor.url();
    abrir_navegador(&url_consentimiento(
        c.id,
        &redireccion,
        &desafio(&verificador),
        &estado,
    ));
    let codigo = receptor.esperar_codigo(&estado, Duration::from_secs(300))?;
    canjear(c, &codigo, &verificador, &redireccion)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn desafio_pkce_del_rfc_7636() {
        assert_eq!(
            desafio("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn verificador_aleatorio_y_valido() {
        let v = nuevo_verificador();
        assert_eq!(v.len(), 43);
        assert!(
            v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        );
        assert_ne!(v, nuevo_verificador());
    }

    #[test]
    fn url_pide_drive_file_offline_y_pkce() {
        let url = url_consentimiento("id.apps", "http://127.0.0.1:5000/", "desafio", "est");
        let pares = parsear_consulta(url.split_once('?').unwrap().1);
        assert_eq!(valor(&pares, "scope"), Some(ALCANCE));
        assert_eq!(valor(&pares, "access_type"), Some("offline"));
        assert_eq!(valor(&pares, "code_challenge_method"), Some("S256"));
        assert_eq!(
            valor(&pares, "redirect_uri"),
            Some("http://127.0.0.1:5000/")
        );
        assert_eq!(valor(&pares, "state"), Some("est"));
    }

    fn respuesta(estado: u16, cuerpo: &str) -> Respuesta {
        Respuesta {
            estado,
            cuerpo: cuerpo.as_bytes().to_vec(),
        }
    }

    #[test]
    fn token_correcto() {
        let t = interpretar_token(&respuesta(
            200,
            r#"{"access_token":"A1","expires_in":3599,"refresh_token":"R1"}"#,
        ))
        .unwrap();
        assert_eq!(t.acceso, "A1");
        assert_eq!(t.refresco.as_deref(), Some("R1"));
        assert!(t.caduca > Instant::now() + Duration::from_secs(3500));
    }

    #[test]
    fn permiso_revocado_o_cliente_invalido_piden_reconectar() {
        for e in ["invalid_grant", "invalid_client"] {
            let r = interpretar_token(&respuesta(400, &format!(r#"{{"error":"{e}"}}"#)));
            assert!(matches!(r, Err(ErrorNube::Autorizacion(_))), "{e}");
        }
        assert!(matches!(
            interpretar_token(&respuesta(503, "caído")),
            Err(ErrorNube::Red(_))
        ));
    }

    /// Simula el navegador: hace un GET al receptor en otro hilo.
    fn navegar(puerto: u16, ruta: &str) -> std::thread::JoinHandle<String> {
        let ruta = ruta.to_string();
        std::thread::spawn(move || {
            let mut c = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
            write!(c, "GET {ruta} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
            let mut r = String::new();
            let _ = c.read_to_string(&mut r);
            r
        })
    }

    #[test]
    fn receptor_devuelve_el_codigo_y_muestra_la_pagina() {
        let r = Receptor::nuevo().unwrap();
        let nav = navegar(r.puerto, "/?state=xyz&code=4%2F0Abc&scope=drive.file");
        assert_eq!(
            r.esperar_codigo("xyz", Duration::from_secs(10)).unwrap(),
            "4/0Abc"
        );
        let pagina = nav.join().unwrap();
        assert!(pagina.starts_with("HTTP/1.1 200"));
        assert!(pagina.contains("Encuadre ya est"));
    }

    #[test]
    fn receptor_ignora_conexiones_vacias_y_otras_rutas() {
        let r = Receptor::nuevo().unwrap();
        let puerto = r.puerto;
        let hilo = std::thread::spawn(move || {
            let vacia = TcpStream::connect(("127.0.0.1", puerto)).unwrap(); // como las especulativas de Chrome
            drop(vacia);
            let favicon = navegar(puerto, "/favicon.ico").join().unwrap();
            assert!(favicon.starts_with("HTTP/1.1 404"));
            navegar(puerto, "/?state=xyz&code=ok").join().unwrap();
        });
        assert_eq!(
            r.esperar_codigo("xyz", Duration::from_secs(20)).unwrap(),
            "ok"
        );
        hilo.join().unwrap();
    }

    #[test]
    fn receptor_rechaza_un_estado_distinto() {
        let r = Receptor::nuevo().unwrap();
        let nav = navegar(r.puerto, "/?state=otro&code=robado");
        assert!(matches!(
            r.esperar_codigo("esperado", Duration::from_secs(10)),
            Err(ErrorNube::Autorizacion(_))
        ));
        assert!(nav.join().unwrap().starts_with("HTTP/1.1 400"));
    }

    #[test]
    fn si_el_usuario_cancela_se_informa() {
        let r = Receptor::nuevo().unwrap();
        let nav = navegar(r.puerto, "/?error=access_denied&state=xyz");
        assert!(matches!(
            r.esperar_codigo("xyz", Duration::from_secs(10)),
            Err(ErrorNube::Cancelado)
        ));
        nav.join().unwrap();
    }

    #[test]
    fn sin_respuesta_se_agota_el_tiempo() {
        let r = Receptor::nuevo().unwrap();
        assert!(matches!(
            r.esperar_codigo("xyz", Duration::from_millis(300)),
            Err(ErrorNube::Cancelado)
        ));
    }
}
