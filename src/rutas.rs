//! Carpetas de la aplicación, nombres de archivo y registro de diagnóstico.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Carpeta de datos: `%APPDATA%\EncuadreRs` (o la variable ENCUADRE_RS_DATOS, para pruebas).
/// Mientras conviva con la versión en C#, usa una carpeta propia.
pub fn datos() -> PathBuf {
    let ruta = match std::env::var_os("ENCUADRE_RS_DATOS") {
        // Las pruebas nunca escriben en la carpeta real del usuario.
        _ if cfg!(test) => {
            std::env::temp_dir().join(format!("encuadre-rs-pruebas-{}", std::process::id()))
        }
        Some(r) if !r.is_empty() => PathBuf::from(r),
        _ => datos_del_sistema(),
    };
    let _ = std::fs::create_dir_all(&ruta);
    ruta
}

/// Capturas que esperan a subirse a Google Drive.
#[cfg(windows)]
pub fn pendientes() -> PathBuf {
    let ruta = datos().join("pendientes-drive");
    let _ = std::fs::create_dir_all(&ruta);
    ruta
}

#[cfg(windows)]
fn datos_del_sistema() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("EncuadreRs")
}

#[cfg(target_os = "linux")]
fn datos_del_sistema() -> PathBuf {
    match std::env::var_os("XDG_DATA_HOME") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => inicio().join(".local/share"),
    }
    .join("encuadre")
}

#[cfg(target_os = "linux")]
fn inicio() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}

/// Carpeta donde se guardan las capturas: Imágenes/Encuadre.
pub fn capturas() -> PathBuf {
    imagenes().join("Encuadre")
}

#[cfg(windows)]
fn imagenes() -> PathBuf {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        match SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) {
            Ok(p) => {
                let texto = crate::win::texto::desde_puntero(p.0);
                CoTaskMemFree(Some(p.0 as *const _));
                PathBuf::from(texto)
            }
            Err(_) => {
                PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Pictures")
            }
        }
    }
}

/// La carpeta de imágenes de XDG (`~/.config/user-dirs.dirs`, p. ej. «~/Imágenes»), o ~/Pictures.
#[cfg(target_os = "linux")]
fn imagenes() -> PathBuf {
    let config = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(d) if !d.is_empty() => PathBuf::from(d),
        _ => inicio().join(".config"),
    };
    std::fs::read_to_string(config.join("user-dirs.dirs"))
        .ok()
        .and_then(|t| carpeta_xdg(&t, "XDG_PICTURES_DIR", &inicio()))
        .unwrap_or_else(|| inicio().join("Pictures"))
}

/// Lee una línea `CLAVE="$HOME/Carpeta"` de `user-dirs.dirs`.
#[cfg(any(target_os = "linux", test))]
fn carpeta_xdg(texto: &str, clave: &str, inicio: &Path) -> Option<PathBuf> {
    let linea = texto
        .lines()
        .find(|l| l.trim_start().starts_with(&format!("{clave}=")))?;
    let valor = linea.split_once('=')?.1.trim().trim_matches('"');
    let ruta = match valor.strip_prefix("$HOME") {
        Some(resto) => inicio.join(resto.trim_start_matches('/')),
        None => PathBuf::from(valor),
    };
    (ruta != inicio).then_some(ruta)
}

/// Fecha y hora local: (año, mes, día, hora, minuto, segundo).
#[cfg(windows)]
pub fn ahora() -> (u16, u16, u16, u16, u16, u16) {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Fecha y hora local: (año, mes, día, hora, minuto, segundo).
#[cfg(target_os = "linux")]
pub fn ahora() -> (u16, u16, u16, u16, u16, u16) {
    let mut t: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        let segundos = libc::time(std::ptr::null_mut());
        libc::localtime_r(&segundos, &mut t);
    }
    (
        (t.tm_year + 1900) as u16,
        (t.tm_mon + 1) as u16,
        t.tm_mday as u16,
        t.tm_hour as u16,
        t.tm_min as u16,
        t.tm_sec as u16,
    )
}

/// «Captura 2026-12-14 20.15.03.png» (los dos puntos no se permiten en nombres de archivo).
pub fn nombre_captura(fecha: (u16, u16, u16, u16, u16, u16)) -> String {
    let (a, m, d, h, mi, s) = fecha;
    format!("Captura {a:04}-{m:02}-{d:02} {h:02}.{mi:02}.{s:02}.png")
}

/// Ruta que no existe aún: añade « (2)», « (3)»… antes de la extensión si hace falta.
pub fn ruta_libre(carpeta: &Path, nombre: &str) -> PathBuf {
    let ruta = carpeta.join(nombre);
    if !ruta.exists() {
        return ruta;
    }
    let (base, ext) = match nombre.rfind('.') {
        Some(i) => (&nombre[..i], &nombre[i..]),
        None => (nombre, ""),
    };
    (2..)
        .map(|n| carpeta.join(format!("{base} ({n}){ext}")))
        .find(|r| !r.exists())
        .expect("siempre hay un nombre libre")
}

static REGISTRO: Mutex<()> = Mutex::new(());

/// Añade una línea al registro de diagnóstico (`registro.log`, se reinicia al pasar de 1 MB).
pub fn registrar(nivel: &str, mensaje: &str) {
    let _guardia = REGISTRO.lock();
    let ruta = datos().join("registro.log");
    if std::fs::metadata(&ruta)
        .map(|m| m.len() > 1_048_576)
        .unwrap_or(false)
    {
        let _ = std::fs::rename(&ruta, datos().join("registro.anterior.log"));
    }
    let (a, m, d, h, mi, s) = ahora();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(ruta)
    {
        let _ = writeln!(
            f,
            "{a:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02} [{nivel}] {mensaje}"
        );
    }
}

pub fn info(mensaje: &str) {
    registrar("INFO", mensaje);
}

pub fn error(mensaje: &str) {
    registrar("ERROR", mensaje);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombre_con_fecha_sin_dos_puntos() {
        assert_eq!(
            nombre_captura((2026, 1, 5, 9, 3, 7)),
            "Captura 2026-01-05 09.03.07.png"
        );
    }

    #[test]
    fn ruta_libre_no_sobrescribe() {
        let carpeta = std::env::temp_dir().join(format!("encuadre-rs-ruta-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        assert_eq!(ruta_libre(&carpeta, "a.png"), carpeta.join("a.png"));
        std::fs::write(carpeta.join("a.png"), b"x").unwrap();
        std::fs::write(carpeta.join("a (2).png"), b"x").unwrap();
        assert_eq!(ruta_libre(&carpeta, "a.png"), carpeta.join("a (3).png"));
        std::fs::remove_dir_all(&carpeta).unwrap();
    }

    #[test]
    fn carpeta_de_imagenes_de_xdg() {
        let inicio = Path::new("/home/ana");
        let texto = "# comentario\nXDG_DESKTOP_DIR=\"$HOME/Escritorio\"\nXDG_PICTURES_DIR=\"$HOME/Imágenes\"\n";
        assert_eq!(
            carpeta_xdg(texto, "XDG_PICTURES_DIR", inicio),
            Some(inicio.join("Imágenes"))
        );
        assert_eq!(
            carpeta_xdg(
                "XDG_PICTURES_DIR=\"/datos/fotos\"",
                "XDG_PICTURES_DIR",
                inicio
            ),
            Some(PathBuf::from("/datos/fotos"))
        );
        // «$HOME» a secas significa que no hay carpeta propia.
        assert_eq!(
            carpeta_xdg("XDG_PICTURES_DIR=\"$HOME/\"", "XDG_PICTURES_DIR", inicio),
            None
        );
        assert_eq!(carpeta_xdg(texto, "XDG_MUSIC_DIR", inicio), None);
    }

    #[test]
    fn la_carpeta_de_capturas_esta_en_imagenes() {
        assert!(capturas().ends_with("Encuadre"));
    }
}
