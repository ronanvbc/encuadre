//! Rasterización de textos a máscaras de opacidad, según el sistema:
//! GDI (Segoe UI) en Windows y la fuente sans del sistema en Linux.

use crate::anotaciones::{Disposicion, Mascara};

/// Pesos de la fuente (como en CSS y en GDI).
pub const NORMAL: i32 = 400;
pub const SEMINEGRITA: i32 = 600;
pub const NEGRITA: i32 = 700;

#[cfg(windows)]
mod gdi;
#[cfg(target_os = "linux")]
mod libre;

/// Máscara del texto (`px` = tamaño del «em» en píxeles). Un texto vacío o que acaba en salto de
/// línea ocupa igualmente el alto de una línea (para el cursor de escritura).
pub fn rasterizar(texto: &str, px: i32, peso: i32, disposicion: Disposicion) -> Mascara {
    #[cfg(windows)]
    return gdi::rasterizar(texto, px, peso, disposicion);
    #[cfg(target_os = "linux")]
    return libre::rasterizar(texto, px, peso, disposicion);
}
