//! Encuadre: capturas de pantalla para Windows y Linux, escrito en Rust.
//!
//! El núcleo (selección, anotaciones, censura, barras y su dibujo) es común; cada sistema
//! solo pone la captura de pantalla, la ventana, el portapapeles y los diálogos.

#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod anotaciones;
mod cuadro_pasos;
mod fuente;
mod geometria;
mod iconos;
mod imagen;
mod rutas;
mod superposicion;
mod teclas;

#[cfg(windows)]
mod nube;
#[cfg(windows)]
mod win;

#[cfg(target_os = "linux")]
mod linux;

fn main() {
    #[cfg(windows)]
    win::main();
    #[cfg(target_os = "linux")]
    linux::main();
}
