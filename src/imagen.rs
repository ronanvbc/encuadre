//! Imagen en memoria (BGRA de 8 bits, filas de arriba abajo) y sus operaciones.

use crate::geometria::Rect;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imagen {
    pub ancho: i32,
    pub alto: i32,
    /// Píxeles en orden B, G, R, A; `ancho * 4` bytes por fila.
    pub datos: Vec<u8>,
}

impl Imagen {
    pub fn nueva(ancho: i32, alto: i32, bgra: [u8; 4]) -> Self {
        let datos = bgra.repeat((ancho.max(0) * alto.max(0)) as usize);
        Self { ancho, alto, datos }
    }

    pub fn limites(&self) -> Rect {
        Rect::nuevo(0, 0, self.ancho, self.alto)
    }

    fn indice(&self, x: i32, y: i32) -> usize {
        ((y * self.ancho + x) * 4) as usize
    }

    pub fn pixel(&self, x: i32, y: i32) -> [u8; 4] {
        let i = self.indice(x, y);
        [
            self.datos[i],
            self.datos[i + 1],
            self.datos[i + 2],
            self.datos[i + 3],
        ]
    }

    pub fn poner_pixel(&mut self, x: i32, y: i32, bgra: [u8; 4]) {
        let i = self.indice(x, y);
        self.datos[i..i + 4].copy_from_slice(&bgra);
    }

    /// Rellena un rectángulo (recortado a la imagen) con un color.
    pub fn rellenar(&mut self, r: &Rect, bgra: [u8; 4]) {
        let r = r.interseccion(&self.limites());
        for y in r.y..r.abajo() {
            for x in r.x..r.derecha() {
                self.poner_pixel(x, y, bgra);
            }
        }
    }

    /// Copia de una zona (recortada a la imagen).
    pub fn recortar(&self, zona: &Rect) -> Imagen {
        let r = zona.interseccion(&self.limites());
        let mut datos = Vec::with_capacity((r.ancho * r.alto * 4).max(0) as usize);
        for y in r.y..r.abajo() {
            let i = self.indice(r.x, y);
            datos.extend_from_slice(&self.datos[i..i + (r.ancho * 4) as usize]);
        }
        Imagen {
            ancho: r.ancho,
            alto: r.alto,
            datos,
        }
    }

    /// Pega otra imagen con su esquina en (x, y); lo que sobresale se descarta.
    pub fn pegar(&mut self, otra: &Imagen, x: i32, y: i32) {
        let destino = Rect::nuevo(x, y, otra.ancho, otra.alto).interseccion(&self.limites());
        for fila in destino.y..destino.abajo() {
            let origen = otra.indice(destino.x - x, fila - y);
            let i = self.indice(destino.x, fila);
            let n = (destino.ancho * 4) as usize;
            self.datos[i..i + n].copy_from_slice(&otra.datos[origen..origen + n]);
        }
    }

    /// Copia redimensionada (vecino más cercano), p. ej. si la captura y los monitores no miden igual.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn escalada(&self, ancho: i32, alto: i32) -> Imagen {
        let mut nueva = Imagen::nueva(ancho, alto, [0, 0, 0, 255]);
        if self.ancho <= 0 || self.alto <= 0 {
            return nueva;
        }
        for y in 0..alto {
            let sy = (y as i64 * self.alto as i64 / alto as i64) as i32;
            for x in 0..ancho {
                let sx = (x as i64 * self.ancho as i64 / ancho as i64) as i32;
                nueva.poner_pixel(x, y, self.pixel(sx, sy));
            }
        }
        nueva
    }

    /// Copia la zona `zona` de otra imagen del mismo tamaño, en la misma posición.
    pub fn copiar_zona(&mut self, otra: &Imagen, zona: &Rect) {
        let r = zona
            .interseccion(&self.limites())
            .interseccion(&otra.limites());
        for y in r.y..r.abajo() {
            let i = self.indice(r.x, y);
            let j = otra.indice(r.x, y);
            let n = (r.ancho * 4) as usize;
            self.datos[i..i + n].copy_from_slice(&otra.datos[j..j + n]);
        }
    }

    /// Censura: sustituye la zona por bloques del color medio de cada bloque.
    /// Los bloques se alinean con la esquina de la zona; los del borde pueden ser menores.
    /// Es irreversible: en la imagen solo queda el color medio, no los píxeles originales.
    pub fn pixelar(&mut self, zona: &Rect, bloque: i32) -> Rect {
        let zona = zona.interseccion(&self.limites());
        let bloque = bloque.max(1);
        let mut by = zona.y;
        while by < zona.abajo() {
            let alto = bloque.min(zona.abajo() - by);
            let mut bx = zona.x;
            while bx < zona.derecha() {
                let ancho = bloque.min(zona.derecha() - bx);
                let celda = Rect::nuevo(bx, by, ancho, alto);
                let medio = self.color_medio(&celda);
                self.rellenar(&celda, medio);
                bx += bloque;
            }
            by += bloque;
        }
        zona
    }

    fn color_medio(&self, r: &Rect) -> [u8; 4] {
        let mut suma = [0u64; 3];
        for y in r.y..r.abajo() {
            for x in r.x..r.derecha() {
                let p = self.pixel(x, y);
                for c in 0..3 {
                    suma[c] += p[c] as u64;
                }
            }
        }
        let n = (r.ancho as u64 * r.alto as u64).max(1);
        [
            (suma[0] / n) as u8,
            (suma[1] / n) as u8,
            (suma[2] / n) as u8,
            255,
        ]
    }

    /// Versión oscurecida (para el fondo de la superposición).
    pub fn oscurecer_en(&self, destino: &mut [u8], zona: &Rect) {
        let r = zona.interseccion(&self.limites());
        for y in r.y..r.abajo() {
            let i = self.indice(r.x, y);
            for k in i..i + (r.ancho * 4) as usize {
                destino[k] = if k % 4 == 3 { 255 } else { self.datos[k] / 2 };
            }
        }
    }

    /// Codifica la imagen como PNG (RGB, sin transparencia).
    pub fn a_png(&self) -> Result<Vec<u8>, String> {
        let mut rgb = Vec::with_capacity((self.ancho * self.alto * 3) as usize);
        for p in self.datos.as_chunks::<4>().0 {
            rgb.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        let mut salida = Vec::new();
        {
            let mut codificador =
                png::Encoder::new(&mut salida, self.ancho as u32, self.alto as u32);
            codificador.set_color(png::ColorType::Rgb);
            codificador.set_depth(png::BitDepth::Eight);
            let mut escritor = codificador.write_header().map_err(|e| e.to_string())?;
            escritor.write_image_data(&rgb).map_err(|e| e.to_string())?;
        }
        Ok(salida)
    }

    /// Mapa de bits independiente del dispositivo (CF_DIB del portapapeles):
    /// BITMAPINFOHEADER + píxeles de 24 bits, filas de abajo arriba alineadas a 4 bytes.
    #[cfg(windows)]
    pub fn a_dib24(&self) -> Vec<u8> {
        let paso = ((self.ancho * 3 + 3) & !3) as usize;
        let tamano = paso * self.alto as usize;
        let mut dib = Vec::with_capacity(40 + tamano);
        dib.extend_from_slice(&40u32.to_le_bytes()); // biSize
        dib.extend_from_slice(&self.ancho.to_le_bytes()); // biWidth
        dib.extend_from_slice(&self.alto.to_le_bytes()); // biHeight > 0: de abajo arriba
        dib.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        dib.extend_from_slice(&24u16.to_le_bytes()); // biBitCount
        dib.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        dib.extend_from_slice(&(tamano as u32).to_le_bytes()); // biSizeImage
        dib.extend_from_slice(&[0u8; 16]); // resolución y paleta
        for y in (0..self.alto).rev() {
            let inicio = dib.len();
            let i = self.indice(0, y);
            for p in self.datos[i..i + (self.ancho * 4) as usize]
                .as_chunks::<4>()
                .0
            {
                dib.extend_from_slice(&p[..3]);
            }
            dib.resize(inicio + paso, 0);
        }
        dib
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const NEGRO: [u8; 4] = [0, 0, 0, 255];
    const BLANCO: [u8; 4] = [255, 255, 255, 255];

    fn tablero(ancho: i32, alto: i32) -> Imagen {
        let mut img = Imagen::nueva(ancho, alto, NEGRO);
        for y in 0..alto {
            for x in 0..ancho {
                if (x + y) % 2 == 1 {
                    img.poner_pixel(x, y, BLANCO);
                }
            }
        }
        img
    }

    #[test]
    fn cada_bloque_toma_el_color_medio() {
        let mut img = tablero(16, 16);
        img.pixelar(&img.limites(), 8);
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(img.pixel(x, y), [127, 127, 127, 255]);
            }
        }
    }

    #[test]
    fn pixelar_no_toca_fuera_de_la_zona_y_borra_el_detalle() {
        let mut img = tablero(40, 40);
        let original = img.clone();
        let zona = img.pixelar(&Rect::nuevo(8, 8, 16, 16), 8);
        assert_eq!(zona, Rect::nuevo(8, 8, 16, 16));
        let mut colores = std::collections::HashSet::new();
        for y in 8..24 {
            for x in 8..24 {
                colores.insert(img.pixel(x, y));
            }
        }
        assert_eq!(colores.len(), 1, "el tablero desaparece: un único gris");
        assert_eq!(img.pixel(0, 0), original.pixel(0, 0));
        assert_eq!(img.pixel(39, 0), original.pixel(39, 0));
    }

    #[test]
    fn los_bloques_del_borde_pueden_ser_menores() {
        let mut img = Imagen::nueva(10, 4, [0, 0, 255, 255]); // rojo
        img.rellenar(&Rect::nuevo(8, 0, 2, 4), [255, 0, 0, 255]); // franja azul
        img.pixelar(&img.limites(), 4);
        assert_eq!(img.pixel(7, 3), [0, 0, 255, 255]);
        assert_eq!(img.pixel(9, 0), [255, 0, 0, 255]);
    }

    #[test]
    fn la_zona_se_recorta_a_la_imagen() {
        let mut img = tablero(20, 20);
        assert_eq!(
            img.pixelar(&Rect::nuevo(10, -50, 500, 60), 4),
            Rect::nuevo(10, 0, 10, 10)
        );
    }

    #[test]
    fn recortar_y_pegar_son_inversos() {
        let img = tablero(30, 20);
        let trozo = img.recortar(&Rect::nuevo(5, 3, 10, 7));
        assert_eq!((trozo.ancho, trozo.alto), (10, 7));
        assert_eq!(trozo.pixel(0, 0), img.pixel(5, 3));
        let mut otra = Imagen::nueva(30, 20, [9, 9, 9, 255]);
        otra.pegar(&trozo, 5, 3);
        assert_eq!(otra.recortar(&Rect::nuevo(5, 3, 10, 7)), trozo);
        assert_eq!(otra.pixel(0, 0), [9, 9, 9, 255]);
    }

    #[test]
    fn png_se_decodifica_igual() {
        let mut img = tablero(7, 5);
        img.poner_pixel(0, 0, [10, 20, 30, 255]);
        let png = img.a_png().unwrap();
        let mut lector = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut buf = vec![0; lector.output_buffer_size().unwrap()];
        let info = lector.next_frame(&mut buf).unwrap();
        assert_eq!(
            (info.width, info.height, info.color_type),
            (7, 5, png::ColorType::Rgb)
        );
        assert_eq!(&buf[..3], &[30, 20, 10]); // RGB
    }

    #[test]
    #[cfg(windows)]
    fn dib24_tiene_cabecera_relleno_y_filas_invertidas() {
        let mut img = Imagen::nueva(3, 2, BLANCO);
        img.poner_pixel(0, 1, [1, 2, 3, 255]); // fila de abajo
        let dib = img.a_dib24();
        assert_eq!(dib.len(), 40 + 12 * 2); // 3 px * 3 bytes = 9 -> 12
        assert_eq!(&dib[0..4], &40u32.to_le_bytes());
        assert_eq!(&dib[14..16], &24u16.to_le_bytes());
        assert_eq!(&dib[40..43], &[1, 2, 3]); // primera fila guardada = última de la imagen
        assert_eq!(&dib[49..52], &[0, 0, 0]); // relleno
    }

    #[test]
    fn oscurecer_divide_a_la_mitad() {
        let img = Imagen::nueva(2, 1, [200, 100, 50, 255]);
        let mut destino = vec![0u8; 8];
        img.oscurecer_en(&mut destino, &img.limites());
        assert_eq!(destino, vec![100, 50, 25, 255, 100, 50, 25, 255]);
    }
}
