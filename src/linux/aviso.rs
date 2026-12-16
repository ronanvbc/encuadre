//! Avisos del escritorio (org.freedesktop.Notifications), como los de la bandeja de Windows.

use std::collections::HashMap;

use zbus::zvariant::Value;

/// Muestra un aviso. Si no hay servicio de avisos, se escribe en el registro y en la consola.
pub fn mostrar(titulo: &str, texto: &str, error: bool) {
    let resultado = zbus::blocking::Connection::session().and_then(|c| {
        let mut pistas: HashMap<&str, Value> = HashMap::new();
        pistas.insert("urgency", Value::from(if error { 2u8 } else { 1u8 }));
        pistas.insert("desktop-entry", Value::from("encuadre"));
        let acciones: Vec<&str> = Vec::new();
        c.call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &(
                "Encuadre",
                0u32,
                "camera-photo",
                titulo,
                texto,
                acciones,
                pistas,
                5000i32,
            ),
        )
        .map(|_| ())
    });
    if let Err(e) = resultado {
        crate::rutas::info(&format!(
            "Sin avisos del escritorio ({e}): {titulo}: {texto}"
        ));
        eprintln!("{titulo}: {texto}");
    }
}
