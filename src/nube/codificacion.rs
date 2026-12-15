//! Codificaciones que necesita OAuth: base64url, porcentajes en URL y formularios.

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 «url-safe» sin relleno (RFC 4648 §5), como exige PKCE.
pub fn base64url(datos: &[u8]) -> String {
    let mut s = String::with_capacity(datos.len().div_ceil(3) * 4);
    for trozo in datos.chunks(3) {
        let b = [
            trozo[0],
            *trozo.get(1).unwrap_or(&0),
            *trozo.get(2).unwrap_or(&0),
        ];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..=trozo.len() {
            s.push(B64[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    s
}

/// Codifica todo salvo los caracteres no reservados de RFC 3986.
pub fn codificar(texto: &str) -> String {
    let mut s = String::with_capacity(texto.len() * 3);
    for b in texto.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Decodifica %XX y «+» (espacio) de una consulta.
pub fn decodificar(texto: &str) -> String {
    let b = texto.as_bytes();
    let mut salida = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => salida.push(b' '),
            b'%' if i + 2 < b.len() => {
                let hex = |c: u8| (c as char).to_digit(16);
                match (hex(b[i + 1]), hex(b[i + 2])) {
                    (Some(a), Some(c)) => {
                        salida.push((a * 16 + c) as u8);
                        i += 2;
                    }
                    _ => salida.push(b'%'),
                }
            }
            c => salida.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&salida).into_owned()
}

/// Pares clave=valor de una consulta (`a=1&b=2`).
pub fn parsear_consulta(consulta: &str) -> Vec<(String, String)> {
    consulta
        .split('&')
        .filter(|p| !p.is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (decodificar(k), decodificar(v)),
            None => (decodificar(p), String::new()),
        })
        .collect()
}

pub fn valor<'a>(pares: &'a [(String, String)], clave: &str) -> Option<&'a str> {
    pares
        .iter()
        .find(|(k, _)| k == clave)
        .map(|(_, v)| v.as_str())
}

/// Cuerpo `application/x-www-form-urlencoded`.
pub fn formulario(pares: &[(&str, &str)]) -> String {
    pares
        .iter()
        .map(|(k, v)| format!("{}={}", codificar(k), codificar(v)))
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn base64url_vectores_rfc4648_sin_relleno() {
        for (entrada, esperado) in [
            ("", ""),
            ("f", "Zg"),
            ("fo", "Zm8"),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg"),
            ("fooba", "Zm9vYmE"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64url(entrada.as_bytes()), esperado);
        }
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn codificar_y_decodificar() {
        assert_eq!(
            codificar("http://127.0.0.1:5/ a"),
            "http%3A%2F%2F127.0.0.1%3A5%2F%20a"
        );
        assert_eq!(decodificar("4%2F0Ab+c%C3%B1"), "4/0Ab cñ");
        assert_eq!(decodificar("100%"), "100%");
        assert_eq!(decodificar("%zz"), "%zz");
    }

    #[test]
    fn consulta_y_formulario() {
        let p = parsear_consulta("state=x%20y&code=4%2F0A&vacio");
        assert_eq!(valor(&p, "state"), Some("x y"));
        assert_eq!(valor(&p, "code"), Some("4/0A"));
        assert_eq!(valor(&p, "vacio"), Some(""));
        assert_eq!(valor(&p, "otro"), None);
        assert_eq!(formulario(&[("a", "1 2"), ("b", "c&d")]), "a=1%202&b=c%26d");
    }
}
