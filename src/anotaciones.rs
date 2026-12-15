//! Anotaciones sobre la captura: lápiz, marcador, línea, flecha, rectángulo, texto y flechas
//! numeradas («pasos») con su texto.
//!
//! Las formas se dibujan en Rust puro con suavizado de bordes (cobertura por distancia), para que
//! el resultado sea idéntico en pantalla y en la imagen final, y se pueda probar píxel a píxel.
//! Los textos se rasterizan con GDI una vez y se guardan como máscaras de opacidad.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DRAW_TEXT_FORMAT, DT_CALCRECT, DT_CENTER, DT_EXPANDTABS,
    DT_NOPREFIX, DT_SINGLELINE, DT_WORDBREAK, DeleteDC, DeleteObject, DrawTextW, FW_BOLD,
    FW_NORMAL, FW_SEMIBOLD, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::core::w;

use crate::captura::cabecera_32;
use crate::geometria::{Punto, Rect};
use crate::imagen::Imagen;
use crate::texto::Ancho;

/// Color en BGRA.
pub type Color = [u8; 4];

pub const ROJO: Color = [46, 50, 232, 255];
pub const BLANCO: Color = [255, 255, 255, 255];
pub const TINTA: Color = [32, 32, 32, 255];
pub const GRIS_BORDE: Color = [190, 190, 190, 255];
pub const AMARILLO: Color = [0, 230, 255, 255];

/// Colores de la paleta rápida (BGRA) con su nombre.
pub const PALETA: [(Color, &str); 10] = [
    (ROJO, "Rojo"),
    ([0, 140, 255, 255], "Naranja"),
    (AMARILLO, "Amarillo"),
    ([80, 190, 40, 255], "Verde"),
    ([230, 200, 30, 255], "Turquesa"),
    ([230, 110, 30, 255], "Azul"),
    ([200, 60, 150, 255], "Morado"),
    ([160, 90, 240, 255], "Rosa"),
    ([20, 20, 20, 255], "Negro"),
    (BLANCO, "Blanco"),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Anotacion {
    Lapiz {
        puntos: Vec<Punto>,
        color: Color,
        grosor: f32,
    },
    /// Resaltador: trazo ancho que tiñe sin tapar (mezcla «multiplicar»).
    Marcador {
        puntos: Vec<Punto>,
        color: Color,
        grosor: f32,
    },
    Linea {
        desde: Punto,
        hasta: Punto,
        color: Color,
        grosor: f32,
    },
    /// La punta está en `hasta`.
    Flecha {
        desde: Punto,
        hasta: Punto,
        color: Color,
        grosor: f32,
    },
    Rectangulo {
        desde: Punto,
        hasta: Punto,
        color: Color,
        grosor: f32,
    },
    /// `pos` es la esquina superior izquierda; `\n` separa líneas.
    Texto {
        pos: Punto,
        texto: String,
        color: Color,
        tamano: i32,
    },
    /// Flecha numerada: el número va en `desde` (si `desde == hasta`, solo el número).
    /// El número no se guarda: es su orden entre los pasos, así al borrar uno se renumeran solos.
    Paso {
        desde: Punto,
        hasta: Punto,
        texto: String,
        color: Color,
        grosor: f32,
    },
}

impl Anotacion {
    pub fn desplazada(&self, dx: i32, dy: i32) -> Anotacion {
        let m = |p: &Punto| (p.0 + dx, p.1 + dy);
        let mut a = self.clone();
        match &mut a {
            Anotacion::Lapiz { puntos, .. } | Anotacion::Marcador { puntos, .. } => {
                for p in puntos.iter_mut() {
                    *p = m(p);
                }
            }
            Anotacion::Linea { desde, hasta, .. }
            | Anotacion::Flecha { desde, hasta, .. }
            | Anotacion::Rectangulo { desde, hasta, .. }
            | Anotacion::Paso { desde, hasta, .. } => {
                *desde = m(desde);
                *hasta = m(hasta);
            }
            Anotacion::Texto { pos, .. } => *pos = m(pos),
        }
        a
    }

    /// Mientras se arrastra: el lápiz y el marcador añaden puntos; las formas mueven su extremo.
    pub fn arrastrar_a(&mut self, p: Punto) {
        match self {
            Anotacion::Lapiz { puntos, .. } | Anotacion::Marcador { puntos, .. } => {
                // Ignorar puntos casi iguales al anterior (trazos más ligeros).
                if puntos
                    .last()
                    .is_none_or(|u| (u.0 - p.0).abs() + (u.1 - p.1).abs() >= 2)
                {
                    puntos.push(p);
                }
            }
            Anotacion::Linea { hasta, .. }
            | Anotacion::Flecha { hasta, .. }
            | Anotacion::Rectangulo { hasta, .. }
            | Anotacion::Paso { hasta, .. } => *hasta = p,
            Anotacion::Texto { .. } => {}
        }
    }

    /// Origen del arrastre (para las restricciones con Mayús).
    pub fn origen(&self) -> Option<Punto> {
        match self {
            Anotacion::Linea { desde, .. }
            | Anotacion::Flecha { desde, .. }
            | Anotacion::Rectangulo { desde, .. }
            | Anotacion::Paso { desde, .. } => Some(*desde),
            _ => None,
        }
    }

    /// Demasiado pequeña para dejarla (un clic sin arrastrar).
    pub fn es_minima(&self, minimo: i32) -> bool {
        let corta =
            |d: &Punto, h: &Punto| (d.0 - h.0).pow(2) + (d.1 - h.1).pow(2) < minimo * minimo;
        match self {
            // Un clic con el lápiz o el marcador deja un punto.
            Anotacion::Lapiz { puntos, .. } | Anotacion::Marcador { puntos, .. } => {
                puntos.is_empty()
            }
            Anotacion::Linea { desde, hasta, .. } | Anotacion::Flecha { desde, hasta, .. } => {
                corta(desde, hasta)
            }
            Anotacion::Rectangulo { desde, hasta, .. } => {
                (desde.0 - hasta.0).abs() < minimo / 2 || (desde.1 - hasta.1).abs() < minimo / 2
            }
            Anotacion::Texto { texto, .. } => texto.trim().is_empty(),
            Anotacion::Paso { .. } => false,
        }
    }

    pub fn color(&self) -> Color {
        match self {
            Anotacion::Lapiz { color, .. }
            | Anotacion::Marcador { color, .. }
            | Anotacion::Linea { color, .. }
            | Anotacion::Flecha { color, .. }
            | Anotacion::Rectangulo { color, .. }
            | Anotacion::Texto { color, .. }
            | Anotacion::Paso { color, .. } => *color,
        }
    }

    fn firma(&self, numero: usize) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        std::mem::discriminant(self).hash(&mut h);
        numero.hash(&mut h);
        self.color().hash(&mut h);
        match self {
            Anotacion::Lapiz { puntos, grosor, .. }
            | Anotacion::Marcador { puntos, grosor, .. } => {
                puntos.hash(&mut h);
                grosor.to_bits().hash(&mut h);
            }
            Anotacion::Linea {
                desde,
                hasta,
                grosor,
                ..
            }
            | Anotacion::Flecha {
                desde,
                hasta,
                grosor,
                ..
            }
            | Anotacion::Rectangulo {
                desde,
                hasta,
                grosor,
                ..
            } => {
                (desde, hasta, grosor.to_bits()).hash(&mut h);
            }
            Anotacion::Texto {
                pos, texto, tamano, ..
            } => (pos, texto, tamano).hash(&mut h),
            Anotacion::Paso {
                desde,
                hasta,
                grosor,
                ..
            } => (desde, hasta, grosor.to_bits()).hash(&mut h),
        }
        h.finish()
    }
}

/// Dónde se muestran los textos de los pasos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModoTextos {
    /// En una etiqueta al lado de cada número.
    JuntoAlNumero,
    /// En un recuadro en una esquina libre de la selección.
    Leyenda,
}

/// Tamaños fijos (números, etiquetas), proporcionales a los ppp del monitor.
#[derive(Clone, Copy, Debug)]
pub struct Estilo {
    pub radio: f32,
    pub texto_px: i32,
    pub numero_px: i32,
    pub ancho_texto: i32,
    pub escala: f32,
}

impl Estilo {
    pub fn con_escala(escala: f32) -> Self {
        Self {
            radio: 13.0 * escala,
            texto_px: (15.0 * escala).round() as i32,
            numero_px: (15.0 * escala).round() as i32,
            ancho_texto: (300.0 * escala).round() as i32,
            escala,
        }
    }

    fn px(&self, v: f32) -> i32 {
        (v * self.escala).round() as i32
    }

    /// Radio del número de un paso: crece con el grosor elegido.
    pub fn radio_paso(&self, grosor: f32) -> f32 {
        self.radio.max(grosor * 2.8)
    }
}

// ---------- Textos (máscaras de opacidad) ----------

/// Texto rasterizado: solo opacidad (0–255) por píxel.
pub struct Mascara {
    pub ancho: i32,
    pub alto: i32,
    pub alfa: Vec<u8>,
}

/// Cómo se coloca el texto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Disposicion {
    /// Una línea centrada (números de los pasos).
    Linea,
    /// Párrafo que se parte al llegar al ancho indicado (etiquetas de los pasos).
    Parrafo(i32),
    /// Varias líneas (separadas por `\n`), alineadas a la izquierda, sin partir (texto libre).
    Lineas,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct ClaveTexto {
    texto: String,
    px: i32,
    peso: i32,
    disposicion: Disposicion,
}

/// Rasteriza textos con GDI y los guarda en caché.
#[derive(Default)]
pub struct Rotulador {
    cache: RefCell<HashMap<ClaveTexto, Rc<Mascara>>>,
}

impl Rotulador {
    pub fn mascara(
        &self,
        texto: &str,
        px: i32,
        negrita: bool,
        disposicion: Disposicion,
    ) -> Rc<Mascara> {
        self.mascara_peso(
            texto,
            px,
            if negrita {
                FW_BOLD.0 as i32
            } else {
                FW_NORMAL.0 as i32
            },
            disposicion,
        )
    }

    pub fn mascara_peso(
        &self,
        texto: &str,
        px: i32,
        peso: i32,
        disposicion: Disposicion,
    ) -> Rc<Mascara> {
        let clave = ClaveTexto {
            texto: texto.to_string(),
            px,
            peso,
            disposicion,
        };
        if let Some(m) = self.cache.borrow().get(&clave) {
            return m.clone();
        }
        let m = Rc::new(rasterizar(texto, px, peso, disposicion));
        let mut cache = self.cache.borrow_mut();
        if cache.len() > 400 {
            cache.clear();
        }
        cache.insert(clave, m.clone());
        m
    }
}

fn rasterizar(texto: &str, px: i32, peso: i32, disposicion: Disposicion) -> Mascara {
    let (formato, ancho_max): (DRAW_TEXT_FORMAT, i32) = match disposicion {
        Disposicion::Linea => (DT_SINGLELINE | DT_NOPREFIX | DT_CENTER, 10_000),
        Disposicion::Parrafo(ancho) => (DT_WORDBREAK | DT_NOPREFIX, ancho),
        Disposicion::Lineas => (DT_NOPREFIX | DT_EXPANDTABS, 10_000),
    };
    unsafe {
        let dc = CreateCompatibleDC(None);
        let fuente = CreateFontW(
            -px,
            0,
            0,
            0,
            peso,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY, // escala de grises (no ClearType): sirve como opacidad
            0,
            w!("Segoe UI"),
        );
        let fuente_anterior = SelectObject(dc, fuente.into());
        // Una línea vacía al final también ocupa alto (para el cursor del texto).
        let base = if texto.is_empty() {
            " ".to_string()
        } else if texto.ends_with('\n') {
            format!("{texto} ")
        } else {
            texto.to_string()
        };
        let mut t = Ancho::nuevo(&base);
        let mut medida = RECT {
            left: 0,
            top: 0,
            right: ancho_max,
            bottom: 0,
        };
        DrawTextW(dc, t.sin_nulo(), &mut medida, formato | DT_CALCRECT);
        let ancho = (medida.right - medida.left).max(1) + 2;
        let alto = (medida.bottom - medida.top).max(1);

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut alfa = vec![0u8; (ancho * alto) as usize];
        if let Ok(mapa) = CreateDIBSection(
            Some(dc),
            &cabecera_32(ancho, alto),
            DIB_RGB_COLORS,
            &mut bits,
            None,
            0,
        ) {
            let anterior = SelectObject(dc, mapa.into());
            SetBkMode(dc, TRANSPARENT);
            SetTextColor(dc, COLORREF(0x00FF_FFFF));
            let mut r = RECT {
                left: 1,
                top: 0,
                right: ancho - 1,
                bottom: alto,
            };
            DrawTextW(dc, t.sin_nulo(), &mut r, formato);
            let px_bgra =
                std::slice::from_raw_parts(bits as *const u8, (ancho * alto * 4) as usize);
            for (i, p) in px_bgra.as_chunks::<4>().0.iter().enumerate() {
                alfa[i] = p[1]; // canal verde: blanco sobre negro = opacidad
            }
            SelectObject(dc, anterior);
            let _ = DeleteObject(mapa.into());
        }
        SelectObject(dc, fuente_anterior);
        let _ = DeleteObject(fuente.into());
        let _ = DeleteDC(dc);
        Mascara { ancho, alto, alfa }
    }
}

// ---------- Primitivas con suavizado ----------

pub type P = (f32, f32);

fn mezclar(img: &mut Imagen, x: i32, y: i32, color: Color, cobertura: f32) {
    if cobertura <= 0.0 {
        return;
    }
    let a = cobertura.min(1.0) * color[3] as f32 / 255.0;
    let i = ((y * img.ancho + x) * 4) as usize;
    for c in 0..3 {
        let fondo = img.datos[i + c] as f32;
        img.datos[i + c] = (fondo + (color[c] as f32 - fondo) * a).round() as u8;
    }
    img.datos[i + 3] = 255;
}

/// Mezcla «multiplicar» (resaltador): lo oscuro sigue oscuro y lo claro toma el color.
fn multiplicar(img: &mut Imagen, x: i32, y: i32, color: Color, cobertura: f32) {
    if cobertura <= 0.0 {
        return;
    }
    let a = cobertura.min(1.0);
    let i = ((y * img.ancho + x) * 4) as usize;
    for c in 0..3 {
        let fondo = img.datos[i + c] as f32;
        let teñido = fondo * color[c] as f32 / 255.0;
        img.datos[i + c] = (fondo + (teñido - fondo) * a).round() as u8;
    }
}

/// Recorre los píxeles de `caja` (recortada a `clip` y a la imagen) con su centro.
fn recorrer(
    img: &mut Imagen,
    clip: &Rect,
    caja: Rect,
    mut f: impl FnMut(&mut Imagen, i32, i32, P),
) {
    let r = caja.interseccion(clip).interseccion(&img.limites());
    for y in r.y..r.abajo() {
        for x in r.x..r.derecha() {
            f(img, x, y, (x as f32 + 0.5, y as f32 + 0.5));
        }
    }
}

pub fn caja_de(puntos: &[P], margen: f32) -> Rect {
    if puntos.is_empty() {
        return Rect::default();
    }
    let x0 = puntos.iter().map(|p| p.0).fold(f32::MAX, f32::min) - margen;
    let y0 = puntos.iter().map(|p| p.1).fold(f32::MAX, f32::min) - margen;
    let x1 = puntos.iter().map(|p| p.0).fold(f32::MIN, f32::max) + margen;
    let y1 = puntos.iter().map(|p| p.1).fold(f32::MIN, f32::max) + margen;
    Rect::nuevo(
        x0.floor() as i32,
        y0.floor() as i32,
        (x1 - x0).ceil() as i32 + 1,
        (y1 - y0).ceil() as i32 + 1,
    )
}

fn distancia_segmento(p: P, a: P, b: P) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let largo2 = dx * dx + dy * dy;
    let t = if largo2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / largo2).clamp(0.0, 1.0)
    };
    let (qx, qy) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    (qx * qx + qy * qy).sqrt()
}

/// Segmento grueso con extremos redondeados.
pub fn linea(img: &mut Imagen, clip: &Rect, a: P, b: P, grosor: f32, color: Color) {
    let medio = grosor / 2.0;
    recorrer(img, clip, caja_de(&[a, b], medio + 1.0), |img, x, y, p| {
        mezclar(img, x, y, color, medio - distancia_segmento(p, a, b) + 0.5);
    });
}

/// Trazo de varios segmentos (lápiz, marcador, rectángulo). La cobertura de todos los segmentos
/// se acumula (máximo) y se mezcla una sola vez: los cruces no se ven más oscuros.
pub fn trazo(
    img: &mut Imagen,
    clip: &Rect,
    puntos: &[P],
    grosor: f32,
    color: Color,
    resaltar: bool,
) {
    let medio = grosor / 2.0;
    let area = caja_de(puntos, medio + 1.0)
        .interseccion(clip)
        .interseccion(&img.limites());
    if area.vacio() {
        return;
    }
    let mut cobertura = vec![0f32; (area.ancho * area.alto) as usize];
    let segmentos: Vec<(P, P)> = if puntos.len() == 1 {
        vec![(puntos[0], puntos[0])]
    } else {
        puntos.windows(2).map(|w| (w[0], w[1])).collect()
    };
    for (a, b) in segmentos {
        let r = caja_de(&[a, b], medio + 1.0).interseccion(&area);
        for y in r.y..r.abajo() {
            for x in r.x..r.derecha() {
                let c = medio - distancia_segmento((x as f32 + 0.5, y as f32 + 0.5), a, b) + 0.5;
                let i = ((y - area.y) * area.ancho + (x - area.x)) as usize;
                if c > cobertura[i] {
                    cobertura[i] = c.min(1.0);
                }
            }
        }
    }
    for y in area.y..area.abajo() {
        for x in area.x..area.derecha() {
            let c = cobertura[((y - area.y) * area.ancho + (x - area.x)) as usize];
            if resaltar {
                multiplicar(img, x, y, color, c);
            } else {
                mezclar(img, x, y, color, c);
            }
        }
    }
}

/// Triángulo relleno (con borde suavizado).
pub fn triangulo(img: &mut Imagen, clip: &Rect, v: [P; 3], color: Color) {
    // Orientación positiva para que «dentro» sea distancia con signo positiva.
    let area = (v[1].0 - v[0].0) * (v[2].1 - v[0].1) - (v[1].1 - v[0].1) * (v[2].0 - v[0].0);
    let v = if area < 0.0 { [v[0], v[2], v[1]] } else { v };
    recorrer(img, clip, caja_de(&v, 1.0), |img, x, y, p| {
        let mut d = f32::MAX;
        for i in 0..3 {
            let (a, b) = (v[i], v[(i + 1) % 3]);
            let (ex, ey) = (b.0 - a.0, b.1 - a.1);
            let largo = (ex * ex + ey * ey).sqrt().max(1e-6);
            // Distancia con signo al lado (positiva hacia dentro).
            d = d.min(((p.1 - a.1) * -ex + (p.0 - a.0) * ey) / -largo);
        }
        mezclar(img, x, y, color, d + 0.5);
    });
}

pub fn circulo(img: &mut Imagen, clip: &Rect, c: P, radio: f32, color: Color) {
    recorrer(img, clip, caja_de(&[c], radio + 1.0), |img, x, y, p| {
        let d = ((p.0 - c.0).powi(2) + (p.1 - c.1).powi(2)).sqrt();
        mezclar(img, x, y, color, radio - d + 0.5);
    });
}

/// Rectángulo de esquinas redondeadas, relleno y con borde.
pub fn caja_redondeada(
    img: &mut Imagen,
    clip: &Rect,
    r: &Rect,
    radio: f32,
    relleno: Color,
    borde: Color,
    grosor: f32,
) {
    let (cx, cy) = (
        r.x as f32 + r.ancho as f32 / 2.0,
        r.y as f32 + r.alto as f32 / 2.0,
    );
    let (mx, my) = (r.ancho as f32 / 2.0 - radio, r.alto as f32 / 2.0 - radio);
    recorrer(img, clip, r.inflado(1), |img, x, y, p| {
        // Distancia con signo a la caja redondeada (negativa dentro).
        let (qx, qy) = ((p.0 - cx).abs() - mx, (p.1 - cy).abs() - my);
        let fuera = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
        let d = fuera + qx.max(qy).min(0.0) - radio;
        mezclar(img, x, y, borde, 0.5 - d);
        mezclar(img, x, y, relleno, 0.5 - (d + grosor));
    });
}

/// Pinta una máscara de texto con su esquina en (x, y).
pub fn pintar_mascara(img: &mut Imagen, clip: &Rect, m: &Mascara, x: i32, y: i32, color: Color) {
    recorrer(
        img,
        clip,
        Rect::nuevo(x, y, m.ancho, m.alto),
        |img, px, py, _| {
            let a = m.alfa[((py - y) * m.ancho + (px - x)) as usize];
            mezclar(img, px, py, color, a as f32 / 255.0);
        },
    );
}

// ---------- Geometría de cada anotación ----------

pub fn pf(p: Punto) -> P {
    (p.0 as f32, p.1 as f32)
}

/// Puntos de la flecha: fuste (a, b) y punta (triángulo). `recorte_inicio` deja el fuste fuera
/// del círculo del número.
pub fn geometria_flecha(
    desde: P,
    hasta: P,
    grosor: f32,
    recorte_inicio: f32,
) -> Option<(P, P, [P; 3])> {
    let (a, b) = (desde, hasta);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let largo = (dx * dx + dy * dy).sqrt();
    if largo <= recorte_inicio + 2.0 {
        return None;
    }
    let (ux, uy) = (dx / largo, dy / largo);
    let punta = (grosor * 4.5).max(10.0).min(largo * 0.6);
    let mitad = punta * 0.6;
    let base = (b.0 - ux * punta, b.1 - uy * punta);
    let tri = [
        (b.0 + ux * grosor * 0.3, b.1 + uy * grosor * 0.3),
        (base.0 - uy * mitad, base.1 + ux * mitad),
        (base.0 + uy * mitad, base.1 - ux * mitad),
    ];
    let inicio = (a.0 + ux * recorte_inicio, a.1 + uy * recorte_inicio);
    // El fuste termina dentro de la punta para que no se vea la unión.
    let fin = (base.0 + ux * punta * 0.3, base.1 + uy * punta * 0.3);
    Some((inicio, fin, tri))
}

/// Dibuja una flecha con un contorno claro fino (se ve sobre fondos oscuros y de su color).
pub fn flecha(
    img: &mut Imagen,
    clip: &Rect,
    desde: P,
    hasta: P,
    grosor: f32,
    color: Color,
    recorte: f32,
) {
    if let Some((a0, a1, tri)) = geometria_flecha(desde, hasta, grosor, recorte) {
        linea(img, clip, a0, a1, grosor + 2.0, contorno_de(color));
        linea(img, clip, a0, a1, grosor, color);
        triangulo(img, clip, tri, color);
    }
}

/// Color del contorno: blanco, o gris oscuro si el color es muy claro.
fn contorno_de(color: Color) -> Color {
    let luz = 0.114 * color[0] as f32 + 0.587 * color[1] as f32 + 0.299 * color[2] as f32;
    if luz > 200.0 {
        [60, 60, 60, 255]
    } else {
        BLANCO
    }
}

/// Etiqueta de un paso «junto al número»: al lado contrario de hacia donde apunta la flecha.
/// Si por ese lado se sale de `limites` (la selección), va al otro; y nunca queda fuera.
pub fn caja_etiqueta(
    desde: Punto,
    hasta: Punto,
    m: &Mascara,
    estilo: &Estilo,
    radio: f32,
    limites: Option<Rect>,
) -> Rect {
    let (rx, ry) = (estilo.px(8.0), estilo.px(4.0));
    let (ancho, alto) = (m.ancho + 2 * rx, m.alto + 2 * ry);
    let separacion = radio as i32 + estilo.px(6.0);
    let izquierda = desde.0 - separacion - ancho;
    let derecha = desde.0 + separacion;
    let mut x = if hasta.0 >= desde.0 {
        izquierda
    } else {
        derecha
    };
    let mut y = desde.1 - alto / 2;
    if let Some(l) = limites {
        let margen = estilo.px(4.0);
        let cabe = |x: i32| x >= l.x + margen && x + ancho <= l.derecha() - margen;
        if !cabe(x) {
            let otro = if x == izquierda { derecha } else { izquierda };
            if cabe(otro) {
                x = otro;
            }
        }
        x = x.clamp(
            l.x + margen,
            (l.derecha() - margen - ancho).max(l.x + margen),
        );
        y = y.clamp(l.y + margen, (l.abajo() - margen - alto).max(l.y + margen));
    }
    Rect::nuevo(x, y, ancho, alto)
}

/// Número dentro de un círculo de color con borde blanco.
#[allow(clippy::too_many_arguments)]
pub fn insignia(
    img: &mut Imagen,
    clip: &Rect,
    centro: Punto,
    numero: usize,
    radio: f32,
    color: Color,
    rot: &Rotulador,
    px: i32,
) {
    let c = pf(centro);
    circulo(img, clip, c, radio + 1.5, contorno_de(color));
    circulo(img, clip, c, radio, color);
    let tinta = if contorno_de(color) == BLANCO {
        BLANCO
    } else {
        TINTA
    };
    let m = rot.mascara(
        &numero.to_string(),
        px.max((radio * 1.1) as i32),
        true,
        Disposicion::Linea,
    );
    pintar_mascara(
        img,
        clip,
        &m,
        centro.0 - m.ancho / 2,
        centro.1 - m.alto / 2,
        tinta,
    );
}

/// Filas de la leyenda: número del paso, su color y su texto rasterizado.
type FilasLeyenda = Vec<(usize, Color, Rc<Mascara>)>;

/// Zona de un elemento dibujado y firma de su contenido.
pub type Caja = (Rect, u64);

/// Lo que se va a dibujar.
pub struct Escena<'a> {
    pub anotaciones: &'a [Anotacion],
    pub modo: ModoTextos,
    pub seleccion: Option<Rect>,
    pub estilo: Estilo,
    pub rotulos: &'a Rotulador,
}

impl Escena<'_> {
    fn mascara_etiqueta(&self, texto: &str) -> Rc<Mascara> {
        self.rotulos.mascara(
            texto,
            self.estilo.texto_px,
            false,
            Disposicion::Parrafo(self.estilo.ancho_texto),
        )
    }

    pub fn mascara_texto(&self, texto: &str, tamano: i32) -> Rc<Mascara> {
        self.rotulos
            .mascara_peso(texto, tamano, FW_SEMIBOLD.0 as i32, Disposicion::Lineas)
    }

    /// Pasos numerados en orden: (número, desde, hasta, texto, color, grosor).
    pub fn pasos(&self) -> impl Iterator<Item = (usize, Punto, Punto, &str, Color, f32)> {
        self.anotaciones
            .iter()
            .filter_map(|a| match a {
                Anotacion::Paso {
                    desde,
                    hasta,
                    texto,
                    color,
                    grosor,
                } => Some((*desde, *hasta, texto.as_str(), *color, *grosor)),
                _ => None,
            })
            .enumerate()
            .map(|(i, (d, h, t, c, g))| (i + 1, d, h, t, c, g))
    }

    /// Filas de la leyenda y su caja (en una esquina libre), si hay algún texto.
    fn leyenda(&self) -> Option<(Rect, FilasLeyenda)> {
        if self.modo != ModoTextos::Leyenda {
            return None;
        }
        let sel = self.seleccion?;
        let filas: FilasLeyenda = self
            .pasos()
            .filter(|p| !p.3.trim().is_empty())
            .map(|(n, _, _, t, c, _)| (n, c, self.mascara_etiqueta(t.trim())))
            .collect();
        if filas.is_empty() {
            return None;
        }
        let e = &self.estilo;
        let (margen, relleno, separacion) = (e.px(10.0), e.px(10.0), e.px(6.0));
        let diametro = (e.radio * 2.0) as i32;
        let ancho =
            filas.iter().map(|f| f.2.ancho).max().unwrap_or(0) + diametro + e.px(8.0) + 2 * relleno;
        let alto = filas.iter().map(|f| f.2.alto.max(diametro)).sum::<i32>()
            + separacion * (filas.len() as i32 - 1)
            + 2 * relleno;
        // Esquina que no tape ninguna anotación (abajo izquierda, abajo derecha, arriba izquierda,
        // arriba derecha); si todas tapan algo, abajo a la izquierda.
        let (izq, der) = (sel.x + margen, sel.derecha() - margen - ancho);
        let (arr, aba) = (sel.y + margen, sel.abajo() - margen - alto);
        let esquinas = [(izq, aba), (der, aba), (izq, arr), (der, arr)]
            .map(|(x, y)| Rect::nuevo(x, y, ancho, alto));
        let ocupadas = self.cajas_anotaciones();
        let caja = esquinas
            .iter()
            .find(|c| ocupadas.iter().all(|(o, _)| o.interseccion(c).vacio()))
            .copied()
            .unwrap_or(esquinas[0]);
        Some((caja, filas))
    }

    /// Caja de una anotación (sin la etiqueta de los pasos).
    pub fn caja(&self, a: &Anotacion) -> Rect {
        match a {
            Anotacion::Lapiz { puntos, grosor, .. }
            | Anotacion::Marcador { puntos, grosor, .. } => caja_de(
                &puntos.iter().map(|p| pf(*p)).collect::<Vec<_>>(),
                grosor / 2.0 + 2.0,
            ),
            Anotacion::Linea {
                desde,
                hasta,
                grosor,
                ..
            }
            | Anotacion::Rectangulo {
                desde,
                hasta,
                grosor,
                ..
            } => caja_de(&[pf(*desde), pf(*hasta)], grosor / 2.0 + 2.0),
            Anotacion::Flecha {
                desde,
                hasta,
                grosor,
                ..
            } => caja_de(&[pf(*desde), pf(*hasta)], grosor * 3.0 + 4.0),
            Anotacion::Texto {
                pos, texto, tamano, ..
            } => {
                let m = self.mascara_texto(texto, *tamano);
                Rect::nuevo(pos.0, pos.1, m.ancho, m.alto).inflado(1)
            }
            Anotacion::Paso {
                desde,
                hasta,
                grosor,
                ..
            } => caja_de(
                &[pf(*desde), pf(*hasta)],
                grosor * 3.0 + self.estilo.radio_paso(*grosor) + 4.0,
            ),
        }
    }

    /// Cajas de todo lo que se dibuja, con una firma de su contenido (número, texto…).
    /// Si una caja aparece, desaparece o cambia de firma, hay que repintar esa zona.
    pub fn cajas(&self) -> Vec<Caja> {
        let mut cajas = self.cajas_anotaciones();
        if let Some((caja, filas)) = self.leyenda() {
            let mut h = std::hash::DefaultHasher::new();
            for f in &filas {
                (f.0, f.1, f.2.ancho, f.2.alto).hash(&mut h);
            }
            self.pasos().map(|p| p.3).collect::<Vec<_>>().hash(&mut h);
            cajas.push((caja.inflado(2), h.finish()));
        }
        cajas
    }

    /// Cajas de las anotaciones y etiquetas (sin la leyenda).
    fn cajas_anotaciones(&self) -> Vec<Caja> {
        let mut cajas = Vec::new();
        let mut n = 0;
        for a in self.anotaciones {
            if let Anotacion::Paso {
                desde,
                hasta,
                texto,
                grosor,
                ..
            } = a
            {
                n += 1;
                if self.modo == ModoTextos::JuntoAlNumero && !texto.trim().is_empty() {
                    let m = self.mascara_etiqueta(texto.trim());
                    let radio = self.estilo.radio_paso(*grosor);
                    let mut h = std::hash::DefaultHasher::new();
                    (texto.trim(), desde, hasta, a.color()).hash(&mut h);
                    cajas.push((
                        caja_etiqueta(*desde, *hasta, &m, &self.estilo, radio, self.seleccion)
                            .inflado(2),
                        h.finish(),
                    ));
                }
            }
            cajas.push((self.caja(a), a.firma(n)));
        }
        cajas
    }

    /// Dibuja todas las anotaciones, solo dentro de `clip`.
    pub fn dibujar(&self, img: &mut Imagen, clip: &Rect) {
        let e = &self.estilo;
        let mut n = 0;
        for a in self.anotaciones {
            if self.caja(a).interseccion(clip).vacio() && !matches!(a, Anotacion::Paso { .. }) {
                continue;
            }
            match a {
                Anotacion::Lapiz {
                    puntos,
                    color,
                    grosor,
                } => trazo(
                    img,
                    clip,
                    &puntos.iter().map(|p| pf(*p)).collect::<Vec<_>>(),
                    *grosor,
                    *color,
                    false,
                ),
                Anotacion::Marcador {
                    puntos,
                    color,
                    grosor,
                } => trazo(
                    img,
                    clip,
                    &puntos.iter().map(|p| pf(*p)).collect::<Vec<_>>(),
                    *grosor,
                    *color,
                    true,
                ),
                Anotacion::Linea {
                    desde,
                    hasta,
                    color,
                    grosor,
                } => linea(img, clip, pf(*desde), pf(*hasta), *grosor, *color),
                Anotacion::Flecha {
                    desde,
                    hasta,
                    color,
                    grosor,
                } => flecha(img, clip, pf(*desde), pf(*hasta), *grosor, *color, 0.0),
                Anotacion::Rectangulo {
                    desde,
                    hasta,
                    color,
                    grosor,
                } => {
                    let (a, b) = (pf(*desde), pf(*hasta));
                    let esquinas = [a, (b.0, a.1), b, (a.0, b.1), a];
                    trazo(img, clip, &esquinas, *grosor, *color, false);
                }
                Anotacion::Texto {
                    pos,
                    texto,
                    color,
                    tamano,
                } => {
                    if !texto.is_empty() {
                        let m = self.mascara_texto(texto, *tamano);
                        pintar_mascara(img, clip, &m, pos.0, pos.1, *color);
                    }
                }
                Anotacion::Paso {
                    desde,
                    hasta,
                    texto,
                    color,
                    grosor,
                } => {
                    n += 1;
                    let radio = e.radio_paso(*grosor);
                    flecha(img, clip, pf(*desde), pf(*hasta), *grosor, *color, radio);
                    insignia(
                        img,
                        clip,
                        *desde,
                        n,
                        radio,
                        *color,
                        self.rotulos,
                        e.numero_px,
                    );
                    if self.modo == ModoTextos::JuntoAlNumero && !texto.trim().is_empty() {
                        let m = self.mascara_etiqueta(texto.trim());
                        let caja = caja_etiqueta(*desde, *hasta, &m, e, radio, self.seleccion);
                        caja_redondeada(
                            img,
                            clip,
                            &caja,
                            e.px(6.0) as f32,
                            BLANCO,
                            *color,
                            2.0 * e.escala,
                        );
                        pintar_mascara(
                            img,
                            clip,
                            &m,
                            caja.x + e.px(8.0),
                            caja.y + e.px(4.0),
                            TINTA,
                        );
                    }
                }
            }
        }
        if let Some((caja, filas)) = self.leyenda() {
            caja_redondeada(
                img,
                clip,
                &caja,
                e.px(8.0) as f32,
                BLANCO,
                GRIS_BORDE,
                1.5 * e.escala,
            );
            let relleno = e.px(10.0);
            let diametro = (e.radio * 2.0) as i32;
            let mut y = caja.y + relleno;
            for (numero, color, m) in filas {
                let alto = m.alto.max(diametro);
                let centro = (caja.x + relleno + diametro / 2, y + diametro / 2);
                insignia(
                    img,
                    clip,
                    centro,
                    numero,
                    e.radio,
                    color,
                    self.rotulos,
                    e.numero_px,
                );
                pintar_mascara(
                    img,
                    clip,
                    &m,
                    caja.x + relleno + diametro + e.px(8.0),
                    y + (diametro - m.alto).max(0) / 2,
                    TINTA,
                );
                y += alto + e.px(6.0);
            }
        }
    }

    /// Índice (entre los pasos) del número que hay en `p`, si lo hay (el de encima).
    pub fn paso_en(&self, p: Punto) -> Option<usize> {
        self.pasos()
            .filter(|(_, d, _, _, _, g)| {
                let r = self.estilo.radio_paso(*g) + 3.0;
                ((p.0 - d.0).pow(2) + (p.1 - d.1).pow(2)) as f32 <= r * r
            })
            .map(|(n, ..)| n - 1)
            .last()
    }

    /// Índice en `anotaciones` del texto que hay en `p` (el de encima).
    pub fn texto_en(&self, p: Punto) -> Option<usize> {
        self.anotaciones
            .iter()
            .enumerate()
            .rev()
            .filter(|(_, a)| {
                matches!(a, Anotacion::Texto { .. }) && self.caja(a).inflado(4).contiene(p)
            })
            .map(|(i, _)| i)
            .next()
    }

    /// Cursor de escritura al final del texto `indice` (posición x, y y alto de línea).
    pub fn cursor_texto(&self, indice: usize) -> Option<Rect> {
        let Some(Anotacion::Texto {
            pos, texto, tamano, ..
        }) = self.anotaciones.get(indice)
        else {
            return None;
        };
        let total = self.mascara_texto(texto, *tamano);
        let ultima = texto.rsplit('\n').next().unwrap_or("");
        let linea = self.mascara_texto(if ultima.is_empty() { " " } else { ultima }, *tamano);
        let ancho = if ultima.is_empty() {
            1
        } else {
            linea.ancho - 1
        };
        Some(Rect::nuevo(
            pos.0 + ancho,
            pos.1 + total.alto - linea.alto,
            (self.estilo.escala * 2.0).round() as i32,
            linea.alto,
        ))
    }
}

/// Zonas que cambiaron entre dos listas de cajas (las que no están igual en ambas).
pub fn cajas_cambiadas(antes: &[Caja], despues: &[Caja]) -> Vec<Rect> {
    let mut v: Vec<Rect> = antes
        .iter()
        .filter(|c| !despues.contains(c))
        .map(|c| c.0)
        .collect();
    v.extend(despues.iter().filter(|c| !antes.contains(c)).map(|c| c.0));
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const FONDO: Color = [240, 240, 240, 255];

    fn lienzo() -> Imagen {
        Imagen::nueva(400, 300, FONDO)
    }

    fn rojizo(p: Color) -> bool {
        p[2] > 180 && p[1] < 110 && p[0] < 110
    }

    fn escena<'a>(
        a: &'a [Anotacion],
        rot: &'a Rotulador,
        modo: ModoTextos,
        sel: Option<Rect>,
    ) -> Escena<'a> {
        Escena {
            anotaciones: a,
            modo,
            seleccion: sel,
            estilo: Estilo::con_escala(1.0),
            rotulos: rot,
        }
    }

    fn paso(desde: Punto, hasta: Punto, texto: &str) -> Anotacion {
        Anotacion::Paso {
            desde,
            hasta,
            texto: texto.into(),
            color: ROJO,
            grosor: 4.0,
        }
    }

    #[test]
    fn linea_suavizada() {
        let mut img = lienzo();
        let todo = img.limites();
        linea(&mut img, &todo, (10.0, 50.5), (200.0, 50.5), 4.0, ROJO);
        assert_eq!(img.pixel(100, 50), ROJO);
        assert_eq!(img.pixel(100, 60), FONDO);
        let borde = img.pixel(100, 52); // a 2 px del centro: cobertura parcial
        assert!(borde[0] < FONDO[0] && borde[0] > ROJO[0], "{borde:?}");
    }

    #[test]
    fn el_clip_limita_el_dibujo() {
        let mut img = lienzo();
        linea(
            &mut img,
            &Rect::nuevo(0, 0, 50, 300),
            (10.0, 50.0),
            (200.0, 50.0),
            4.0,
            ROJO,
        );
        assert!(rojizo(img.pixel(30, 50)));
        assert_eq!(img.pixel(100, 50), FONDO);
    }

    #[test]
    fn la_flecha_tiene_punta_en_el_destino() {
        let mut img = lienzo();
        let rot = Rotulador::default();
        let a = [Anotacion::Flecha {
            desde: (50, 150),
            hasta: (300, 150),
            color: ROJO,
            grosor: 4.0,
        }];
        let todo = img.limites();
        escena(&a, &rot, ModoTextos::JuntoAlNumero, None).dibujar(&mut img, &todo);
        assert!(rojizo(img.pixel(295, 150)), "punta");
        assert!(
            rojizo(img.pixel(286, 156)),
            "la punta es más ancha que el fuste"
        );
        assert!(!rojizo(img.pixel(150, 156)), "el fuste es fino");
        assert!(rojizo(img.pixel(150, 150)));
    }

    #[test]
    fn el_marcador_resalta_sin_tapar_el_texto() {
        let mut img = lienzo();
        img.rellenar(&Rect::nuevo(100, 95, 40, 10), [0, 0, 0, 255]); // «texto» negro
        let rot = Rotulador::default();
        let a = [Anotacion::Marcador {
            puntos: vec![(50, 100), (160, 100), (200, 100)],
            color: AMARILLO,
            grosor: 20.0,
        }];
        let todo = img.limites();
        escena(&a, &rot, ModoTextos::JuntoAlNumero, None).dibujar(&mut img, &todo);
        assert_eq!(
            img.pixel(110, 100),
            [0, 0, 0, 255],
            "el texto negro sigue negro"
        );
        let fondo = img.pixel(70, 100);
        assert!(
            fondo[0] < 30 && fondo[1] > 200 && fondo[2] > 230,
            "el fondo claro se vuelve amarillo: {fondo:?}"
        );
        // El punto de unión de dos segmentos no queda más oscuro que el resto.
        assert_eq!(img.pixel(160, 100), img.pixel(180, 100));
    }

    #[test]
    fn lapiz_rectangulo_y_texto() {
        let mut img = lienzo();
        let rot = Rotulador::default();
        let azul = PALETA[5].0;
        let a = [
            Anotacion::Lapiz {
                puntos: vec![(20, 20), (60, 40), (90, 20)],
                color: azul,
                grosor: 3.0,
            },
            Anotacion::Rectangulo {
                desde: (150, 150),
                hasta: (250, 220),
                color: ROJO,
                grosor: 4.0,
            },
            Anotacion::Texto {
                pos: (20, 200),
                texto: "Hola\nmundo".into(),
                color: azul,
                tamano: 24,
            },
        ];
        let e = escena(&a, &rot, ModoTextos::JuntoAlNumero, None);
        let todo = img.limites();
        e.dibujar(&mut img, &todo);
        assert_eq!(img.pixel(60, 40), azul);
        assert!(
            rojizo(img.pixel(200, 150)) && rojizo(img.pixel(150, 185)),
            "bordes del rectángulo"
        );
        assert_eq!(img.pixel(200, 185), FONDO, "el rectángulo es solo contorno");
        let caja_texto = e.caja(&a[2]);
        assert!(caja_texto.alto > 50, "dos líneas");
        assert_eq!(e.texto_en((30, 210)), Some(2));
        let cursor = e.cursor_texto(2).unwrap();
        assert!(cursor.y > 200 + 20, "el cursor está en la segunda línea");
    }

    #[test]
    fn los_pasos_se_numeran_en_orden_y_llevan_su_texto() {
        let rot = Rotulador::default();
        let anotaciones = vec![
            paso((150, 60), (250, 60), "Abrir menú"),
            Anotacion::Flecha {
                desde: (10, 10),
                hasta: (50, 50),
                color: ROJO,
                grosor: 4.0,
            },
            paso((100, 160), (100, 160), ""),
        ];
        let e = escena(&anotaciones, &rot, ModoTextos::JuntoAlNumero, None);
        let numeros: Vec<usize> = e.pasos().map(|p| p.0).collect();
        assert_eq!(numeros, vec![1, 2]);
        assert_eq!(e.paso_en((103, 158)), Some(1));
        assert_eq!(e.paso_en((150, 110)), None);

        let mut img = lienzo();
        let todo = img.limites();
        e.dibujar(&mut img, &todo);
        assert!(rojizo(img.pixel(150, 60 - 10)), "círculo del número");
        let m = rot.mascara("Abrir menú", 15, false, Disposicion::Parrafo(300));
        let etiqueta = caja_etiqueta(
            (150, 60),
            (250, 60),
            &m,
            &Estilo::con_escala(1.0),
            13.0,
            None,
        );
        assert!(etiqueta.derecha() < 150);
        assert_eq!(img.pixel(etiqueta.x + 4, etiqueta.y + 3), BLANCO);
    }

    #[test]
    fn la_etiqueta_cambia_de_lado_y_no_se_sale() {
        let rot = Rotulador::default();
        let e = Estilo::con_escala(1.0);
        let m = rot.mascara("Hola", 15, false, Disposicion::Parrafo(300));
        assert!(caja_etiqueta((100, 50), (300, 50), &m, &e, 13.0, None).derecha() <= 100);
        assert!(caja_etiqueta((100, 50), (0, 50), &m, &e, 13.0, None).x >= 100);
        let sel = Rect::nuevo(20, 20, 600, 400);
        let r = caja_etiqueta((40, 22), (300, 50), &m, &e, 13.0, Some(sel));
        assert!(r.x > 40, "cambia de lado");
        assert_eq!(sel.interseccion(&r), r);
    }

    #[test]
    fn la_leyenda_busca_una_esquina_libre() {
        let rot = Rotulador::default();
        let sel = Rect::nuevo(0, 0, 800, 400);
        let anotaciones = vec![paso((40, 370), (40, 370), "Uno")];
        let (caja, filas) = escena(&anotaciones, &rot, ModoTextos::Leyenda, Some(sel))
            .leyenda()
            .unwrap();
        assert_eq!(
            (caja.derecha(), caja.abajo()),
            (790, 390),
            "abajo a la izquierda está ocupada"
        );
        assert_eq!(filas.len(), 1);
        assert!(
            escena(&anotaciones, &rot, ModoTextos::JuntoAlNumero, Some(sel))
                .leyenda()
                .is_none()
        );
    }

    #[test]
    fn cambiar_un_texto_cambia_las_cajas() {
        let rot = Rotulador::default();
        let mut anotaciones = vec![paso((200, 100), (300, 100), "uno")];
        let cajas = |a: &[Anotacion]| escena(a, &rot, ModoTextos::JuntoAlNumero, None).cajas();
        let antes = cajas(&anotaciones);
        if let Anotacion::Paso { texto, .. } = &mut anotaciones[0] {
            *texto = "uno más largo".into();
        }
        let despues = cajas(&anotaciones);
        assert!(!cajas_cambiadas(&antes, &despues).is_empty());
        assert!(cajas_cambiadas(&despues, &despues).is_empty());
    }

    #[test]
    fn textos_largos_se_parten_en_lineas() {
        let rot = Rotulador::default();
        let corto = rot.mascara("Hola", 15, false, Disposicion::Parrafo(120));
        let largo = rot.mascara(
            "Este texto es bastante más largo que el ancho permitido",
            15,
            false,
            Disposicion::Parrafo(120),
        );
        assert!(largo.ancho <= 124);
        assert!(largo.alto >= corto.alto * 2);
    }

    #[test]
    fn arrastrar_y_desplazar() {
        let mut l = Anotacion::Lapiz {
            puntos: vec![(0, 0)],
            color: ROJO,
            grosor: 3.0,
        };
        l.arrastrar_a((1, 0)); // demasiado cerca: se ignora
        l.arrastrar_a((10, 0));
        assert_eq!(
            l,
            Anotacion::Lapiz {
                puntos: vec![(0, 0), (10, 0)],
                color: ROJO,
                grosor: 3.0
            }
        );
        assert!(!l.es_minima(10));
        let f = Anotacion::Flecha {
            desde: (0, 0),
            hasta: (3, 3),
            color: ROJO,
            grosor: 3.0,
        };
        assert!(f.es_minima(10));
        assert_eq!(
            f.desplazada(5, -1),
            Anotacion::Flecha {
                desde: (5, -1),
                hasta: (8, 2),
                color: ROJO,
                grosor: 3.0
            }
        );
    }
}
