//! Cadenas UTF-16 para la API de Windows.

use windows::core::PCWSTR;

/// Cadena UTF-16 terminada en nulo que vive mientras se usa el puntero.
pub struct Ancho(Vec<u16>);

impl Ancho {
    pub fn nuevo(texto: &str) -> Self {
        Self(texto.encode_utf16().chain(std::iter::once(0)).collect())
    }

    pub fn pcwstr(&self) -> PCWSTR {
        PCWSTR(self.0.as_ptr())
    }

    /// Sin el nulo final (para funciones que reciben un slice con longitud).
    pub fn sin_nulo(&mut self) -> &mut [u16] {
        let n = self.0.len() - 1;
        &mut self.0[..n]
    }
}

/// Copia un texto en un búfer fijo (como `szTip` de la bandeja), truncando y terminando en nulo.
pub fn copiar_en(destino: &mut [u16], texto: &str) {
    let mut n = 0;
    for (i, c) in texto
        .encode_utf16()
        .take(destino.len().saturating_sub(1))
        .enumerate()
    {
        destino[i] = c;
        n = i + 1;
    }
    if n < destino.len() {
        destino[n] = 0;
    }
}

/// Lee una cadena UTF-16 terminada en nulo.
///
/// # Safety
/// `p` debe apuntar a una cadena válida terminada en nulo.
pub unsafe fn desde_puntero(p: *const u16) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut n = 0;
    unsafe {
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn copiar_en_trunca_y_termina_en_nulo() {
        let mut b = [7u16; 5];
        copiar_en(&mut b, "Encuadre");
        assert_eq!(String::from_utf16_lossy(&b[..4]), "Encu");
        assert_eq!(b[4], 0);
        let mut c = [7u16; 5];
        copiar_en(&mut c, "ñ");
        assert_eq!(&c[..2], &[0xF1, 0]);
    }

    #[test]
    fn ida_y_vuelta() {
        let a = Ancho::nuevo("Contraseña ✓");
        assert_eq!(unsafe { desde_puntero(a.pcwstr().0) }, "Contraseña ✓");
    }
}
