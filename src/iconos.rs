//! Iconos de las barras, dibujados con las mismas primitivas que las anotaciones (nítidos a
//! cualquier escala, sin archivos de imagen).

use crate::anotaciones::{
    Color, Disposicion, P, Rotulador, caja_redondeada, circulo, flecha, linea, pintar_mascara,
    trazo, triangulo,
};
use crate::geometria::Rect;
use crate::imagen::Imagen;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icono {
    Lapiz,
    Linea,
    Flecha,
    Rectangulo,
    Marcador,
    Texto,
    Numerada,
    Censurar,
    Deshacer,
    Rehacer,
    Compartir,
    Imprimir,
    Copiar,
    Guardar,
    GuardarComo,
    Cerrar,
}

/// Puntos de un arco (ángulos en grados, 0 = derecha, sentido horario en pantalla).
fn arco(c: P, r: f32, desde: f32, hasta: f32) -> Vec<P> {
    let n = 16;
    (0..=n)
        .map(|i| {
            let a = (desde + (hasta - desde) * i as f32 / n as f32).to_radians();
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect()
}

/// Dibuja el icono centrado en `caja` (cuadrada), con color `tinta`.
/// `acento` se usa en detalles de color (el resaltado del marcador, el número…).
pub fn dibujar(
    img: &mut Imagen,
    caja: &Rect,
    icono: Icono,
    tinta: Color,
    acento: Color,
    rot: &Rotulador,
) {
    let s = caja.ancho.min(caja.alto) as f32;
    let (x0, y0) = (caja.x as f32, caja.y as f32);
    // Coordenadas en una rejilla de 24×24.
    let q = |x: f32, y: f32| -> P { (x0 + x * s / 24.0, y0 + y * s / 24.0) };
    let g = (s / 24.0 * 2.0).max(1.4); // grosor de línea
    let clip = *caja;
    match icono {
        Icono::Lapiz => {
            linea(img, &clip, q(6.0, 18.0), q(17.0, 7.0), g * 1.6, tinta);
            triangulo(
                img,
                &clip,
                [q(4.0, 20.0), q(5.0, 15.5), q(8.5, 19.0)],
                tinta,
            );
            linea(img, &clip, q(15.5, 5.5), q(18.5, 8.5), g * 1.6, tinta);
        }
        Icono::Linea => linea(img, &clip, q(5.0, 19.0), q(19.0, 5.0), g, tinta),
        Icono::Flecha => flecha(img, &clip, q(5.0, 19.0), q(19.0, 5.0), g, tinta, 0.0),
        Icono::Rectangulo => {
            let p = [
                q(4.0, 6.0),
                q(20.0, 6.0),
                q(20.0, 18.0),
                q(4.0, 18.0),
                q(4.0, 6.0),
            ];
            trazo(img, &clip, &p, g, tinta, false);
        }
        Icono::Marcador => {
            trazo(
                img,
                &clip,
                &[q(4.0, 16.0), q(20.0, 16.0)],
                s / 24.0 * 7.0,
                acento,
                false,
            );
            linea(img, &clip, q(7.0, 13.0), q(15.0, 5.0), g * 2.2, tinta);
            triangulo(
                img,
                &clip,
                [q(5.0, 15.0), q(6.0, 11.5), q(9.0, 14.5)],
                tinta,
            );
        }
        Icono::Texto => {
            let m = rot.mascara("T", (s * 0.95) as i32, true, Disposicion::Linea);
            pintar_mascara(
                img,
                &clip,
                &m,
                caja.x + (caja.ancho - m.ancho) / 2,
                caja.y + (caja.alto - m.alto) / 2,
                tinta,
            );
        }
        Icono::Numerada => {
            flecha(img, &clip, q(11.0, 13.0), q(21.0, 4.0), g, tinta, 0.0);
            circulo(img, &clip, q(8.0, 16.0), s / 24.0 * 6.5, acento);
            let m = rot.mascara("1", (s * 0.5) as i32, true, Disposicion::Linea);
            let c = q(8.0, 16.0);
            pintar_mascara(
                img,
                &clip,
                &m,
                c.0 as i32 - m.ancho / 2,
                c.1 as i32 - m.alto / 2,
                [255, 255, 255, 255],
            );
        }
        Icono::Censurar => {
            let lado = s / 24.0 * 5.0;
            for fila in 0..3 {
                for col in 0..3 {
                    if (fila + col) % 2 == 0 {
                        let (x, y) = q(4.5 + col as f32 * 5.0, 4.5 + fila as f32 * 5.0);
                        let r = Rect::nuevo(
                            x.round() as i32,
                            y.round() as i32,
                            lado.round() as i32,
                            lado.round() as i32,
                        );
                        caja_redondeada(img, &clip, &r, 0.5, tinta, tinta, 0.0);
                    }
                }
            }
        }
        Icono::Deshacer | Icono::Rehacer => {
            let mut puntos = arco(q(12.0, 13.0), s / 24.0 * 6.5, 200.0, 520.0);
            puntos.truncate(14);
            if icono == Icono::Rehacer {
                for p in puntos.iter_mut() {
                    p.0 = 2.0 * (x0 + s / 2.0) - p.0;
                }
            }
            trazo(img, &clip, &puntos, g, tinta, false);
            let inicio = puntos[0];
            let dir: f32 = if icono == Icono::Deshacer { -1.0 } else { 1.0 };
            let t = s / 24.0;
            triangulo(
                img,
                &clip,
                [
                    (inicio.0 + dir * 3.5 * t, inicio.1 - 4.0 * t),
                    (inicio.0 + dir * 3.5 * t, inicio.1 + 3.5 * t),
                    (inicio.0 - dir * 3.0 * t, inicio.1 + 1.0 * t),
                ],
                tinta,
            );
        }
        Icono::Compartir => {
            // Dos eslabones de cadena (enlace).
            let r = s / 24.0 * 3.2;
            let a = [
                q(4.5, 15.0),
                q(9.0, 10.5),
                q(12.0, 13.5),
                q(7.5, 18.0),
                q(4.5, 15.0),
            ];
            let b = [
                q(12.0, 10.5),
                q(16.5, 6.0),
                q(19.5, 9.0),
                q(15.0, 13.5),
                q(12.0, 10.5),
            ];
            trazo(img, &clip, &a, g * 1.1, tinta, false);
            trazo(img, &clip, &b, g * 1.1, tinta, false);
            linea(img, &clip, q(9.5, 14.5), q(14.5, 9.5), g * 1.1, tinta);
            let _ = r;
        }
        Icono::Imprimir => {
            let papel = [q(7.0, 9.0), q(7.0, 4.0), q(17.0, 4.0), q(17.0, 9.0)];
            trazo(img, &clip, &papel, g, tinta, false);
            let cuerpo = [
                q(7.0, 16.0),
                q(4.0, 16.0),
                q(4.0, 9.0),
                q(20.0, 9.0),
                q(20.0, 16.0),
                q(17.0, 16.0),
            ];
            trazo(img, &clip, &cuerpo, g, tinta, false);
            let salida = [
                q(7.0, 13.0),
                q(17.0, 13.0),
                q(17.0, 20.0),
                q(7.0, 20.0),
                q(7.0, 13.0),
            ];
            trazo(img, &clip, &salida, g, tinta, false);
        }
        Icono::Copiar => {
            let atras = [
                q(9.0, 6.0),
                q(9.0, 4.0),
                q(20.0, 4.0),
                q(20.0, 15.0),
                q(18.0, 15.0),
            ];
            trazo(img, &clip, &atras, g, tinta, false);
            let delante = [
                q(4.0, 9.0),
                q(15.0, 9.0),
                q(15.0, 20.0),
                q(4.0, 20.0),
                q(4.0, 9.0),
            ];
            trazo(img, &clip, &delante, g, tinta, false);
        }
        Icono::Guardar | Icono::GuardarComo => {
            let cuerpo = [
                q(4.0, 4.0),
                q(16.5, 4.0),
                q(20.0, 7.5),
                q(20.0, 20.0),
                q(4.0, 20.0),
                q(4.0, 4.0),
            ];
            trazo(img, &clip, &cuerpo, g, tinta, false);
            let tapa = [q(8.0, 4.0), q(8.0, 9.0), q(15.0, 9.0), q(15.0, 4.0)];
            trazo(img, &clip, &tapa, g, tinta, false);
            if icono == Icono::GuardarComo {
                // Puntos suspensivos: «guardar como…».
                for x in [8.5, 12.0, 15.5] {
                    circulo(img, &clip, q(x, 15.5), s / 24.0 * 1.3, tinta);
                }
            } else {
                let etiqueta = [q(8.0, 20.0), q(8.0, 14.0), q(16.0, 14.0), q(16.0, 20.0)];
                trazo(img, &clip, &etiqueta, g, tinta, false);
            }
        }
        Icono::Cerrar => {
            linea(img, &clip, q(6.0, 6.0), q(18.0, 18.0), g * 1.1, tinta);
            linea(img, &clip, q(18.0, 6.0), q(6.0, 18.0), g * 1.1, tinta);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn todos_los_iconos_dibujan_algo_dentro_de_su_caja() {
        let rot = Rotulador::default();
        let todos = [
            Icono::Lapiz,
            Icono::Linea,
            Icono::Flecha,
            Icono::Rectangulo,
            Icono::Marcador,
            Icono::Texto,
            Icono::Numerada,
            Icono::Censurar,
            Icono::Deshacer,
            Icono::Rehacer,
            Icono::Compartir,
            Icono::Imprimir,
            Icono::Copiar,
            Icono::Guardar,
            Icono::GuardarComo,
            Icono::Cerrar,
        ];
        let fondo = [36, 32, 32, 255];
        let mut tira = Imagen::nueva(24 * todos.len() as i32 * 2, 48, fondo);
        for (i, icono) in todos.iter().enumerate() {
            let caja = Rect::nuevo(i as i32 * 48, 0, 48, 48);
            dibujar(
                &mut tira,
                &caja,
                *icono,
                [240, 240, 240, 255],
                [0, 230, 255, 255],
                &rot,
            );
            let pintados = (0..48)
                .flat_map(|y| (0..48).map(move |x| (x, y)))
                .filter(|&(x, y)| tira.pixel(caja.x + x, y) != fondo)
                .count();
            assert!(pintados > 30, "{icono:?} no dibuja nada");
        }
        if let Some(carpeta) = std::env::var_os("ENCUADRE_CAPTURAS_UI") {
            let _ = std::fs::create_dir_all(&carpeta);
            std::fs::write(
                std::path::Path::new(&carpeta).join("rs-iconos.png"),
                tira.a_png().unwrap(),
            )
            .unwrap();
        }
    }
}
