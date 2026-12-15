//! Lector JSON mínimo para las respuestas de Google (solo extrae campos por nombre).
//! Basta para respuestas pequeñas y conocidas; evita añadir dependencias.

/// Valor de texto del primer campo `"clave": "…"` que aparezca.
pub fn texto(json: &str, clave: &str) -> Option<String> {
    let resto = tras_clave(json, clave)?;
    let mut chars = resto.strip_prefix('"')?.chars();
    let mut s = String::new();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(s),
            '\\' => match chars.next()? {
                'n' => s.push('\n'),
                't' => s.push('\t'),
                'r' => s.push('\r'),
                'b' => s.push('\u{8}'),
                'f' => s.push('\u{c}'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    let mut codigo = u32::from_str_radix(&hex, 16).ok()?;
                    // Pares sustitutos (emojis, etc.).
                    if (0xD800..0xDC00).contains(&codigo) {
                        let resto: String = chars.by_ref().take(6).collect();
                        let bajo = u32::from_str_radix(resto.strip_prefix("\\u")?, 16).ok()?;
                        codigo = 0x10000 + ((codigo - 0xD800) << 10) + (bajo - 0xDC00);
                    }
                    s.push(char::from_u32(codigo)?);
                }
                otro => s.push(otro), // \" \\ \/
            },
            c => s.push(c),
        }
    }
    None
}

/// Valor numérico entero del primer campo `"clave": 123`.
pub fn numero(json: &str, clave: &str) -> Option<i64> {
    let resto = tras_clave(json, clave)?;
    let fin = resto
        .find(|c: char| !(c.is_ascii_digit() || c == '-'))
        .unwrap_or(resto.len());
    resto[..fin].parse().ok()
}

/// Texto que sigue a `"clave"` y a los dos puntos.
fn tras_clave<'a>(json: &'a str, clave: &str) -> Option<&'a str> {
    let patron = format!("\"{clave}\"");
    let mut desde = 0;
    while let Some(i) = json[desde..].find(&patron) {
        let resto = json[desde + i + patron.len()..].trim_start();
        if let Some(valor) = resto.strip_prefix(':') {
            return Some(valor.trim_start());
        }
        desde += i + patron.len();
    }
    None
}

/// Escapa un texto para meterlo entre comillas en JSON.
pub fn escapar(texto: &str) -> String {
    let mut s = String::with_capacity(texto.len() + 2);
    for c in texto.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
            c => s.push(c),
        }
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_campos_de_una_respuesta_de_token() {
        let j = r#"{
  "access_token": "ya29.a0A\/b",
  "expires_in": 3599,
  "refresh_token": "1//0g",
  "scope": "https://www.googleapis.com/auth/drive.file"
}"#;
        assert_eq!(texto(j, "access_token").as_deref(), Some("ya29.a0A/b"));
        assert_eq!(numero(j, "expires_in"), Some(3599));
        assert_eq!(texto(j, "refresh_token").as_deref(), Some("1//0g"));
        assert_eq!(texto(j, "id_token"), None);
    }

    #[test]
    fn lee_campos_anidados_y_escapes() {
        let j = r#"{"files":[{"id":"1AbC"}],"user":{"emailAddress":"jos\u00e9@example.com","n":"a\"b \ud83d\ude00"}}"#;
        assert_eq!(texto(j, "id").as_deref(), Some("1AbC"));
        assert_eq!(
            texto(j, "emailAddress").as_deref(),
            Some("josé@example.com")
        );
        assert_eq!(texto(j, "n").as_deref(), Some("a\"b 😀"));
        assert_eq!(texto(r#"{"files":[]}"#, "id"), None);
    }

    #[test]
    fn ignora_la_clave_cuando_aparece_como_valor() {
        assert_eq!(
            texto(r#"{"a":"id","id":"real"}"#, "id").as_deref(),
            Some("real")
        );
    }

    #[test]
    fn escapar_ida_y_vuelta() {
        let original = "O'Brien \"x\" \\ \n";
        let json = format!("{{\"k\":\"{}\"}}", escapar(original));
        assert_eq!(texto(&json, "k").as_deref(), Some(original));
    }
}
