//! Opciones del usuario: las teclas, la carpeta de las capturas y el arranque con Windows.
//!
//! Se guardan en `opciones.txt` (una línea `clave=valor`) en la carpeta de datos. La primera vez
//! se importan las de la versión anterior en C# (`%APPDATA%\Encuadre\config.json`), para que
//! quien actualiza conserve sus teclas y su carpeta.

use std::path::{Path, PathBuf};

use crate::rutas;

pub const MOD_ALT: u32 = 1;
pub const MOD_CONTROL: u32 = 2;
pub const MOD_MAYUS: u32 = 4;
pub const MOD_WIN: u32 = 8;
const VK_IMPR_PANT: u32 = 0x2C;

/// Combinación de teclas: modificadores (`MOD_*`, los mismos valores que `RegisterHotKey`) y
/// código de tecla virtual.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Atajo {
    pub modificadores: u32,
    pub tecla: u32,
}

impl Atajo {
    pub const fn nuevo(modificadores: u32, tecla: u32) -> Self {
        Self {
            modificadores,
            tecla,
        }
    }

    /// Nombre para mostrar: «Ctrl + Mayús + Impr Pant».
    pub fn nombre(&self) -> String {
        let mut partes: Vec<String> = Vec::new();
        for (m, n) in [
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_MAYUS, "Mayús"),
            (MOD_WIN, "Win"),
        ] {
            if self.modificadores & m != 0 {
                partes.push(n.into());
            }
        }
        partes.push(nombre_tecla(self.tecla));
        partes.join(" + ")
    }

    fn a_texto(self) -> String {
        format!("{}:{}", self.modificadores, self.tecla)
    }

    fn desde_texto(t: &str) -> Option<Self> {
        let (m, v) = t.trim().split_once(':')?;
        let atajo = Self::nuevo(m.parse().ok()?, v.parse().ok()?);
        (atajo.tecla > 0 && atajo.tecla < 256 && atajo.modificadores < 16).then_some(atajo)
    }
}

/// Nombre de una tecla virtual, como aparece en los teclados en español.
pub fn nombre_tecla(vk: u32) -> String {
    let fijo = match vk {
        0x2C => "Impr Pant",
        0x08 => "Retroceso",
        0x09 => "Tab",
        0x0D => "Entrar",
        0x13 => "Pausa",
        0x14 => "Bloq Mayús",
        0x1B => "Esc",
        0x20 => "Espacio",
        0x21 => "Re Pág",
        0x22 => "Av Pág",
        0x23 => "Fin",
        0x24 => "Inicio",
        0x25 => "Izquierda",
        0x26 => "Arriba",
        0x27 => "Derecha",
        0x28 => "Abajo",
        0x2D => "Insert",
        0x2E => "Supr",
        0x91 => "Bloq Despl",
        0x6A => "* (teclado numérico)",
        0x6B => "+ (teclado numérico)",
        0x6D => "- (teclado numérico)",
        0x6E => ". (teclado numérico)",
        0x6F => "/ (teclado numérico)",
        _ => "",
    };
    if !fijo.is_empty() {
        return fijo.into();
    }
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        0x60..=0x69 => format!("{} (teclado numérico)", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => nombre_del_sistema(vk).unwrap_or_else(|| format!("Tecla {vk}")),
    }
}

/// Signos y teclas de cada distribución (ñ, ´, +…): el nombre lo da Windows.
fn nombre_del_sistema(vk: u32) -> Option<String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyNameTextW, MAPVK_VK_TO_VSC, MapVirtualKeyW,
    };
    unsafe {
        let codigo = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
        if codigo == 0 {
            return None;
        }
        let mut b = [0u16; 64];
        let n = GetKeyNameTextW((codigo << 16) as i32, &mut b);
        (n > 0).then(|| String::from_utf16_lossy(&b[..n as usize]).to_uppercase())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opciones {
    /// Abre la captura con selección. `None`: sin tecla (solo con el icono).
    pub atajo_captura: Option<Atajo>,
    /// Guarda la pantalla entera directamente en la carpeta.
    pub atajo_pantalla: Option<Atajo>,
    /// Carpeta de las capturas. `None`: Imágenes\Encuadre.
    pub carpeta: Option<PathBuf>,
}

pub const ATAJO_CAPTURA: Atajo = Atajo::nuevo(0, VK_IMPR_PANT);
pub const ATAJO_PANTALLA: Atajo = Atajo::nuevo(MOD_MAYUS, VK_IMPR_PANT);

impl Default for Opciones {
    fn default() -> Self {
        Self {
            atajo_captura: Some(ATAJO_CAPTURA),
            atajo_pantalla: Some(ATAJO_PANTALLA),
            carpeta: None,
        }
    }
}

impl Opciones {
    /// Carpeta donde se guardan las capturas.
    pub fn carpeta_capturas(&self) -> PathBuf {
        self.carpeta.clone().unwrap_or_else(rutas::capturas)
    }

    pub fn a_texto(&self) -> String {
        let atajo = |a: Option<Atajo>| a.map(Atajo::a_texto).unwrap_or_default();
        format!(
            "# Opciones de Encuadre (se cambian desde el icono → Opciones)\n\
             atajo_captura={}\natajo_pantalla={}\ncarpeta={}\n",
            atajo(self.atajo_captura),
            atajo(self.atajo_pantalla),
            self.carpeta
                .as_ref()
                .map(|c| c.to_string_lossy().into_owned())
                .unwrap_or_default()
        )
    }

    /// Lee el archivo; lo que falte o no se entienda queda con su valor por defecto.
    pub fn desde_texto(texto: &str) -> Self {
        let mut o = Self::default();
        for linea in texto.lines() {
            let Some((clave, valor)) = linea.split_once('=') else {
                continue;
            };
            let valor = valor.trim();
            match clave.trim() {
                "atajo_captura" if valor.is_empty() => o.atajo_captura = None,
                "atajo_captura" => o.atajo_captura = Atajo::desde_texto(valor).or(o.atajo_captura),
                "atajo_pantalla" if valor.is_empty() => o.atajo_pantalla = None,
                "atajo_pantalla" => {
                    o.atajo_pantalla = Atajo::desde_texto(valor).or(o.atajo_pantalla)
                }
                "carpeta" => o.carpeta = (!valor.is_empty()).then(|| PathBuf::from(valor)),
                _ => {}
            }
        }
        o
    }

    /// Las opciones de la versión anterior en C# (`config.json`).
    pub fn desde_version_anterior(json: &str) -> Self {
        let atajo = |nombre: &str, defecto: Option<Atajo>| -> Option<Atajo> {
            let Some(bloque) = bloque_json(json, nombre) else {
                return defecto;
            };
            if bool_json(bloque, "Habilitado") == Some(false) {
                return None;
            }
            let tecla = texto_json(bloque, "Tecla").and_then(|t| tecla_de_net(&t));
            let modificadores =
                texto_json(bloque, "Modificadores").map(|m| modificadores_de_net(&m));
            match (tecla, modificadores) {
                (Some(t), Some(m)) => Some(Atajo::nuevo(m, t)),
                _ => defecto,
            }
        };
        let carpeta = texto_json(json, "CarpetaGuardado")
            .filter(|c| !c.is_empty())
            .map(PathBuf::from)
            // La de siempre no se guarda: así sigue a la carpeta Imágenes si el usuario la mueve.
            .filter(|c| *c != rutas::capturas());
        Self {
            atajo_captura: atajo("AtajoCaptura", Some(ATAJO_CAPTURA)),
            atajo_pantalla: atajo("AtajoGuardarCompleta", Some(ATAJO_PANTALLA)),
            carpeta,
        }
    }

    /// Dos funciones con la misma combinación.
    pub fn repetidas(&self) -> bool {
        self.atajo_captura.is_some() && self.atajo_captura == self.atajo_pantalla
    }
}

fn archivo() -> PathBuf {
    rutas::datos().join("opciones.txt")
}

/// Carga las opciones (o las importa de la versión en C# la primera vez).
pub fn cargar() -> Opciones {
    cargar_de(&archivo(), &anterior())
}

fn anterior() -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Encuadre\config.json")
}

pub fn cargar_de(archivo: &Path, anterior: &Path) -> Opciones {
    if let Ok(texto) = std::fs::read_to_string(archivo) {
        return Opciones::desde_texto(&texto);
    }
    let opciones = match std::fs::read_to_string(anterior) {
        Ok(json) => {
            rutas::info("Opciones importadas de la versión anterior");
            Opciones::desde_version_anterior(json.trim_start_matches('\u{feff}'))
        }
        _ => Opciones::default(),
    };
    let _ = guardar_en(archivo, &opciones);
    opciones
}

pub fn guardar(opciones: &Opciones) -> std::io::Result<()> {
    guardar_en(&archivo(), opciones)
}

fn guardar_en(archivo: &Path, opciones: &Opciones) -> std::io::Result<()> {
    std::fs::write(archivo, opciones.a_texto())
}

// ───────────── Arranque con Windows (HKCU\…\Run, el mismo valor que crea el instalador) ─────────────

const RUN: windows::core::PCWSTR =
    windows::core::w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

pub fn inicia_con_windows() -> bool {
    inicia_con_windows_valor("Encuadre")
}

pub fn iniciar_con_windows(activar: bool) -> windows::core::Result<()> {
    iniciar_con_windows_valor("Encuadre", activar)
}

fn inicia_con_windows_valor(nombre: &str) -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let n = crate::win::texto::Ancho::nuevo(nombre);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            n.pcwstr(),
            RRF_RT_REG_SZ,
            None,
            None,
            None,
        )
        .is_ok()
    }
}

fn iniciar_con_windows_valor(nombre: &str, activar: bool) -> windows::core::Result<()> {
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW,
    };
    let n = crate::win::texto::Ancho::nuevo(nombre);
    unsafe {
        if activar {
            let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_thread())?;
            let valor: Vec<u16> = format!("\"{}\" --inicio", exe.display())
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                n.pcwstr(),
                REG_SZ.0,
                Some(valor.as_ptr() as *const _),
                (valor.len() * 2) as u32,
            )
            .ok()
        } else if inicia_con_windows_valor(nombre) {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, n.pcwstr()).ok()
        } else {
            Ok(())
        }
    }
}

// ───────────── Lectura mínima del config.json de la versión en C# ─────────────

/// El objeto `"nombre": { … }` (sin objetos anidados, como los de los atajos).
fn bloque_json<'a>(json: &'a str, nombre: &str) -> Option<&'a str> {
    let inicio = json.find(&format!("\"{nombre}\""))?;
    let resto = &json[inicio..];
    let abre = resto.find('{')?;
    let cierra = resto[abre..].find('}')?;
    Some(&resto[abre..abre + cierra + 1])
}

fn texto_json(json: &str, clave: &str) -> Option<String> {
    crate::nube::json::texto(json, clave)
}

fn bool_json(json: &str, clave: &str) -> Option<bool> {
    let i = json.find(&format!("\"{clave}\""))? + clave.len() + 2;
    let resto = json[i..].trim_start().strip_prefix(':')?.trim_start();
    if resto.starts_with("true") {
        Some(true)
    } else if resto.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

/// `ModificadoresAtajo` de la versión en C# («Control, Mayus»); los valores coinciden con `MOD_*`.
fn modificadores_de_net(texto: &str) -> u32 {
    texto
        .split(',')
        .map(|p| match p.trim() {
            "Alt" => MOD_ALT,
            "Control" => MOD_CONTROL,
            "Mayus" => MOD_MAYUS,
            "Windows" => MOD_WIN,
            _ => 0,
        })
        .fold(0, |a, b| a | b)
}

/// Nombre de `System.Windows.Forms.Keys` → tecla virtual (las que se usan como atajo).
fn tecla_de_net(nombre: &str) -> Option<u32> {
    let fijo = match nombre {
        "Snapshot" | "PrintScreen" => 0x2C,
        "Pause" => 0x13,
        "Space" => 0x20,
        "Prior" | "PageUp" => 0x21,
        "Next" | "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        "Scroll" => 0x91,
        _ => 0,
    };
    if fijo != 0 {
        return Some(fijo);
    }
    let b = nombre.as_bytes();
    match b {
        [c] if c.is_ascii_uppercase() => Some(*c as u32),
        [b'D', d] if d.is_ascii_digit() => Some(*d as u32),
        _ => {
            if let Some(n) = nombre
                .strip_prefix("NumPad")
                .and_then(|n| n.parse::<u32>().ok())
            {
                return (n <= 9).then_some(0x60 + n);
            }
            let n = nombre.strip_prefix('F')?.parse::<u32>().ok()?;
            (1..=24).contains(&n).then_some(0x6F + n)
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres_de_las_combinaciones() {
        assert_eq!(ATAJO_CAPTURA.nombre(), "Impr Pant");
        assert_eq!(ATAJO_PANTALLA.nombre(), "Mayús + Impr Pant");
        assert_eq!(
            Atajo::nuevo(MOD_CONTROL | MOD_MAYUS, 0x32).nombre(),
            "Ctrl + Mayús + 2"
        );
        assert_eq!(Atajo::nuevo(MOD_ALT, 0x7B).nombre(), "Alt + F12");
        assert_eq!(Atajo::nuevo(0, 0x41).nombre(), "A");
    }

    #[test]
    fn ida_y_vuelta_del_archivo() {
        let o = Opciones {
            atajo_captura: Some(Atajo::nuevo(MOD_CONTROL, 0x2C)),
            atajo_pantalla: None,
            carpeta: Some(PathBuf::from(r"D:\Capturas del trabajo")),
        };
        assert_eq!(Opciones::desde_texto(&o.a_texto()), o);
        assert_eq!(
            Opciones::desde_texto(&Opciones::default().a_texto()),
            Opciones::default()
        );
        // Un archivo vacío o estropeado deja los valores por defecto.
        assert_eq!(Opciones::desde_texto(""), Opciones::default());
        assert_eq!(
            Opciones::desde_texto("atajo_captura=basura\ncarpeta="),
            Opciones::default()
        );
    }

    #[test]
    fn importa_la_configuracion_de_la_version_en_csharp() {
        let json = r#"{
  "Version": 1,
  "CarpetaGuardado": "D:\\Mis capturas",
  "AtajoCaptura": { "Habilitado": true, "Tecla": "F9", "Modificadores": "Control, Mayus" },
  "AtajoGuardarCompleta": { "Habilitado": false, "Tecla": "Snapshot", "Modificadores": "Mayus" },
  "AtajoSubirCompleta": { "Habilitado": false, "Tecla": "Snapshot", "Modificadores": "Control" }
}"#;
        let o = Opciones::desde_version_anterior(json);
        assert_eq!(
            o.atajo_captura,
            Some(Atajo::nuevo(MOD_CONTROL | MOD_MAYUS, 0x78))
        );
        assert_eq!(o.atajo_pantalla, None, "estaba desactivado");
        assert_eq!(o.carpeta, Some(PathBuf::from(r"D:\Mis capturas")));

        // La configuración de fábrica de la versión en C# da las mismas teclas que aquí.
        let fabrica = r#"{"AtajoCaptura":{"Habilitado":true,"Tecla":"Snapshot","Modificadores":"Ninguno"},
            "AtajoGuardarCompleta":{"Habilitado":true,"Tecla":"Snapshot","Modificadores":"Mayus"}}"#;
        assert_eq!(
            Opciones::desde_version_anterior(fabrica),
            Opciones::default()
        );
        assert_eq!(tecla_de_net("D7"), Some(0x37));
        assert_eq!(tecla_de_net("NumPad3"), Some(0x63));
        assert_eq!(tecla_de_net("Raro"), None);
    }

    #[test]
    fn la_primera_vez_importa_y_despues_lee_su_archivo() {
        let d = std::env::temp_dir().join(format!("encuadre-opciones-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let archivo = d.join("opciones.txt");
        let anterior = d.join("config.json");
        std::fs::write(
            &anterior,
            "\u{feff}{\"AtajoCaptura\":{\"Habilitado\":true,\"Tecla\":\"F8\",\"Modificadores\":\"Ninguno\"}}",
        )
        .unwrap();
        let o = cargar_de(&archivo, &anterior);
        assert_eq!(o.atajo_captura, Some(Atajo::nuevo(0, 0x77)));
        assert!(archivo.exists(), "se guarda para no volver a importar");
        // Lo que se cambie después manda sobre la versión anterior.
        guardar_en(&archivo, &Opciones::default()).unwrap();
        assert_eq!(cargar_de(&archivo, &anterior), Opciones::default());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn combinaciones_repetidas() {
        let mut o = Opciones::default();
        assert!(!o.repetidas());
        o.atajo_pantalla = o.atajo_captura;
        assert!(o.repetidas());
        o.atajo_captura = None;
        o.atajo_pantalla = None;
        assert!(!o.repetidas(), "dos funciones sin tecla no chocan");
    }

    #[test]
    fn arranque_con_windows_en_el_registro() {
        // Un nombre propio de la prueba: no toca el arranque real de Encuadre.
        let nombre = "EncuadrePruebaUnitaria";
        let _ = iniciar_con_windows_valor(nombre, false);
        assert!(!inicia_con_windows_valor(nombre));
        iniciar_con_windows_valor(nombre, true).unwrap();
        assert!(inicia_con_windows_valor(nombre));
        iniciar_con_windows_valor(nombre, false).unwrap();
        assert!(!inicia_con_windows_valor(nombre));
        iniciar_con_windows_valor(nombre, false).unwrap();
    }
}
