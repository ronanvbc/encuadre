//! Preparación de la compilación:
//! 1. Incorpora el cliente OAuth de Google al ejecutable. Lo lee de `google-cliente.json`
//!    (el archivo que descarga Google Cloud Console al crear un cliente «App de escritorio")
//!    o de las variables ENCUADRE_GOOGLE_ID y ENCUADRE_GOOGLE_SECRETO. Sin ellos, Encuadre
//!    compila igual pero sin la opción de Google Drive.
//! 2. Incrusta el icono, la versión y el manifiesto en el .exe (con `windres`, de LLVM-MinGW).

use std::path::PathBuf;
use std::process::Command;

fn campo(json: &str, clave: &str) -> Option<String> {
    let resto = &json[json.find(&format!("\"{clave}\""))? + clave.len() + 2..];
    let resto = resto
        .trim_start()
        .strip_prefix(':')?
        .trim_start()
        .strip_prefix('"')?;
    Some(resto[..resto.find('"')?].to_string())
}

fn cliente_google() {
    println!("cargo:rerun-if-changed=google-cliente.json");
    println!("cargo:rerun-if-env-changed=ENCUADRE_GOOGLE_ID");
    println!("cargo:rerun-if-env-changed=ENCUADRE_GOOGLE_SECRETO");

    let archivo = std::fs::read_to_string("google-cliente.json").unwrap_or_default();
    // Vacías cuenta como «sin definir» (en GitHub Actions, un secreto que no existe llega vacío).
    let variable = |n: &str| std::env::var(n).ok().filter(|v| !v.trim().is_empty());
    let id = variable("ENCUADRE_GOOGLE_ID").or_else(|| campo(&archivo, "client_id"));
    let secreto = variable("ENCUADRE_GOOGLE_SECRETO").or_else(|| campo(&archivo, "client_secret"));
    match (id, secreto) {
        (Some(id), Some(secreto)) => {
            println!("cargo:rustc-env=ENCUADRE_GOOGLE_ID={id}");
            println!("cargo:rustc-env=ENCUADRE_GOOGLE_SECRETO={secreto}");
        }
        _ => println!(
            "cargo:warning=Sin google-cliente.json: el ejecutable no tendrá la opción de Google Drive (ver docs/GOOGLE-DRIVE.md)"
        ),
    }
}

fn recursos() {
    println!("cargo:rerun-if-changed=recursos/encuadre.ico");
    println!("cargo:rerun-if-changed=recursos/encuadre.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut partes: Vec<u32> = version.split('.').filter_map(|p| p.parse().ok()).collect();
    partes.resize(4, 0);
    let numero = partes
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let salida = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc = salida.join("encuadre.rc");
    let recursos = std::env::current_dir().unwrap().join("recursos");
    let ruta = |n: &str| recursos.join(n).to_string_lossy().replace('\\', "/");
    std::fs::write(
        &rc,
        format!(
            r#"#pragma code_page(65001)
1 ICON "{icono}"
1 24 "{manifiesto}"
1 VERSIONINFO
FILEVERSION {numero}
PRODUCTVERSION {numero}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "0c0a04b0"
    BEGIN
      VALUE "CompanyName", "Ronald Rodriguez O."
      VALUE "FileDescription", "Encuadre: capturas de pantalla"
      VALUE "LegalCopyright", "Copyright (c) 2026 Ronald Rodriguez O. Licencia GPL-3.0-or-later"
      VALUE "Comments", "https://github.com/ronanvbc/encuadre"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "encuadre"
      VALUE "OriginalFilename", "encuadre.exe"
      VALUE "ProductName", "Encuadre"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0c0a, 1200
  END
END
"#,
            icono = ruta("encuadre.ico"),
            manifiesto = ruta("encuadre.manifest"),
        ),
    )
    .unwrap();

    let objeto = salida.join("recursos.o");
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "windres".into());
    match Command::new(&windres)
        .arg("-O")
        .arg("coff")
        .arg("-i")
        .arg(&rc)
        .arg("-o")
        .arg(&objeto)
        .status()
    {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", objeto.display()),
        _ => println!("cargo:warning=No se encontró windres: el .exe no llevará icono ni versión"),
    }
}

fn main() {
    cliente_google();
    recursos();
}
