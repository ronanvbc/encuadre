//! Copia automática de las capturas en Google Drive.
//!
//! El usuario solo pulsa «Iniciar sesión con Google». A partir de ahí, cada captura se escribe
//! primero en una cola en disco y un hilo la sube; si falla (sin internet), se reintenta más tarde.

pub mod codificacion;
pub mod cripto;
pub mod drive;
pub mod http;
pub mod json;
pub mod oauth;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Instant;

use crate::rutas;

#[derive(Debug)]
pub enum ErrorNube {
    /// Hay que volver a iniciar sesión (permiso revocado o caducado).
    Autorizacion(String),
    /// Sin conexión o error del servidor: se reintentará.
    Red(String),
    TokenCaducado,
    NoEncontrado,
    /// El usuario canceló o no respondió en el navegador.
    Cancelado,
    /// Esta compilación no tiene cliente OAuth de Google.
    SinCliente,
    SinCuenta,
}

impl std::fmt::Display for ErrorNube {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorNube::Autorizacion(e) => write!(f, "Google pide volver a iniciar sesión ({e})"),
            ErrorNube::Red(e) => write!(f, "{e}"),
            ErrorNube::TokenCaducado => write!(f, "El acceso a Google caducó"),
            ErrorNube::NoEncontrado => write!(f, "No se encontró la carpeta en Google Drive"),
            ErrorNube::Cancelado => write!(f, "Inicio de sesión cancelado"),
            ErrorNube::SinCliente => write!(
                f,
                "Esta copia de Encuadre no tiene configurado el acceso a Google"
            ),
            ErrorNube::SinCuenta => write!(f, "No has iniciado sesión con Google"),
        }
    }
}

/// Avisos que los hilos de la nube envían a la interfaz.
#[derive(Debug)]
pub enum Aviso {
    Sesion(Result<String, ErrorNube>),
    Subidas {
        subidas: usize,
        pendientes: usize,
        error: Option<ErrorNube>,
    },
    /// Resultado de «compartir enlace»: el enlace o el error.
    Enlace(Result<String, ErrorNube>),
}

/// Función que entrega un aviso al hilo de la interfaz (la fija la aplicación).
pub type Avisador = fn(Aviso);

// ---------- Cuenta conectada ----------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cuenta {
    pub refresco: String,
    pub correo: String,
    pub carpeta: Option<String>,
}

impl Cuenta {
    pub fn serializar(&self) -> String {
        format!(
            "v1\n{}\n{}\n{}",
            self.refresco,
            self.correo,
            self.carpeta.as_deref().unwrap_or("")
        )
    }

    pub fn deserializar(texto: &str) -> Option<Cuenta> {
        let mut l = texto.split('\n');
        if l.next()? != "v1" {
            return None;
        }
        let refresco = l.next()?.to_string();
        let correo = l.next()?.to_string();
        let carpeta = l.next().filter(|c| !c.is_empty()).map(str::to_string);
        (!refresco.is_empty()).then_some(Cuenta {
            refresco,
            correo,
            carpeta,
        })
    }
}

static CUENTA: Mutex<Option<Cuenta>> = Mutex::new(None);
static ACCESO: Mutex<Option<(String, Instant)>> = Mutex::new(None);
static EN_SESION: AtomicBool = AtomicBool::new(false);
static SUBIENDO: AtomicBool = AtomicBool::new(false);

fn archivo_cuenta() -> PathBuf {
    rutas::datos().join("google.dat")
}

fn guardar_cuenta(c: &Cuenta) {
    match cripto::proteger(c.serializar().as_bytes()) {
        Ok(cifrado) => {
            if let Err(e) = std::fs::write(archivo_cuenta(), cifrado) {
                rutas::error(&format!("No se pudo guardar la cuenta de Google: {e}"));
            }
        }
        Err(e) => rutas::error(&format!("No se pudo cifrar la cuenta de Google: {e}")),
    }
}

/// Carga la cuenta guardada (cifrada con DPAPI) al arrancar.
pub fn cargar() {
    let Ok(cifrado) = std::fs::read(archivo_cuenta()) else {
        return;
    };
    match cripto::desproteger(&cifrado)
        .ok()
        .and_then(|d| Cuenta::deserializar(&String::from_utf8_lossy(&d)))
    {
        Some(c) => *CUENTA.lock().unwrap() = Some(c),
        None => rutas::error(
            "El archivo de la cuenta de Google no se pudo leer; hay que volver a iniciar sesión",
        ),
    }
}

/// Correo de la cuenta conectada, si hay.
pub fn conectada() -> Option<String> {
    CUENTA.lock().unwrap().as_ref().map(|c| c.correo.clone())
}

pub fn iniciando_sesion() -> bool {
    EN_SESION.load(Ordering::SeqCst)
}

/// Olvida la cuenta en este PC y revoca el permiso en Google.
pub fn cerrar_sesion() {
    let cuenta = CUENTA.lock().unwrap().take();
    *ACCESO.lock().unwrap() = None;
    let _ = std::fs::remove_file(archivo_cuenta());
    if let Some(c) = cuenta {
        rutas::info("Sesión de Google cerrada");
        std::thread::spawn(move || oauth::revocar(&c.refresco));
    }
}

fn token_acceso(c: oauth::Cliente) -> Result<String, ErrorNube> {
    if let Some((t, caduca)) = ACCESO.lock().unwrap().as_ref()
        && Instant::now() < *caduca
    {
        return Ok(t.clone());
    }
    let refresco = CUENTA
        .lock()
        .unwrap()
        .as_ref()
        .map(|c| c.refresco.clone())
        .ok_or(ErrorNube::SinCuenta)?;
    let tokens = oauth::refrescar(c, &refresco)?;
    if let Some(nuevo) = tokens.refresco.filter(|r| *r != refresco)
        && let Some(cuenta) = CUENTA.lock().unwrap().as_mut()
    {
        cuenta.refresco = nuevo;
        guardar_cuenta(cuenta);
    }
    *ACCESO.lock().unwrap() = Some((tokens.acceso.clone(), tokens.caduca));
    Ok(tokens.acceso)
}

fn carpeta(acceso: &str) -> Result<String, ErrorNube> {
    if let Some(id) = CUENTA
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|c| c.carpeta.clone())
    {
        return Ok(id);
    }
    let id = drive::buscar_o_crear_carpeta(acceso)?;
    if let Some(cuenta) = CUENTA.lock().unwrap().as_mut() {
        cuenta.carpeta = Some(id.clone());
        guardar_cuenta(cuenta);
    }
    Ok(id)
}

/// Sube una captura; si el token caducó o la carpeta se borró en Drive, lo arregla y reintenta una vez.
fn subir_a_drive(c: oauth::Cliente, nombre: &str, datos: &[u8]) -> Result<String, ErrorNube> {
    let mut intento = 0;
    loop {
        let acceso = token_acceso(c)?;
        let id_carpeta = carpeta(&acceso)?;
        match drive::subir(&acceso, &id_carpeta, nombre, "image/png", datos) {
            Ok(id) => return Ok(id),
            Err(ErrorNube::TokenCaducado) if intento == 0 => *ACCESO.lock().unwrap() = None,
            Err(ErrorNube::NoEncontrado) if intento == 0 => {
                if let Some(cuenta) = CUENTA.lock().unwrap().as_mut() {
                    cuenta.carpeta = None;
                }
            }
            Err(e) => return Err(e),
        }
        intento += 1;
    }
}

// ---------- Inicio de sesión ----------

fn abrir_navegador(url: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let url = crate::win::texto::Ancho::nuevo(url);
    let abrir = crate::win::texto::Ancho::nuevo("open");
    unsafe {
        ShellExecuteW(
            None,
            abrir.pcwstr(),
            url.pcwstr(),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

/// Abre el navegador para que el usuario elija su cuenta y acepte. No bloquea.
/// Devuelve un error inmediato si ya hay un inicio de sesión en curso o falta el cliente.
pub fn iniciar_sesion(avisar: Avisador) -> Result<(), ErrorNube> {
    let cliente = oauth::cliente().ok_or(ErrorNube::SinCliente)?;
    if EN_SESION.swap(true, Ordering::SeqCst) {
        return Ok(()); // ya en curso: el navegador está abierto
    }
    std::thread::spawn(move || {
        let resultado = (|| {
            let tokens = oauth::iniciar_sesion(cliente, abrir_navegador)?;
            let refresco = tokens.refresco.clone().ok_or_else(|| {
                ErrorNube::Autorizacion("Google no devolvió un permiso permanente".into())
            })?;
            let correo = drive::correo(&tokens.acceso)?;
            let cuenta = Cuenta {
                refresco,
                correo: correo.clone(),
                carpeta: None,
            };
            guardar_cuenta(&cuenta);
            *CUENTA.lock().unwrap() = Some(cuenta);
            *ACCESO.lock().unwrap() = Some((tokens.acceso, tokens.caduca));
            Ok(correo)
        })();
        EN_SESION.store(false, Ordering::SeqCst);
        match &resultado {
            Ok(correo) => rutas::info(&format!("Sesión de Google iniciada: {correo}")),
            Err(e) => rutas::error(&format!("Inicio de sesión con Google: {e}")),
        }
        let correcto = resultado.is_ok();
        avisar(Aviso::Sesion(resultado));
        if correcto {
            procesar(avisar);
        }
    });
    Ok(())
}

// ---------- Cola de capturas pendientes ----------

static CONTADOR: AtomicU32 = AtomicU32::new(0);

/// Guarda la captura en la cola: «<marca>__<nombre>». El nombre final se conserva para Drive.
pub fn encolar_en(carpeta: &Path, datos: &[u8], nombre: &str) -> std::io::Result<PathBuf> {
    let marca = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let n = CONTADOR.fetch_add(1, Ordering::SeqCst) % 10_000;
    let ruta = carpeta.join(format!("{marca:013}-{n:04}__{nombre}"));
    std::fs::write(&ruta, datos)?;
    Ok(ruta)
}

pub fn pendientes_en(carpeta: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(carpeta)
        .map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.is_file())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Sube los pendientes en orden; borra cada uno cuando se confirma. Se detiene en el primer error.
pub fn subir_pendientes(
    carpeta: &Path,
    mut subir: impl FnMut(&str, &[u8]) -> Result<(), ErrorNube>,
) -> (usize, Option<ErrorNube>) {
    let mut subidas = 0;
    for ruta in pendientes_en(carpeta) {
        let archivo = ruta
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let nombre = archivo
            .split_once("__")
            .map(|(_, n)| n)
            .unwrap_or(&archivo)
            .to_string();
        let Ok(datos) = std::fs::read(&ruta) else {
            continue;
        };
        match subir(&nombre, &datos) {
            Ok(()) => {
                let _ = std::fs::remove_file(&ruta);
                subidas += 1;
            }
            Err(e) => return (subidas, Some(e)),
        }
    }
    (subidas, None)
}

/// Añade una captura a la cola de Drive (si hay sesión) y lanza la subida en segundo plano.
pub fn guardar_en_drive(png: &[u8], nombre: &str, avisar: Avisador) {
    if conectada().is_none() {
        return;
    }
    if let Err(e) = encolar_en(&rutas::pendientes(), png, nombre) {
        rutas::error(&format!(
            "No se pudo poner la captura en la cola de Drive: {e}"
        ));
        return;
    }
    procesar(avisar);
}

/// Sube la captura a Drive, la hace visible para quien tenga el enlace y avisa con el enlace.
/// No bloquea. Sin sesión o sin cliente, avisa del error al momento.
pub fn compartir(png: Vec<u8>, nombre: String, avisar: Avisador) {
    let Some(cliente) = oauth::cliente() else {
        avisar(Aviso::Enlace(Err(ErrorNube::SinCliente)));
        return;
    };
    if conectada().is_none() {
        avisar(Aviso::Enlace(Err(ErrorNube::SinCuenta)));
        return;
    }
    std::thread::spawn(move || {
        let resultado = subir_a_drive(cliente, &nombre, &png).and_then(|id| {
            let acceso = token_acceso(cliente)?;
            drive::compartir_publico(&acceso, &id)?;
            Ok(drive::enlace(&id))
        });
        match &resultado {
            Ok(e) => rutas::info(&format!("Captura compartida: {e}")),
            Err(e) => rutas::error(&format!("No se pudo compartir: {e}")),
        }
        avisar(Aviso::Enlace(resultado));
    });
}

/// ¿Este ejecutable trae el registro de Google? Sin él no se muestra nada de Drive.
pub fn disponible() -> bool {
    oauth::cliente().is_some()
}

pub fn hay_pendientes() -> bool {
    !pendientes_en(&rutas::pendientes()).is_empty()
}

/// Sube la cola en un hilo (uno a la vez).
pub fn procesar(avisar: Avisador) {
    let Some(cliente) = oauth::cliente() else {
        return;
    };
    if conectada().is_none() || SUBIENDO.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let carpeta = rutas::pendientes();
        let (subidas, error) = subir_pendientes(&carpeta, |nombre, datos| {
            subir_a_drive(cliente, nombre, datos).map(|_| ())
        });
        SUBIENDO.store(false, Ordering::SeqCst);
        let pendientes = pendientes_en(&carpeta).len();
        if subidas > 0 {
            rutas::info(&format!("Google Drive: {subidas} captura(s) subida(s)"));
        }
        if let Some(e) = &error {
            rutas::error(&format!("Google Drive: {e} ({pendientes} pendiente(s))"));
        }
        avisar(Aviso::Subidas {
            subidas,
            pendientes,
            error,
        });
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta_temporal(nombre: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("encuadre-rs-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        std::fs::create_dir_all(&c).unwrap();
        c
    }

    #[test]
    fn cuenta_ida_y_vuelta() {
        let c = Cuenta {
            refresco: "1//0g".into(),
            correo: "yo@example.com".into(),
            carpeta: Some("ID".into()),
        };
        assert_eq!(Cuenta::deserializar(&c.serializar()), Some(c.clone()));
        let sin = Cuenta { carpeta: None, ..c };
        assert_eq!(Cuenta::deserializar(&sin.serializar()), Some(sin));
        assert_eq!(Cuenta::deserializar("v0\nx\ny\n"), None);
        assert_eq!(Cuenta::deserializar("v1\n\ncorreo\n"), None);
    }

    #[test]
    fn la_cola_sube_en_orden_conserva_el_nombre_y_borra() {
        let c = carpeta_temporal("cola");
        encolar_en(&c, b"uno", "Captura.png").unwrap();
        encolar_en(&c, b"dos", "Captura.png").unwrap(); // mismo nombre: no se pisa
        assert_eq!(pendientes_en(&c).len(), 2);
        let mut vistos = Vec::new();
        let (n, error) = subir_pendientes(&c, |nombre, datos| {
            vistos.push((nombre.to_string(), datos.to_vec()));
            Ok(())
        });
        assert_eq!((n, error.is_none()), (2, true));
        assert_eq!(
            vistos,
            vec![
                ("Captura.png".into(), b"uno".to_vec()),
                ("Captura.png".into(), b"dos".to_vec())
            ]
        );
        assert!(pendientes_en(&c).is_empty());
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn si_falla_la_captura_queda_pendiente() {
        let c = carpeta_temporal("fallo");
        encolar_en(&c, b"uno", "a.png").unwrap();
        encolar_en(&c, b"dos", "b.png").unwrap();
        let mut llamadas = 0;
        let (n, error) = subir_pendientes(&c, |_, _| {
            llamadas += 1;
            Err(ErrorNube::Red("sin internet".into()))
        });
        assert_eq!((n, llamadas), (0, 1), "se detiene en el primer error");
        assert!(matches!(error, Some(ErrorNube::Red(_))));
        assert_eq!(pendientes_en(&c).len(), 2);
        std::fs::remove_dir_all(&c).unwrap();
    }

    #[test]
    fn sin_cuenta_no_se_encola_nada() {
        assert!(conectada().is_none());
        fn nada(_: Aviso) {}
        guardar_en_drive(b"x", "a.png", nada);
        assert!(!hay_pendientes());
    }
}
