//! Captura de la pantalla en Linux: por el portal de escritorio (Wayland y X11 modernos) o,
//! si no hay portal, directamente del servidor X11.

use crate::imagen::Imagen;
use crate::linux::portal::{self, ErrorPortal};

/// Captura de todos los monitores, como una imagen BGRA.
pub fn pantalla() -> Result<Imagen, String> {
    match portal::captura() {
        Ok(archivo) => {
            let imagen = leer_png(&std::fs::read(&archivo).map_err(|e| e.to_string())?);
            // El archivo lo creó el portal solo para nosotros: no se deja en el disco.
            let _ = std::fs::remove_file(&archivo);
            imagen
        }
        Err(ErrorPortal::Cancelado) => Err("No se dio permiso para capturar la pantalla".into()),
        Err(e) => {
            crate::rutas::info(&format!("Sin portal de capturas ({e}); se prueba con X11"));
            x11().map_err(|x| format!("No se pudo capturar la pantalla.\nPortal: {e}\nX11: {x}"))
        }
    }
}

/// Decodifica un PNG (RGB o RGBA, 8 o 16 bits) a BGRA.
pub fn leer_png(datos: &[u8]) -> Result<Imagen, String> {
    let mut decodificador = png::Decoder::new(std::io::Cursor::new(datos));
    decodificador
        .set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut lector = decodificador.read_info().map_err(|e| e.to_string())?;
    let mut bufer = vec![0; lector.output_buffer_size().ok_or("PNG demasiado grande")?];
    let info = lector.next_frame(&mut bufer).map_err(|e| e.to_string())?;
    let canales = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        otro => return Err(format!("formato de PNG no admitido: {otro:?}")),
    };
    let (ancho, alto) = (info.width as i32, info.height as i32);
    let mut imagen = Imagen::nueva(ancho, alto, [0, 0, 0, 255]);
    for y in 0..alto as usize {
        let fila = &bufer[y * info.line_size..][..ancho as usize * canales];
        for x in 0..ancho as usize {
            let p = &fila[x * canales..][..canales];
            let (r, g, b) = if canales >= 3 {
                (p[0], p[1], p[2])
            } else {
                (p[0], p[0], p[0])
            };
            imagen.poner_pixel(x as i32, y as i32, [b, g, r, 255]);
        }
    }
    Ok(imagen)
}

/// Captura directa del servidor X11 (escritorios sin portal).
fn x11() -> Result<Imagen, String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};
    let (conexion, pantalla) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let raiz = &conexion.setup().roots[pantalla];
    let (ancho, alto) = (raiz.width_in_pixels, raiz.height_in_pixels);
    let respuesta = conexion
        .get_image(ImageFormat::Z_PIXMAP, raiz.root, 0, 0, ancho, alto, !0)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    if respuesta.depth < 24 || respuesta.data.len() < ancho as usize * alto as usize * 4 {
        return Err(format!(
            "formato de pantalla no admitido (profundidad {})",
            respuesta.depth
        ));
    }
    // Z_PIXMAP de 24/32 bits: B, G, R, X por píxel, como nuestra imagen.
    let mut datos = respuesta.data;
    datos.truncate(ancho as usize * alto as usize * 4);
    for p in datos.as_chunks_mut::<4>().0 {
        p[3] = 255;
    }
    Ok(Imagen {
        ancho: ancho as i32,
        alto: alto as i32,
        datos,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn png_de_ida_y_vuelta() {
        let mut img = Imagen::nueva(3, 2, [10, 20, 30, 255]);
        img.poner_pixel(2, 1, [200, 100, 50, 255]);
        let leida = leer_png(&img.a_png().unwrap()).unwrap();
        assert_eq!(leida, img);
    }
}
