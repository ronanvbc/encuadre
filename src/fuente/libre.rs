//! Textos en Linux: la fuente «sans» del sistema (la que indica fontconfig, p. ej. Ubuntu Sans o
//! DejaVu Sans), leída con ttf-parser y rasterizada con ab_glyph_rasterizer (con suavizado).
//! Las fuentes variables se ajustan al peso pedido.

use std::path::PathBuf;
use std::sync::OnceLock;

use ab_glyph_rasterizer::{Point, Rasterizer, point};
use ttf_parser::{Face, GlyphId, OutlineBuilder, Tag};

use crate::anotaciones::{Disposicion, Mascara};

struct Fuentes {
    normal: Face<'static>,
    seminegrita: Face<'static>,
    negrita: Face<'static>,
}

static FUENTES: OnceLock<Option<Fuentes>> = OnceLock::new();

/// Archivo de la fuente que fontconfig elige para un patrón («sans-serif», «sans-serif:bold»).
fn archivo(patron: &str) -> Option<PathBuf> {
    let salida = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", patron])
        .output()
        .ok()?;
    let ruta = PathBuf::from(String::from_utf8(salida.stdout).ok()?.trim());
    ruta.is_file().then_some(ruta)
}

/// Fuentes conocidas por si no hay fontconfig.
const RESPALDO: [&str; 4] = [
    "/usr/share/fonts/truetype/ubuntu/UbuntuSans[wdth,wght].ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
];

fn cargar(ruta: &PathBuf, peso: f32) -> Option<Face<'static>> {
    // Se cargan una vez y duran todo el programa.
    let datos: &'static [u8] = Box::leak(std::fs::read(ruta).ok()?.into_boxed_slice());
    let mut f = Face::parse(datos, 0).ok()?;
    // En una fuente variable elige el peso; en una fija no hace nada.
    let _ = f.set_variation(Tag::from_bytes(b"wght"), peso);
    Some(f)
}

/// Pasa el contorno de una letra al rasterizador (en píxeles, con el eje Y hacia abajo).
struct Trazador<'a> {
    r: &'a mut Rasterizer,
    escala: f32,
    origen: (f32, f32),
    ultimo: Point,
    inicio: Point,
}

impl Trazador<'_> {
    fn p(&self, x: f32, y: f32) -> Point {
        point(
            self.origen.0 + x * self.escala,
            self.origen.1 - y * self.escala,
        )
    }
}

impl OutlineBuilder for Trazador<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.ultimo = self.p(x, y);
        self.inicio = self.ultimo;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.p(x, y);
        self.r.draw_line(self.ultimo, p);
        self.ultimo = p;
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (c, p) = (self.p(x1, y1), self.p(x, y));
        self.r.draw_quad(self.ultimo, c, p);
        self.ultimo = p;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (c1, c2, p) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
        self.r.draw_cubic(self.ultimo, c1, c2, p);
        self.ultimo = p;
    }
    fn close(&mut self) {
        if self.ultimo != self.inicio {
            self.r.draw_line(self.ultimo, self.inicio);
        }
        self.ultimo = self.inicio;
    }
}

/// Dibuja una letra con su línea base en `(x, base)`, sumando su opacidad a la máscara.
fn dibujar_letra(fuente: &Face, id: GlyphId, escala: f32, (x, base): (f32, f32), m: &mut Mascara) {
    let (ancho, alto) = (m.ancho, m.alto);
    let Some(caja) = fuente.glyph_bounding_box(id) else {
        return;
    };
    let x0 = (x + caja.x_min as f32 * escala).floor();
    let y0 = (base - caja.y_max as f32 * escala).floor();
    let w = (x + caja.x_max as f32 * escala).ceil() - x0 + 1.0;
    let h = (base - caja.y_min as f32 * escala).ceil() - y0 + 1.0;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let mut r = Rasterizer::new(w as usize, h as usize);
    let mut t = Trazador {
        r: &mut r,
        escala,
        origen: (x - x0, base - y0),
        ultimo: point(0.0, 0.0),
        inicio: point(0.0, 0.0),
    };
    if fuente.outline_glyph(id, &mut t).is_none() {
        return;
    }
    r.for_each_pixel_2d(|gx, gy, cobertura| {
        let (px, py) = (x0 as i32 + gx as i32, y0 as i32 + gy as i32);
        if px >= 0 && py >= 0 && px < ancho && py < alto {
            let i = (py * ancho + px) as usize;
            m.alfa[i] = m.alfa[i].max((cobertura * 255.0).round().min(255.0) as u8);
        }
    });
}

fn fuentes() -> Option<&'static Fuentes> {
    FUENTES
        .get_or_init(|| {
            let normal = archivo("sans-serif")
                .or_else(|| RESPALDO.iter().map(PathBuf::from).find(|r| r.is_file()))?;
            let negrita = archivo("sans-serif:bold").unwrap_or_else(|| normal.clone());
            let seminegrita = archivo("sans-serif:semibold").unwrap_or_else(|| negrita.clone());
            Some(Fuentes {
                normal: cargar(&normal, 400.0)?,
                seminegrita: cargar(&seminegrita, 600.0).or_else(|| cargar(&normal, 600.0))?,
                negrita: cargar(&negrita, 700.0).or_else(|| cargar(&normal, 700.0))?,
            })
        })
        .as_ref()
}

/// Separa el texto en líneas según la disposición (partiendo por palabras si hay ancho máximo).
fn lineas(texto: &str, disposicion: Disposicion, medir: impl Fn(&str) -> f32) -> Vec<String> {
    match disposicion {
        Disposicion::Linea => vec![texto.replace('\n', " ")],
        Disposicion::Lineas => texto.split('\n').map(|l| l.replace('\t', "    ")).collect(),
        Disposicion::Parrafo(ancho) => {
            let ancho = ancho as f32;
            let mut v = Vec::new();
            for parrafo in texto.split('\n') {
                let mut actual = String::new();
                for palabra in parrafo.split(' ') {
                    let prueba = if actual.is_empty() {
                        palabra.to_string()
                    } else {
                        format!("{actual} {palabra}")
                    };
                    if medir(&prueba) <= ancho || actual.is_empty() {
                        actual = prueba;
                    } else {
                        v.push(std::mem::take(&mut actual));
                        actual = palabra.to_string();
                    }
                    // Una palabra más larga que el ancho se parte por letras.
                    while medir(&actual) > ancho && actual.chars().count() > 1 {
                        let mut corte = String::new();
                        for c in actual.chars() {
                            if medir(&format!("{corte}{c}")) > ancho && !corte.is_empty() {
                                break;
                            }
                            corte.push(c);
                        }
                        actual = actual[corte.len()..].to_string();
                        v.push(corte);
                    }
                }
                v.push(actual);
            }
            v
        }
    }
}

pub fn rasterizar(texto: &str, px: i32, peso: i32, disposicion: Disposicion) -> Mascara {
    let alto_vacio = px.max(1) * 13 / 10;
    let Some(f) = fuentes() else {
        crate::rutas::error("No se encontró ninguna fuente: los textos no se verán");
        return Mascara {
            ancho: 1,
            alto: alto_vacio,
            alfa: vec![0; alto_vacio as usize],
        };
    };
    let fuente = match peso {
        p if p >= 700 => &f.negrita,
        p if p >= 600 => &f.seminegrita,
        _ => &f.normal,
    };
    // `px` es el tamaño del «em» (como en GDI), no la altura de la línea.
    let escala = px as f32 / fuente.units_per_em() as f32;
    let letra = |c: char| fuente.glyph_index(c).unwrap_or(GlyphId(0));
    let avance = |id: GlyphId| fuente.glyph_hor_advance(id).unwrap_or(0) as f32 * escala;
    let medir = |linea: &str| linea.chars().map(|c| avance(letra(c))).sum::<f32>();
    let mut filas = lineas(
        if texto.is_empty() { " " } else { texto },
        disposicion,
        medir,
    );
    if filas.is_empty() {
        filas.push(String::new());
    }
    let ascenso = fuente.ascender() as f32 * escala;
    let alto_linea = ((fuente.ascender() - fuente.descender()) as f32 * escala).ceil() as i32;
    let ancho = filas
        .iter()
        .map(|l| medir(l).ceil() as i32)
        .max()
        .unwrap_or(0)
        .max(1)
        + 2;
    let alto = (alto_linea * filas.len() as i32).max(1);
    let mut m = Mascara {
        ancho,
        alto,
        alfa: vec![0u8; (ancho * alto) as usize],
    };
    for (n, fila) in filas.iter().enumerate() {
        let base = n as f32 * alto_linea as f32 + ascenso;
        let mut x = 1.0;
        for c in fila.chars() {
            let id = letra(c);
            dibujar_letra(fuente, id, escala, (x, base), &mut m);
            x += avance(id);
        }
    }
    m
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn partir_por_palabras_y_por_letras() {
        let medir = |s: &str| s.chars().count() as f32 * 10.0;
        assert_eq!(
            lineas("uno dos tres", Disposicion::Parrafo(75), medir),
            vec!["uno dos", "tres"]
        );
        assert_eq!(
            lineas("abcdefghij", Disposicion::Parrafo(40), medir),
            vec!["abcd", "efgh", "ij"]
        );
        assert_eq!(lineas("a\nb", Disposicion::Lineas, medir), vec!["a", "b"]);
        assert_eq!(
            lineas("a\n", Disposicion::Lineas, medir),
            vec!["a", ""],
            "línea vacía al final"
        );
        assert_eq!(lineas("a\nb", Disposicion::Linea, medir), vec!["a b"]);
    }

    #[test]
    fn el_texto_se_dibuja_con_la_fuente_del_sistema() {
        let m = rasterizar("Hola", 20, 400, Disposicion::Linea);
        assert!(m.ancho > 30 && m.alto >= 20, "{}×{}", m.ancho, m.alto);
        assert!(
            m.alfa.iter().filter(|a| **a > 128).count() > 40,
            "hay píxeles de texto"
        );
        let negrita = rasterizar("Hola", 20, 700, Disposicion::Linea);
        let tinta = |m: &Mascara| m.alfa.iter().map(|a| *a as u32).sum::<u32>();
        assert!(tinta(&negrita) > tinta(&m), "la negrita es más gruesa");
        let dos = rasterizar("Hola\n", 20, 400, Disposicion::Lineas);
        assert!(
            dos.alto >= m.alto * 2 - 2,
            "la línea vacía final ocupa alto"
        );
    }
}
