//! Cuadro «Textos de los pasos» dibujado dentro de la superposición (para los sistemas sin
//! cuadro nativo, como Linux). Una fila por número con su campo de texto, la casilla de la
//! leyenda y los botones Aceptar y Cancelar. Lo que se escribe se ve en la captura al momento.

use crate::geometria::{Punto, Rect};

/// Parte del cuadro bajo el puntero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParteCuadro {
    Campo(usize),
    Leyenda,
    Aceptar,
    Cancelar,
}

/// Estado del cuadro: textos en edición, campo con el foco y casilla de la leyenda.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CuadroPasos {
    pub textos: Vec<String>,
    pub foco: usize,
    pub leyenda: bool,
}

/// Medidas a 96 ppp.
pub const ANCHO: i32 = 500;
pub const CABECERA: i32 = 56;
pub const FILA: i32 = 42;
pub const ALTO_CAMPO: i32 = 32;
pub const DIAMETRO: i32 = 28;
pub const MARGEN: i32 = 16;
pub const CASILLA: i32 = 32;
pub const BOTONES: i32 = 52;
pub const ANCHO_BOTON: i32 = 104;

impl CuadroPasos {
    #[cfg_attr(windows, allow(dead_code))] // Windows usa el cuadro nativo
    pub fn nuevo(textos: Vec<String>, foco: usize, leyenda: bool) -> Self {
        let foco = foco.min(textos.len().saturating_sub(1));
        Self {
            textos,
            foco,
            leyenda,
        }
    }

    /// Tamaño a 96 ppp.
    pub fn tamano(&self) -> (i32, i32) {
        (
            ANCHO,
            CABECERA + self.textos.len() as i32 * FILA + CASILLA + BOTONES + MARGEN / 2,
        )
    }

    /// Rectángulos de cada parte, con el cuadro en `caja` y la escala `px`.
    pub fn partes(&self, caja: &Rect, px: impl Fn(i32) -> i32) -> Vec<(ParteCuadro, Rect)> {
        let x_campo = caja.x + px(MARGEN + DIAMETRO + 12);
        let ancho_campo = caja.derecha() - px(MARGEN) - x_campo;
        let mut v: Vec<(ParteCuadro, Rect)> = (0..self.textos.len())
            .map(|i| {
                let y = caja.y + px(CABECERA + i as i32 * FILA) + (px(FILA) - px(ALTO_CAMPO)) / 2;
                (
                    ParteCuadro::Campo(i),
                    Rect::nuevo(x_campo, y, ancho_campo, px(ALTO_CAMPO)),
                )
            })
            .collect();
        let y_casilla = caja.y + px(CABECERA + self.textos.len() as i32 * FILA);
        v.push((
            ParteCuadro::Leyenda,
            Rect::nuevo(
                caja.x + px(MARGEN),
                y_casilla,
                caja.ancho - 2 * px(MARGEN),
                px(CASILLA),
            ),
        ));
        let y_botones = caja.abajo() - px(MARGEN) - px(36);
        let x_cancelar = caja.derecha() - px(MARGEN) - px(ANCHO_BOTON);
        v.push((
            ParteCuadro::Aceptar,
            Rect::nuevo(
                x_cancelar - px(8) - px(ANCHO_BOTON),
                y_botones,
                px(ANCHO_BOTON),
                px(36),
            ),
        ));
        v.push((
            ParteCuadro::Cancelar,
            Rect::nuevo(x_cancelar, y_botones, px(ANCHO_BOTON), px(36)),
        ));
        v
    }

    pub fn parte_en(&self, caja: &Rect, px: impl Fn(i32) -> i32, p: Punto) -> Option<ParteCuadro> {
        self.partes(caja, px)
            .into_iter()
            .find(|(_, r)| r.contiene(p))
            .map(|(parte, _)| parte)
    }

    /// Siguiente campo (o anterior), dando la vuelta.
    pub fn mover_foco(&mut self, atras: bool) {
        let n = self.textos.len().max(1);
        self.foco = if atras {
            (self.foco + n - 1) % n
        } else {
            (self.foco + 1) % n
        };
    }

    /// Añade texto al campo con el foco (una sola línea: los saltos pasan a espacios).
    pub fn escribir(&mut self, texto: &str) {
        if let Some(t) = self.textos.get_mut(self.foco) {
            t.extend(
                texto
                    .chars()
                    .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
                    .filter(|c| *c as u32 >= 0x20),
            );
        }
    }

    pub fn borrar(&mut self) {
        if let Some(t) = self.textos.get_mut(self.foco) {
            t.pop();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn partes_dentro_del_cuadro_y_sin_solaparse() {
        let c = CuadroPasos::nuevo(vec!["a".into(), String::new(), "c".into()], 9, false);
        assert_eq!(c.foco, 2, "el foco se ajusta al último campo");
        let (ancho, alto) = c.tamano();
        let caja = Rect::nuevo(100, 50, ancho, alto);
        let partes = c.partes(&caja, |v| v);
        assert_eq!(partes.len(), 6);
        for (i, (_, a)) in partes.iter().enumerate() {
            assert_eq!(caja.interseccion(a), *a, "{i} dentro del cuadro");
            for (_, b) in &partes[i + 1..] {
                assert!(a.interseccion(b).vacio(), "{a:?} y {b:?} no se solapan");
            }
        }
        let campo = partes[1].1;
        assert_eq!(
            c.parte_en(&caja, |v| v, campo.centro()),
            Some(ParteCuadro::Campo(1))
        );
    }

    #[test]
    fn escribir_borrar_y_mover_el_foco() {
        let mut c = CuadroPasos::nuevo(vec![String::new(), String::new()], 0, false);
        c.escribir("Hola\nmundo");
        c.borrar();
        assert_eq!(c.textos[0], "Hola mund");
        c.mover_foco(false);
        assert_eq!(c.foco, 1);
        c.mover_foco(false);
        assert_eq!(c.foco, 0, "da la vuelta");
        c.mover_foco(true);
        assert_eq!(c.foco, 1);
    }
}
