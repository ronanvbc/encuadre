//! Criptografía del sistema: aleatorios y SHA-256 (BCrypt) y cifrado por usuario (DPAPI).

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::{
    BCRYPT_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom, BCryptHash,
    CRYPT_INTEGER_BLOB, CryptProtectData, CryptUnprotectData,
};
use windows::core::w;

/// Pseudo-identificador de SHA-256 de BCrypt (Windows 10 o posterior).
const BCRYPT_SHA256: BCRYPT_ALG_HANDLE = BCRYPT_ALG_HANDLE(0x41 as *mut _);
/// Sin interfaz: si DPAPI necesitara preguntar algo, falla en vez de mostrar un diálogo.
const CRYPTPROTECT_UI_FORBIDDEN: u32 = 1;
/// Entropía propia: otra aplicación del mismo usuario no puede descifrar sin conocerla.
const ENTROPIA: &[u8] = b"Encuadre.Secretos.v1";

pub fn aleatorio(n: usize) -> Vec<u8> {
    let mut v = vec![0u8; n];
    let estado = unsafe { BCryptGenRandom(None, &mut v, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    assert!(estado.is_ok(), "BCryptGenRandom falló: {estado:?}");
    v
}

pub fn sha256(datos: &[u8]) -> [u8; 32] {
    let mut salida = [0u8; 32];
    let estado = unsafe { BCryptHash(BCRYPT_SHA256, None, datos, &mut salida) };
    assert!(estado.is_ok(), "BCryptHash falló: {estado:?}");
    salida
}

fn blob(datos: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: datos.len() as u32,
        pbData: datos.as_ptr() as *mut u8,
    }
}

/// Copia el resultado de DPAPI y libera su memoria.
unsafe fn tomar(salida: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let v = std::slice::from_raw_parts(salida.pbData, salida.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(salida.pbData as *mut _)));
        v
    }
}

/// Cifra para el usuario actual de Windows: solo él, en este PC, puede descifrarlo.
pub fn proteger(datos: &[u8]) -> windows::core::Result<Vec<u8>> {
    let entropia = blob(ENTROPIA);
    let mut salida = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(
            &blob(datos),
            w!("Encuadre"),
            Some(&entropia),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut salida,
        )?;
        Ok(tomar(salida))
    }
}

pub fn desproteger(datos: &[u8]) -> windows::core::Result<Vec<u8>> {
    let entropia = blob(ENTROPIA);
    let mut salida = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(
            &blob(datos),
            None,
            Some(&entropia),
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut salida,
        )?;
        Ok(tomar(salida))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sha256_vector_conocido() {
        let h = sha256(b"abc");
        assert_eq!(h[..4], [0xba, 0x78, 0x16, 0xbf]);
        assert_eq!(h[28..], [0xf2, 0x00, 0x15, 0xad]);
    }

    #[test]
    fn aleatorios_distintos() {
        assert_ne!(aleatorio(32), aleatorio(32));
    }

    #[test]
    fn dpapi_ida_y_vuelta_sin_texto_plano() {
        let secreto = b"1//0g-token-de-refresco";
        let cifrado = proteger(secreto).unwrap();
        assert!(!cifrado.windows(secreto.len()).any(|w| w == secreto));
        assert_eq!(desproteger(&cifrado).unwrap(), secreto);
        let mut alterado = cifrado.clone();
        let n = alterado.len() - 1;
        alterado[n] ^= 1;
        assert!(desproteger(&alterado).is_err());
    }
}
