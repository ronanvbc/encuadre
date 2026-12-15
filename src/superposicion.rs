//! Superposición de captura: la pantalla congelada y oscurecida; el usuario elige el área
//! (y la mueve o redimensiona), la anota, censura zonas y decide qué hacer con ella.
//!
//! La lógica (`Superposicion`) no depende de la ventana: se prueba dibujando en memoria.
//! Capas: `trabajo` (captura con censuras) + anotaciones = `vista`, que es lo que se pinta y
//! lo que se entrega. Al cambiar algo solo se recomponen las zonas afectadas.

use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleBitmap,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject,
    DrawTextW, EndPaint, FW_SEMIBOLD, FillRect, FrameRect, HBITMAP, HDC, HFONT, InvalidateRect,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY, SelectObject, SetBkMode, SetDIBitsToDevice,
    SetTextColor, TRANSPARENT,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VK_BACK, VK_CONTROL, VK_ESCAPE, VK_RETURN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CS_DBLCLKS, CreateWindowExW, DefWindowProcW, GWLP_USERDATA, GetCursorPos,
    GetWindowLongPtrW, GetWindowRect, IDC_CROSS, IDC_HAND, IDC_IBEAM, IDC_SIZEALL, IDC_SIZENESW,
    IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, KillTimer, LoadCursorW, PostMessageW, RegisterClassExW,
    SW_HIDE, SW_SHOW, SetCursor, SetForegroundWindow, SetTimer, SetWindowLongPtrW, ShowWindow,
    WM_CHAR, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_RBUTTONUP,
    WM_SETCURSOR, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use crate::anotaciones::{
    AMARILLO, Anotacion, Color, Escena, Estilo, ModoTextos, PALETA, ROJO, Rotulador,
    caja_redondeada, cajas_cambiadas, circulo,
};
use crate::captura::cabecera_32;
use crate::geometria::{
    Punto, Rect, Zona, dentro_de, monitor_de, posicion_barra, posicion_etiqueta, redimensionar,
    restringir_45, restringir_cuadrado, zona_en,
};
use crate::iconos::{self, Icono};
use crate::imagen::Imagen;
use crate::pasos::{self, WM_PASO_TEXTO, WM_PASOS_CERRADO, WM_PASOS_LEYENDA};
use crate::texto::Ancho;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accion {
    Copiar,
    /// Guardado rápido en Imágenes\Encuadre.
    Guardar,
    GuardarComo,
    Imprimir,
    /// Subir a Google Drive y copiar un enlace para compartir.
    Compartir,
}

/// Lo que la superposición entrega a la aplicación al terminar.
pub struct Resultado {
    pub imagen: Imagen,
    pub accion: Accion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Herramienta {
    Lapiz,
    Linea,
    Flecha,
    Rectangulo,
    /// Resaltador.
    Marcador,
    Texto,
    /// Flecha numerada: 1, 2, 3… con un texto por número.
    Paso,
    Censurar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Boton {
    Herramienta(Herramienta),
    Color,
    Deshacer,
    Rehacer,
    Accion(Accion),
    Cerrar,
}

/// Botón, icono, nombre y atajo.
type Info = (Boton, Option<Icono>, &'static str, &'static str);

const HERRAMIENTAS: [Info; 11] = [
    (
        Boton::Herramienta(Herramienta::Lapiz),
        Some(Icono::Lapiz),
        "Lápiz",
        "L",
    ),
    (
        Boton::Herramienta(Herramienta::Linea),
        Some(Icono::Linea),
        "Línea",
        "I",
    ),
    (
        Boton::Herramienta(Herramienta::Flecha),
        Some(Icono::Flecha),
        "Flecha",
        "F",
    ),
    (
        Boton::Herramienta(Herramienta::Rectangulo),
        Some(Icono::Rectangulo),
        "Rectángulo",
        "R",
    ),
    (
        Boton::Herramienta(Herramienta::Marcador),
        Some(Icono::Marcador),
        "Marcador (resaltar)",
        "M",
    ),
    (
        Boton::Herramienta(Herramienta::Texto),
        Some(Icono::Texto),
        "Texto",
        "T",
    ),
    (
        Boton::Herramienta(Herramienta::Paso),
        Some(Icono::Numerada),
        "Flechas numeradas (pasos)",
        "N",
    ),
    (
        Boton::Herramienta(Herramienta::Censurar),
        Some(Icono::Censurar),
        "Censurar (pixelar)",
        "P",
    ),
    (Boton::Color, None, "Color y grosor", "C"),
    (Boton::Deshacer, Some(Icono::Deshacer), "Deshacer", "Ctrl+Z"),
    (Boton::Rehacer, Some(Icono::Rehacer), "Rehacer", "Ctrl+Y"),
];

const ACCIONES: [Info; 6] = [
    (
        Boton::Accion(Accion::Compartir),
        Some(Icono::Compartir),
        "Compartir enlace (Google Drive)",
        "Ctrl+D",
    ),
    (
        Boton::Accion(Accion::Imprimir),
        Some(Icono::Imprimir),
        "Imprimir",
        "Ctrl+P",
    ),
    (
        Boton::Accion(Accion::Copiar),
        Some(Icono::Copiar),
        "Copiar",
        "Ctrl+C",
    ),
    (
        Boton::Accion(Accion::Guardar),
        Some(Icono::Guardar),
        "Guardar en Imágenes\\Encuadre",
        "Ctrl+S",
    ),
    (
        Boton::Accion(Accion::GuardarComo),
        Some(Icono::GuardarComo),
        "Guardar como…",
        "Ctrl+Mayús+S",
    ),
    (Boton::Cerrar, Some(Icono::Cerrar), "Cerrar", "Esc"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arrastre {
    Ninguno,
    /// `movido`: hasta que el ratón no se mueve unos píxeles, la selección anterior se conserva
    /// (así un clic o un doble clic dentro de la selección no la pierden).
    Seleccionando {
        inicio: Punto,
        movido: bool,
    },
    MoviendoSeleccion {
        inicio: Punto,
        original: Rect,
    },
    Redimensionando {
        zona: Zona,
        inicio: Punto,
        original: Rect,
    },
    Censurando(Punto, Punto),
    /// Dibujando la anotación `indice` (la última).
    Dibujando(usize),
    MoviendoPaso {
        indice: usize,
        inicio: Punto,
        ultimo: Punto,
    },
}

/// Lo que se puede deshacer y rehacer.
#[derive(Clone)]
enum Cambio {
    Censura {
        zona: Rect,
        antes: Imagen,
        despues: Imagen,
    },
    Agregar {
        indice: usize,
        anotacion: Anotacion,
    },
    Quitar {
        indice: usize,
        anotacion: Anotacion,
    },
    Movida {
        indice: usize,
        dx: i32,
        dy: i32,
    },
    Editar {
        indice: usize,
        antes: Anotacion,
        despues: Anotacion,
    },
}

/// Elemento de la paleta de colores.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ElementoPaleta {
    Color(usize),
    Grosor(usize),
    MasColores,
}

/// Respuesta a un evento: qué debe hacer la ventana.
#[derive(Debug, PartialEq, Eq)]
pub enum Orden {
    Nada,
    Repintar,
    Terminar(Accion),
    Cerrar,
    /// Abrir el cuadro de textos de los pasos con el foco en el paso indicado.
    Pasos {
        foco: usize,
    },
    /// Abrir el selector de color de Windows.
    MasColores,
    /// Pegar el texto del portapapeles en el texto que se está escribiendo.
    Pegar,
    /// Repintar y quitar el aviso temporal (p. ej. «Grosor: 6 px») al cabo de un momento.
    Aviso,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Puntero {
    Cruz,
    Mano,
    Mover,
    Texto,
    NorteSur,
    EsteOeste,
    NoroesteSureste,
    NoresteSuroeste,
}

/// Grosores rápidos de la paleta (a 96 ppp): normal, marcador y tamaño de texto.
const GROSORES: [f32; 3] = [2.0, 4.0, 8.0];
const GROSORES_MARCADOR: [f32; 3] = [10.0, 18.0, 28.0];
const TAMANOS_TEXTO: [f32; 3] = [16.0, 24.0, 36.0];

/// Mapa de bits de Windows con acceso directo a sus píxeles.
struct Dib {
    mapa: HBITMAP,
    bits: *mut u8,
}

impl Dib {
    fn nuevo(ancho: i32, alto: i32) -> windows::core::Result<Dib> {
        let mut bits: *mut c_void = std::ptr::null_mut();
        let mapa = unsafe {
            CreateDIBSection(
                None,
                &cabecera_32(ancho, alto),
                DIB_RGB_COLORS,
                &mut bits,
                None,
                0,
            )?
        };
        Ok(Dib {
            mapa,
            bits: bits as *mut u8,
        })
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.mapa.into());
        }
    }
}

/// Recursos de GDI: la vista tal cual, la versión oscurecida y la fuente.
struct Gdi {
    claro: Dib,
    oscuro: Dib,
    fuente: HFONT,
}

impl Drop for Gdi {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.fuente.into());
        }
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

const ACENTO: COLORREF = rgb(45, 140, 255);
const FONDO_BARRA: COLORREF = rgb(28, 28, 32);
const BORDE_BARRA: COLORREF = rgb(70, 70, 78);
const BLANCO: COLORREF = rgb(255, 255, 255);
const AMARILLO_GDI: COLORREF = rgb(255, 210, 0);

/// Los mismos colores en BGRA (para dibujar las barras como imagen).
const FONDO_BARRA_BGRA: Color = [32, 28, 28, 255];
const ENCIMA_BGRA: Color = [64, 58, 58, 255];
const ACENTO_BGRA: Color = [255, 140, 45, 255];
const TINTA_BGRA: Color = [240, 240, 240, 255];
const APAGADO_BGRA: Color = [110, 105, 105, 255];

pub struct Superposicion {
    /// Captura con las censuras aplicadas.
    trabajo: Imagen,
    /// `trabajo` + anotaciones: lo que se ve y lo que se entrega.
    vista: Imagen,
    /// Monitores en coordenadas de la superposición.
    monitores: Vec<Rect>,
    seleccion: Option<Rect>,
    arrastre: Arrastre,
    herramienta: Option<Herramienta>,
    anotaciones: Vec<Anotacion>,
    modo: ModoTextos,
    historial: Vec<Cambio>,
    rehacer: Vec<Cambio>,
    escala: f32,
    raton: Punto,
    mayus: bool,
    gdi: Option<Gdi>,
    rotulos: Rotulador,
    /// Color y grosor (a 96 ppp) de las herramientas; el marcador y el texto tienen los suyos.
    color: Color,
    color_marcador: Color,
    grosor: f32,
    grosor_marcador: f32,
    tamano_texto: f32,
    paleta: bool,
    /// Texto que se está escribiendo (índice en `anotaciones`) y cómo era antes de editarlo.
    editando: Option<(usize, Option<Anotacion>)>,
    /// Aviso breve arriba de la pantalla (p. ej. al cambiar el grosor con la rueda).
    aviso: Option<String>,
    /// Copiar o guardar en espera de que se cierre el cuadro de textos.
    pendiente: Option<Accion>,
    /// Textos y modo al abrir el cuadro, para restaurarlos si se cancela.
    respaldo: Option<(Vec<String>, ModoTextos)>,
    /// Hay Google Drive en este ejecutable: si no, no se muestra «Compartir enlace».
    pub compartir: bool,
}

impl Superposicion {
    pub fn nueva(captura: Imagen, monitores: Vec<Rect>, ppp: u32) -> Self {
        Self {
            vista: captura.clone(),
            trabajo: captura,
            monitores,
            seleccion: None,
            arrastre: Arrastre::Ninguno,
            herramienta: None,
            anotaciones: Vec::new(),
            modo: ModoTextos::JuntoAlNumero,
            historial: Vec::new(),
            rehacer: Vec::new(),
            escala: ppp.max(96) as f32 / 96.0,
            raton: (0, 0),
            mayus: false,
            gdi: None,
            rotulos: Rotulador::default(),
            color: ROJO,
            color_marcador: AMARILLO,
            grosor: 4.0,
            grosor_marcador: 18.0,
            tamano_texto: 24.0,
            paleta: false,
            editando: None,
            aviso: None,
            pendiente: None,
            respaldo: None,
            compartir: true,
        }
    }

    fn px(&self, v: i32) -> i32 {
        (v as f32 * self.escala).round() as i32
    }

    /// Tamaño de los bloques de la censura.
    fn bloque(&self) -> i32 {
        self.px(12).max(8)
    }

    fn limites(&self) -> Rect {
        self.trabajo.limites()
    }

    #[cfg(test)]
    pub fn seleccion(&self) -> Option<Rect> {
        self.seleccion
    }

    fn escena(&self) -> Escena<'_> {
        Escena {
            anotaciones: &self.anotaciones,
            modo: self.modo,
            seleccion: self.seleccion,
            estilo: Estilo::con_escala(self.escala),
            rotulos: &self.rotulos,
        }
    }

    /// Imagen final: la zona seleccionada, con censuras y anotaciones.
    pub fn resultado(&self) -> Option<Imagen> {
        self.seleccion.map(|s| self.vista.recortar(&s))
    }

    pub fn modificadores(&mut self, mayus: bool) {
        self.mayus = mayus;
    }

    // ---------- Color y grosor ----------

    fn usa_marcador(&self) -> bool {
        self.herramienta == Some(Herramienta::Marcador)
    }

    fn usa_texto(&self) -> bool {
        self.herramienta == Some(Herramienta::Texto) || self.editando.is_some()
    }

    pub fn color_actual(&self) -> Color {
        if self.usa_marcador() {
            self.color_marcador
        } else {
            self.color
        }
    }

    /// Cambia el color de la herramienta activa (y del texto que se esté escribiendo).
    pub fn poner_color(&mut self, c: Color) {
        if self.usa_marcador() {
            self.color_marcador = c;
        } else {
            self.color = c;
        }
        if let Some((i, _)) = self.editando {
            self.con_cambios(|s| {
                if let Anotacion::Texto { color, .. } = &mut s.anotaciones[i] {
                    *color = c;
                }
            });
        }
    }

    /// Grosor (o tamaño de texto) de la herramienta activa, a 96 ppp.
    fn grosor_actual(&self) -> f32 {
        if self.usa_texto() {
            self.tamano_texto
        } else if self.usa_marcador() {
            self.grosor_marcador
        } else {
            self.grosor
        }
    }

    fn opciones_grosor(&self) -> [f32; 3] {
        if self.usa_texto() {
            TAMANOS_TEXTO
        } else if self.usa_marcador() {
            GROSORES_MARCADOR
        } else {
            GROSORES
        }
    }

    fn poner_grosor(&mut self, g: f32) {
        if self.usa_texto() {
            self.tamano_texto = g.clamp(10.0, 120.0);
            let tamano = (self.tamano_texto * self.escala).round() as i32;
            if let Some((i, _)) = self.editando {
                self.con_cambios(|s| {
                    if let Anotacion::Texto { tamano: t, .. } = &mut s.anotaciones[i] {
                        *t = tamano;
                    }
                });
            }
        } else if self.usa_marcador() {
            self.grosor_marcador = g.clamp(4.0, 60.0);
        } else {
            self.grosor = g.clamp(1.0, 30.0);
        }
    }

    /// Rueda del ratón: cambia el grosor (o el tamaño del texto) y lo indica arriba.
    pub fn rueda(&mut self, pasos: i32) -> Orden {
        let paso = if self.usa_texto() || self.usa_marcador() {
            2.0
        } else {
            1.0
        };
        self.poner_grosor(self.grosor_actual() + paso * pasos as f32);
        let que = if self.usa_texto() {
            "Tamaño del texto"
        } else {
            "Grosor"
        };
        self.aviso = Some(format!("{que}: {} px", self.grosor_actual().round()));
        Orden::Aviso
    }

    pub fn quitar_aviso(&mut self) {
        self.aviso = None;
    }

    // ---------- Pasos (flechas numeradas) ----------

    fn hay_pasos(&self) -> bool {
        self.anotaciones
            .iter()
            .any(|a| matches!(a, Anotacion::Paso { .. }))
    }

    pub fn textos_pasos(&self) -> Vec<String> {
        self.escena().pasos().map(|p| p.3.to_string()).collect()
    }

    pub fn leyenda(&self) -> bool {
        self.modo == ModoTextos::Leyenda
    }

    /// Posición en `anotaciones` del paso número `k + 1`.
    fn indice_del_paso(&self, k: usize) -> Option<usize> {
        self.anotaciones
            .iter()
            .enumerate()
            .filter(|(_, a)| matches!(a, Anotacion::Paso { .. }))
            .nth(k)
            .map(|(i, _)| i)
    }

    pub fn poner_texto(&mut self, k: usize, nuevo: &str) {
        if let Some(i) = self.indice_del_paso(k) {
            self.con_cambios(|s| {
                if let Anotacion::Paso { texto, .. } = &mut s.anotaciones[i] {
                    *texto = nuevo.to_string();
                }
            });
        }
    }

    pub fn poner_leyenda(&mut self, si: bool) {
        self.con_cambios(|s| {
            s.modo = if si {
                ModoTextos::Leyenda
            } else {
                ModoTextos::JuntoAlNumero
            }
        });
    }

    fn pedir_textos(&mut self, foco: Option<usize>) -> Orden {
        let textos = self.textos_pasos();
        let foco = foco
            .or_else(|| textos.iter().position(|t| t.trim().is_empty()))
            .unwrap_or(0);
        self.respaldo = Some((textos, self.modo));
        Orden::Pasos { foco }
    }

    /// El cuadro de textos se cerró. Si se canceló, se restauran los textos de antes.
    pub fn pasos_cerrados(&mut self, aceptado: bool) -> Orden {
        let respaldo = self.respaldo.take();
        let pendiente = self.pendiente.take();
        if !aceptado {
            if let Some((textos, modo)) = respaldo {
                for (k, t) in textos.iter().enumerate() {
                    self.poner_texto(k, t);
                }
                self.poner_leyenda(modo == ModoTextos::Leyenda);
            }
            return Orden::Repintar;
        }
        pendiente.map(Orden::Terminar).unwrap_or(Orden::Repintar)
    }

    // ---------- Texto libre ----------

    /// Termina de escribir: un texto nuevo vacío desaparece; uno editado queda en el historial.
    fn confirmar_texto(&mut self) {
        let Some((i, antes)) = self.editando.take() else {
            return;
        };
        let ahora = self.anotaciones[i].clone();
        let vacio = matches!(&ahora, Anotacion::Texto { texto, .. } if texto.trim().is_empty());
        match (antes, vacio) {
            (None, true) => self.con_cambios(|s| {
                s.anotaciones.remove(i);
            }),
            (None, false) => self.anotar(Cambio::Agregar {
                indice: i,
                anotacion: ahora,
            }),
            (Some(antes), true) => {
                self.con_cambios(|s| {
                    s.anotaciones.remove(i);
                });
                self.anotar(Cambio::Quitar {
                    indice: i,
                    anotacion: antes,
                });
            }
            (Some(antes), false) if antes != ahora => self.anotar(Cambio::Editar {
                indice: i,
                antes,
                despues: ahora,
            }),
            _ => {}
        }
    }

    fn editar_texto(&mut self, f: impl FnOnce(&mut String)) -> Orden {
        let Some((i, _)) = self.editando else {
            return Orden::Nada;
        };
        self.con_cambios(|s| {
            if let Anotacion::Texto { texto, .. } = &mut s.anotaciones[i] {
                f(texto);
            }
        });
        Orden::Repintar
    }

    /// Carácter escrito (WM_CHAR) mientras se edita un texto.
    pub fn caracter(&mut self, c: char) -> Orden {
        if self.editando.is_none() {
            return Orden::Nada;
        }
        match c {
            '\u{8}' => self.editar_texto(|t| {
                t.pop();
            }),
            // Enter se trata en `tecla`; el resto de caracteres de control se ignoran.
            c if (c as u32) < 0x20 => Orden::Nada,
            c => self.editar_texto(|t| t.push(c)),
        }
    }

    /// Pega texto del portapapeles en el texto que se está escribiendo.
    pub fn pegar(&mut self, texto: &str) -> Orden {
        let limpio: String = texto
            .replace("\r\n", "\n")
            .chars()
            .filter(|c| *c == '\n' || *c as u32 >= 0x20)
            .collect();
        self.editar_texto(|t| t.push_str(&limpio))
    }

    // ---------- Historial ----------

    fn anotar(&mut self, c: Cambio) {
        self.historial.push(c);
        self.rehacer.clear();
    }

    fn aplicar(&mut self, c: &Cambio, deshaciendo: bool) {
        match c.clone() {
            Cambio::Censura {
                zona,
                antes,
                despues,
            } => {
                self.trabajo
                    .pegar(if deshaciendo { &antes } else { &despues }, zona.x, zona.y);
                self.recomponer(&zona);
            }
            Cambio::Agregar { indice, anotacion } | Cambio::Quitar { indice, anotacion } => {
                let quitar = matches!(c, Cambio::Agregar { .. }) == deshaciendo;
                self.con_cambios(|s| {
                    if quitar {
                        s.anotaciones.remove(indice);
                    } else {
                        s.anotaciones.insert(indice, anotacion);
                    }
                });
            }
            Cambio::Movida { indice, dx, dy } => {
                let (dx, dy) = if deshaciendo { (-dx, -dy) } else { (dx, dy) };
                self.con_cambios(|s| {
                    s.anotaciones[indice] = s.anotaciones[indice].desplazada(dx, dy)
                });
            }
            Cambio::Editar {
                indice,
                antes,
                despues,
            } => {
                self.con_cambios(|s| {
                    s.anotaciones[indice] = if deshaciendo { antes } else { despues }
                });
            }
        }
    }

    fn deshacer(&mut self) -> Orden {
        self.confirmar_texto();
        let Some(c) = self.historial.pop() else {
            return Orden::Nada;
        };
        self.aplicar(&c, true);
        self.rehacer.push(c);
        Orden::Repintar
    }

    fn rehacer(&mut self) -> Orden {
        self.confirmar_texto();
        let Some(c) = self.rehacer.pop() else {
            return Orden::Nada;
        };
        self.aplicar(&c, false);
        self.historial.push(c);
        Orden::Repintar
    }

    // ---------- Recomposición ----------

    /// Aplica un cambio y recompone solo las zonas cuyo dibujo cambió.
    fn con_cambios(&mut self, f: impl FnOnce(&mut Self)) {
        let antes = self.escena().cajas();
        f(self);
        let despues = self.escena().cajas();
        for zona in cajas_cambiadas(&antes, &despues) {
            self.recomponer(&zona);
        }
    }

    /// Vuelve a calcular la vista en una zona: captura + anotaciones.
    fn recomponer(&mut self, zona: &Rect) {
        let z = zona.interseccion(&self.limites());
        if z.vacio() {
            return;
        }
        let base = self.trabajo.recortar(&z);
        self.vista.pegar(&base, z.x, z.y);
        let escena = Escena {
            anotaciones: &self.anotaciones,
            modo: self.modo,
            seleccion: self.seleccion,
            estilo: Estilo::con_escala(self.escala),
            rotulos: &self.rotulos,
        };
        escena.dibujar(&mut self.vista, &z);
        self.actualizar_dibs(&z);
    }

    // ---------- Barras ----------

    fn lado_boton(&self) -> i32 {
        self.px(36)
    }

    /// Barras de herramientas (vertical, a la derecha de la selección) y de acciones
    /// (horizontal, debajo). Devuelve sus rectángulos.
    fn barras(&self) -> Option<(Rect, Rect)> {
        let sel = self.seleccion?;
        if matches!(self.arrastre, Arrastre::Seleccionando { movido: true, .. }) {
            return None;
        }
        let (lado, relleno, margen) = (self.lado_boton(), self.px(3), self.px(8));
        let monitor = monitor_de(&sel, &self.monitores);
        let acciones = posicion_barra(
            &sel,
            &monitor,
            self.acciones().count() as i32 * lado + 2 * relleno,
            lado + 2 * relleno,
            margen,
        );
        let (ancho, alto) = (
            lado + 2 * relleno,
            HERRAMIENTAS.len() as i32 * lado + 2 * relleno,
        );
        let x = if sel.derecha() + margen + ancho <= monitor.derecha() {
            sel.derecha() + margen
        } else if sel.x - margen - ancho >= monitor.x {
            sel.x - margen - ancho
        } else {
            sel.derecha() - margen - ancho
        };
        let y = sel.y.clamp(
            monitor.y + margen,
            (monitor.abajo() - alto - margen).max(monitor.y),
        );
        Some((Rect::nuevo(x, y, ancho, alto), acciones))
    }

    /// Botones de la barra de acciones (sin «Compartir enlace» si no hay Google Drive).
    fn acciones(&self) -> impl Iterator<Item = &'static Info> {
        let compartir = self.compartir;
        ACCIONES
            .iter()
            .filter(move |b| compartir || b.0 != Boton::Accion(Accion::Compartir))
    }

    fn botones(&self) -> Vec<(Boton, Rect)> {
        let Some((herr, acc)) = self.barras() else {
            return Vec::new();
        };
        let (lado, relleno) = (self.lado_boton(), self.px(3));
        let mut v: Vec<(Boton, Rect)> = HERRAMIENTAS
            .iter()
            .enumerate()
            .map(|(i, b)| {
                (
                    b.0,
                    Rect::nuevo(
                        herr.x + relleno,
                        herr.y + relleno + i as i32 * lado,
                        lado,
                        lado,
                    ),
                )
            })
            .collect();
        v.extend(self.acciones().enumerate().map(|(i, b)| {
            (
                b.0,
                Rect::nuevo(
                    acc.x + relleno + i as i32 * lado,
                    acc.y + relleno,
                    lado,
                    lado,
                ),
            )
        }));
        v
    }

    fn boton_en(&self, p: Punto) -> Option<Boton> {
        self.botones()
            .into_iter()
            .find(|(_, r)| r.contiene(p))
            .map(|(b, _)| b)
    }

    fn info(b: Boton) -> &'static Info {
        HERRAMIENTAS
            .iter()
            .chain(ACCIONES.iter())
            .find(|i| i.0 == b)
            .expect("todos los botones tienen info")
    }

    /// Panel de la paleta, al lado del botón de color (por fuera de la barra).
    fn rect_paleta(&self) -> Option<Rect> {
        if !self.paleta {
            return None;
        }
        let (herr, _) = self.barras()?;
        let color = self.botones().into_iter().find(|b| b.0 == Boton::Color)?.1;
        let (ancho, alto) = (self.px(5 * 30 + 16), self.px(2 * 30 + 44 + 34 + 16));
        let monitor = monitor_de(&herr, &self.monitores);
        let a_la_derecha = herr.derecha() + self.px(6) + ancho <= monitor.derecha();
        let x = if a_la_derecha {
            herr.derecha() + self.px(6)
        } else {
            herr.x - self.px(6) - ancho
        };
        let y = color
            .y
            .clamp(monitor.y, (monitor.abajo() - alto).max(monitor.y));
        Some(Rect::nuevo(x, y, ancho, alto))
    }

    fn elementos_paleta(&self) -> Vec<(ElementoPaleta, Rect)> {
        let Some(r) = self.rect_paleta() else {
            return Vec::new();
        };
        let (celda, borde) = (self.px(30), self.px(8));
        let mut v: Vec<(ElementoPaleta, Rect)> = (0..PALETA.len())
            .map(|i| {
                let (f, c) = (i as i32 / 5, i as i32 % 5);
                (
                    ElementoPaleta::Color(i),
                    Rect::nuevo(
                        r.x + borde + c * celda,
                        r.y + borde + f * celda,
                        celda,
                        celda,
                    ),
                )
            })
            .collect();
        let y_grosor = r.y + borde + 2 * celda + self.px(6);
        let ancho_g = (r.ancho - 2 * borde) / 3;
        v.extend((0..3).map(|i| {
            (
                ElementoPaleta::Grosor(i),
                Rect::nuevo(
                    r.x + borde + i as i32 * ancho_g,
                    y_grosor,
                    ancho_g,
                    self.px(38),
                ),
            )
        }));
        v.push((
            ElementoPaleta::MasColores,
            Rect::nuevo(
                r.x + borde,
                r.abajo() - borde - self.px(30),
                r.ancho - 2 * borde,
                self.px(30),
            ),
        ));
        v
    }

    fn pulsar_paleta(&mut self, e: ElementoPaleta) -> Orden {
        match e {
            ElementoPaleta::Color(i) => {
                self.poner_color(PALETA[i].0);
                self.paleta = false;
                Orden::Repintar
            }
            ElementoPaleta::Grosor(i) => {
                self.poner_grosor(self.opciones_grosor()[i]);
                self.paleta = false;
                Orden::Repintar
            }
            ElementoPaleta::MasColores => {
                self.paleta = false;
                Orden::MasColores
            }
        }
    }

    /// Número que se puede arrastrar en `p` (sin herramienta o con la de pasos).
    fn paso_movible_en(&self, p: Punto) -> Option<usize> {
        let dentro = self.seleccion.is_some_and(|s| s.contiene(p));
        if !dentro || !matches!(self.herramienta, None | Some(Herramienta::Paso)) {
            return None;
        }
        self.escena().paso_en(p)
    }

    /// Zona de la selección para moverla o redimensionarla. Con una herramienta de dibujo activa
    /// solo valen los bordes desde fuera (dentro se dibuja).
    fn zona_seleccion(&self, p: Punto) -> Option<Zona> {
        let sel = self.seleccion?;
        let zona = zona_en(&sel, p, self.px(6))?;
        match (self.herramienta, zona) {
            (None, z) => Some(z),
            (Some(_), Zona::Dentro) => None,
            (Some(_), z) if !sel.contiene(p) => Some(z),
            _ => None,
        }
    }

    pub fn puntero(&self, p: Punto) -> Puntero {
        if self.boton_en(p).is_some() || self.elementos_paleta().iter().any(|e| e.1.contiene(p)) {
            return Puntero::Mano;
        }
        if self.paso_movible_en(p).is_some() {
            return Puntero::Mover;
        }
        match self.zona_seleccion(p) {
            Some(Zona::Dentro) => Puntero::Mover,
            Some(Zona::Norte | Zona::Sur) => Puntero::NorteSur,
            Some(Zona::Este | Zona::Oeste) => Puntero::EsteOeste,
            Some(Zona::NorOeste | Zona::SurEste) => Puntero::NoroesteSureste,
            Some(Zona::NorEste | Zona::SurOeste) => Puntero::NoresteSuroeste,
            None if self.herramienta == Some(Herramienta::Texto)
                && self.seleccion.is_some_and(|s| s.contiene(p)) =>
            {
                Puntero::Texto
            }
            None => Puntero::Cruz,
        }
    }

    fn elegir(&mut self, h: Herramienta) -> Orden {
        self.confirmar_texto();
        self.paleta = false;
        let antes = self.herramienta;
        self.herramienta = if antes == Some(h) { None } else { Some(h) };
        // Al dejar la flecha numerada, pedir los textos de los pasos.
        if antes == Some(Herramienta::Paso)
            && self.herramienta != Some(Herramienta::Paso)
            && self.hay_pasos()
        {
            return self.pedir_textos(None);
        }
        Orden::Repintar
    }

    fn terminar(&mut self, accion: Accion) -> Orden {
        self.confirmar_texto();
        self.paleta = false;
        if self.seleccion.is_none() {
            return Orden::Nada;
        }
        // Si se termina desde la flecha numerada, antes se piden los textos.
        if self.herramienta == Some(Herramienta::Paso) && self.hay_pasos() {
            self.herramienta = None;
            self.pendiente = Some(accion);
            return self.pedir_textos(None);
        }
        Orden::Terminar(accion)
    }

    fn pulsar(&mut self, b: Boton) -> Orden {
        match b {
            Boton::Herramienta(h) => self.elegir(h),
            Boton::Color => {
                self.paleta = !self.paleta;
                Orden::Repintar
            }
            Boton::Deshacer => self.deshacer(),
            Boton::Rehacer => self.rehacer(),
            Boton::Accion(a) => self.terminar(a),
            Boton::Cerrar => Orden::Cerrar,
        }
    }

    // ---------- Ratón y teclado ----------

    fn dentro_de_seleccion(&self, p: Punto) -> Punto {
        let s = self.seleccion.unwrap_or(self.limites());
        (
            p.0.clamp(s.x, s.derecha() - 1),
            p.1.clamp(s.y, s.abajo() - 1),
        )
    }

    fn nueva_anotacion(&self, h: Herramienta, p: Punto) -> Option<Anotacion> {
        let grosor = self.grosor * self.escala;
        Some(match h {
            Herramienta::Lapiz => Anotacion::Lapiz {
                puntos: vec![p],
                color: self.color,
                grosor,
            },
            Herramienta::Marcador => Anotacion::Marcador {
                puntos: vec![p],
                color: self.color_marcador,
                grosor: self.grosor_marcador * self.escala,
            },
            Herramienta::Linea => Anotacion::Linea {
                desde: p,
                hasta: p,
                color: self.color,
                grosor,
            },
            Herramienta::Flecha => Anotacion::Flecha {
                desde: p,
                hasta: p,
                color: self.color,
                grosor,
            },
            Herramienta::Rectangulo => Anotacion::Rectangulo {
                desde: p,
                hasta: p,
                color: self.color,
                grosor,
            },
            Herramienta::Paso => Anotacion::Paso {
                desde: p,
                hasta: p,
                texto: String::new(),
                color: self.color,
                grosor,
            },
            Herramienta::Texto | Herramienta::Censurar => return None,
        })
    }

    pub fn raton_abajo(&mut self, p: Punto) -> Orden {
        self.raton = p;
        // La paleta abierta recibe el clic; fuera de ella, se cierra.
        if self.paleta {
            if let Some((e, _)) = self
                .elementos_paleta()
                .into_iter()
                .find(|e| e.1.contiene(p))
            {
                return self.pulsar_paleta(e);
            }
            if self.rect_paleta().is_some_and(|r| r.contiene(p)) {
                return Orden::Nada;
            }
            if self.boton_en(p) != Some(Boton::Color) {
                self.paleta = false;
                return Orden::Repintar;
            }
        }
        if let Some(b) = self.boton_en(p) {
            return self.pulsar(b);
        }
        // Clic en el texto que se está escribiendo: se sigue escribiendo.
        if let Some((i, _)) = self.editando {
            if self.escena().texto_en(p) == Some(i) {
                return Orden::Nada;
            }
            self.confirmar_texto();
        }
        if let Some(k) = self.paso_movible_en(p) {
            let indice = self.indice_del_paso(k).expect("el paso existe");
            self.arrastre = Arrastre::MoviendoPaso {
                indice,
                inicio: p,
                ultimo: p,
            };
            return Orden::Repintar;
        }
        if let Some(zona) = self.zona_seleccion(p) {
            let original = self.seleccion.expect("hay zona");
            self.arrastre = match zona {
                Zona::Dentro => Arrastre::MoviendoSeleccion {
                    inicio: p,
                    original,
                },
                zona => Arrastre::Redimensionando {
                    zona,
                    inicio: p,
                    original,
                },
            };
            return Orden::Repintar;
        }
        let dentro = self.seleccion.is_some_and(|s| s.contiene(p));
        self.arrastre = match self.herramienta {
            Some(Herramienta::Censurar) if dentro => Arrastre::Censurando(p, p),
            Some(Herramienta::Texto) if dentro => {
                // Editar un texto existente o empezar uno nuevo donde se hizo clic.
                match self.escena().texto_en(p) {
                    Some(i) => self.editando = Some((i, Some(self.anotaciones[i].clone()))),
                    None => {
                        let tamano = (self.tamano_texto * self.escala).round() as i32;
                        let alto = tamano * 13 / 10;
                        let texto = Anotacion::Texto {
                            pos: (p.0, p.1 - alto / 2),
                            texto: String::new(),
                            color: self.color,
                            tamano,
                        };
                        self.con_cambios(|s| s.anotaciones.push(texto));
                        self.editando = Some((self.anotaciones.len() - 1, None));
                    }
                }
                return Orden::Repintar;
            }
            Some(h) if dentro => match self.nueva_anotacion(h, p) {
                Some(a) => {
                    self.con_cambios(|s| s.anotaciones.push(a));
                    Arrastre::Dibujando(self.anotaciones.len() - 1)
                }
                None => Arrastre::Ninguno,
            },
            _ => Arrastre::Seleccionando {
                inicio: p,
                movido: false,
            },
        };
        Orden::Repintar
    }

    pub fn raton_mueve(&mut self, p: Punto) -> Orden {
        let antes = (self.boton_en(self.raton), self.puntero(self.raton));
        self.raton = p;
        match self.arrastre {
            Arrastre::Seleccionando { inicio, movido } => {
                if movido || (p.0 - inicio.0).abs() + (p.1 - inicio.1).abs() >= 4 {
                    self.arrastre = Arrastre::Seleccionando {
                        inicio,
                        movido: true,
                    };
                    let nueva = Rect::desde_puntos(inicio, p).interseccion(&self.limites());
                    self.con_cambios(|s| s.seleccion = Some(nueva));
                    return Orden::Repintar;
                }
                Orden::Nada
            }
            Arrastre::MoviendoSeleccion { inicio, original } => {
                let nueva = dentro_de(
                    &redimensionar(&original, Zona::Dentro, p.0 - inicio.0, p.1 - inicio.1),
                    &self.limites(),
                );
                self.con_cambios(|s| s.seleccion = Some(nueva));
                Orden::Repintar
            }
            Arrastre::Redimensionando {
                zona,
                inicio,
                original,
            } => {
                let nueva = redimensionar(&original, zona, p.0 - inicio.0, p.1 - inicio.1)
                    .interseccion(&self.limites());
                if nueva.ancho >= 1 && nueva.alto >= 1 {
                    self.con_cambios(|s| s.seleccion = Some(nueva));
                }
                Orden::Repintar
            }
            Arrastre::Censurando(inicio, _) => {
                self.arrastre = Arrastre::Censurando(inicio, p);
                Orden::Repintar
            }
            Arrastre::Dibujando(i) => {
                let mut destino = self.dentro_de_seleccion(p);
                if self.mayus
                    && let Some(o) = self.anotaciones[i].origen()
                {
                    destino = match self.anotaciones[i] {
                        Anotacion::Rectangulo { .. } => restringir_cuadrado(o, destino),
                        _ => restringir_45(o, destino),
                    };
                }
                self.con_cambios(|s| s.anotaciones[i].arrastrar_a(destino));
                Orden::Repintar
            }
            Arrastre::MoviendoPaso {
                indice,
                inicio,
                ultimo,
            } => {
                let p = self.dentro_de_seleccion(p);
                let (dx, dy) = (p.0 - ultimo.0, p.1 - ultimo.1);
                self.con_cambios(|s| {
                    s.anotaciones[indice] = s.anotaciones[indice].desplazada(dx, dy)
                });
                self.arrastre = Arrastre::MoviendoPaso {
                    indice,
                    inicio,
                    ultimo: p,
                };
                Orden::Repintar
            }
            // Sin arrastre: repintar si cambia el botón bajo el ratón (resaltado y descripción).
            Arrastre::Ninguno if antes != (self.boton_en(p), self.puntero(p)) => Orden::Repintar,
            Arrastre::Ninguno if self.paleta => Orden::Repintar,
            Arrastre::Ninguno => Orden::Nada,
        }
    }

    pub fn raton_arriba(&mut self, p: Punto) -> Orden {
        self.raton = p;
        let arrastre = std::mem::replace(&mut self.arrastre, Arrastre::Ninguno);
        match arrastre {
            Arrastre::Seleccionando { movido: false, .. } => return Orden::Repintar,
            Arrastre::Seleccionando {
                inicio,
                movido: true,
            } => {
                let s = Rect::desde_puntos(inicio, p).interseccion(&self.limites());
                let nueva = (s.ancho >= 3 && s.alto >= 3).then_some(s);
                self.con_cambios(|e| e.seleccion = nueva);
            }
            Arrastre::MoviendoSeleccion { .. } | Arrastre::Redimensionando { .. } => {}
            Arrastre::Censurando(inicio, _) => {
                if let Some(sel) = self.seleccion {
                    let zona = Rect::desde_puntos(inicio, p).interseccion(&sel);
                    if zona.ancho >= 3 && zona.alto >= 3 {
                        self.censurar_zona(&zona);
                    }
                }
            }
            Arrastre::Dibujando(i) => {
                let minimo = self.px(10);
                if self.anotaciones[i].es_minima(minimo) {
                    // Una línea o flecha sin arrastre no sirve: se descarta.
                    self.con_cambios(|s| {
                        s.anotaciones.remove(i);
                    });
                    return Orden::Repintar;
                }
                // Un paso sin arrastre se queda como número solo.
                if let Anotacion::Paso { desde, hasta, .. } = self.anotaciones[i].clone()
                    && (desde.0 - hasta.0).pow(2) + (desde.1 - hasta.1).pow(2) < minimo * minimo
                {
                    self.con_cambios(|s| {
                        if let Anotacion::Paso { hasta, .. } = &mut s.anotaciones[i] {
                            *hasta = desde;
                        }
                    });
                }
                let anotacion = self.anotaciones[i].clone();
                self.anotar(Cambio::Agregar {
                    indice: i,
                    anotacion,
                });
            }
            Arrastre::MoviendoPaso {
                indice,
                inicio,
                ultimo,
            } => {
                let (dx, dy) = (ultimo.0 - inicio.0, ultimo.1 - inicio.1);
                if (dx, dy) != (0, 0) {
                    self.anotar(Cambio::Movida { indice, dx, dy });
                }
            }
            Arrastre::Ninguno => return Orden::Nada,
        }
        Orden::Repintar
    }

    pub fn doble_clic(&mut self, p: Punto) -> Orden {
        // Doble clic sobre un número: editar los textos (con el foco en ese paso).
        if let Some(k) = self
            .seleccion
            .filter(|s| s.contiene(p))
            .and_then(|_| self.escena().paso_en(p))
        {
            self.herramienta = None;
            return self.pedir_textos(Some(k));
        }
        match self.seleccion {
            Some(s) if s.contiene(p) && self.herramienta.is_none() => self.terminar(Accion::Copiar),
            _ => Orden::Nada,
        }
    }

    pub fn clic_derecho(&mut self) -> Orden {
        if self.editando.is_some() {
            self.confirmar_texto();
            Orden::Repintar
        } else if self.paleta {
            self.paleta = false;
            Orden::Repintar
        } else if self.arrastre != Arrastre::Ninguno {
            self.arrastre = Arrastre::Ninguno;
            Orden::Repintar
        } else if let Some(h) = self.herramienta {
            // Primero se suelta la herramienta (y si era la numerada, se piden los textos).
            self.elegir(h)
        } else if self.seleccion.is_some() {
            self.con_cambios(|s| s.seleccion = None);
            Orden::Repintar
        } else {
            Orden::Cerrar
        }
    }

    pub fn tecla(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Orden {
        // Escribiendo un texto: las letras llegan por `caracter`; aquí solo las teclas especiales.
        if self.editando.is_some() {
            return match (vk, ctrl) {
                (v, _) if v == VK_ESCAPE.0 => {
                    self.confirmar_texto();
                    Orden::Repintar
                }
                (v, false) if v == VK_RETURN.0 && mayus => self.editar_texto(|t| t.push('\n')),
                (v, false) if v == VK_RETURN.0 => {
                    self.confirmar_texto();
                    Orden::Repintar
                }
                (v, false) if v == VK_BACK.0 => Orden::Nada, // llega como WM_CHAR
                (0x56, true) => Orden::Pegar,                // Ctrl+V
                (0x5A, true) => self.deshacer(),
                (0x43 | 0x53 | 0x44 | 0x50, true) => {
                    self.confirmar_texto();
                    self.tecla(vk, ctrl, mayus)
                }
                _ => Orden::Nada,
            };
        }
        let hay = self.seleccion.is_some();
        match (vk, ctrl) {
            (v, _) if v == VK_ESCAPE.0 => {
                if self.paleta {
                    self.paleta = false;
                    Orden::Repintar
                } else {
                    Orden::Cerrar
                }
            }
            (v, _) if v == VK_RETURN.0 => self.terminar(Accion::Copiar),
            (0x43, true) => self.terminar(Accion::Copiar),
            (0x53, true) if mayus => self.terminar(Accion::GuardarComo),
            (0x53, true) => self.terminar(Accion::Guardar),
            (0x50, true) => self.terminar(Accion::Imprimir),
            (0x44, true) if self.compartir => self.terminar(Accion::Compartir),
            (0x5A, true) if mayus => self.rehacer(),
            (0x5A, true) => self.deshacer(),
            (0x59, true) => self.rehacer(),
            (0x41, true) => {
                // Ctrl+A: toda la pantalla del monitor bajo el ratón.
                let m = monitor_de(
                    &Rect::nuevo(self.raton.0, self.raton.1, 1, 1),
                    &self.monitores,
                );
                self.con_cambios(|s| s.seleccion = Some(m.interseccion(&s.limites())));
                Orden::Repintar
            }
            // Atajos de herramientas (con selección).
            (0x4C, false) if hay => self.elegir(Herramienta::Lapiz),
            (0x49, false) if hay => self.elegir(Herramienta::Linea),
            (0x46, false) if hay => self.elegir(Herramienta::Flecha),
            (0x52, false) if hay => self.elegir(Herramienta::Rectangulo),
            (0x4D, false) if hay => self.elegir(Herramienta::Marcador),
            (0x54, false) if hay => self.elegir(Herramienta::Texto),
            (0x4E, false) if hay => self.elegir(Herramienta::Paso),
            (0x50, false) if hay => self.elegir(Herramienta::Censurar),
            (0x43, false) if hay => self.pulsar(Boton::Color),
            _ => Orden::Nada,
        }
    }

    fn censurar_zona(&mut self, zona: &Rect) {
        let antes = self.trabajo.recortar(zona);
        let bloque = self.bloque();
        let aplicada = self.trabajo.pixelar(zona, bloque);
        let despues = self.trabajo.recortar(&aplicada);
        self.recomponer(&aplicada);
        self.anotar(Cambio::Censura {
            zona: aplicada,
            antes,
            despues,
        });
    }

    // ---------- Pintado ----------

    /// Copia una zona de la vista a los mapas de bits que se pintan (claro y oscurecido).
    fn actualizar_dibs(&mut self, zona: &Rect) {
        let Some(gdi) = &self.gdi else { return };
        let total = self.vista.datos.len();
        unsafe {
            let claro = std::slice::from_raw_parts_mut(gdi.claro.bits, total);
            let oscuro = std::slice::from_raw_parts_mut(gdi.oscuro.bits, total);
            let r = zona.interseccion(&self.limites());
            for y in r.y..r.abajo() {
                let i = ((y * self.vista.ancho + r.x) * 4) as usize;
                let n = (r.ancho * 4) as usize;
                claro[i..i + n].copy_from_slice(&self.vista.datos[i..i + n]);
            }
            self.vista.oscurecer_en(oscuro, &r);
        }
    }

    fn asegurar_gdi(&mut self) -> windows::core::Result<()> {
        if self.gdi.is_some() {
            return Ok(());
        }
        let (ancho, alto) = (self.trabajo.ancho, self.trabajo.alto);
        let fuente = unsafe {
            CreateFontW(
                -self.px(14),
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            )
        };
        self.gdi = Some(Gdi {
            claro: Dib::nuevo(ancho, alto)?,
            oscuro: Dib::nuevo(ancho, alto)?,
            fuente,
        });
        let todo = self.limites();
        self.actualizar_dibs(&todo);
        Ok(())
    }

    fn consejo(&self) -> Option<String> {
        if let Some(a) = &self.aviso {
            return Some(a.clone());
        }
        if self.editando.is_some() {
            return Some("Escribe   ·   Mayús+Enter: nueva línea   ·   Enter o clic fuera: terminar   ·   Rueda: tamaño".into());
        }
        Some(
            match self.herramienta? {
                Herramienta::Lapiz => "Dibuja a mano alzada   ·   Rueda: grosor",
                Herramienta::Linea => "Arrastra para trazar una línea   ·   Mayús: ángulos de 45°",
                Herramienta::Flecha => "Arrastra desde el inicio hasta lo que quieres señalar   ·   Mayús: 45°",
                Herramienta::Rectangulo => "Arrastra para enmarcar   ·   Mayús: cuadrado",
                Herramienta::Marcador => "Pasa el marcador por encima para resaltar",
                Herramienta::Texto => "Haz clic donde quieras escribir (o sobre un texto para editarlo)",
                Herramienta::Paso => "Clic: número   ·   Arrastra: número con flecha   ·   Arrastra un número para moverlo",
                Herramienta::Censurar => "Arrastra sobre lo que quieras ocultar",
            }
            .to_string(),
        )
    }

    /// Dibuja una barra (fondo, botones e iconos) como imagen y la copia al contexto.
    unsafe fn pintar_barra(&self, hdc: HDC, barra: &Rect, botones: &[(Boton, Rect)]) {
        let mut img = Imagen::nueva(barra.ancho, barra.alto, FONDO_BARRA_BGRA);
        let todo = img.limites();
        let encima = self.boton_en(self.raton);
        for (b, r) in botones.iter().filter(|(_, r)| barra.contiene(r.centro())) {
            let local = Rect::nuevo(r.x - barra.x, r.y - barra.y, r.ancho, r.alto);
            let activo = matches!(b, Boton::Herramienta(h) if self.herramienta == Some(*h))
                || (*b == Boton::Color && self.paleta);
            let disponible = match b {
                Boton::Deshacer => !self.historial.is_empty() || self.editando.is_some(),
                Boton::Rehacer => !self.rehacer.is_empty(),
                _ => true,
            };
            if activo || (encima == Some(*b) && disponible) {
                let fondo = if activo { ACENTO_BGRA } else { ENCIMA_BGRA };
                caja_redondeada(
                    &mut img,
                    &todo,
                    &local.inflado(-self.px(2)),
                    self.px(5) as f32,
                    fondo,
                    fondo,
                    0.0,
                );
            }
            let tinta = if disponible { TINTA_BGRA } else { APAGADO_BGRA };
            let icono = local.inflado(-self.px(7));
            match Self::info(*b).1 {
                Some(i) => {
                    // El detalle de color del icono muestra el color que usará la herramienta.
                    let acento = if i == Icono::Marcador {
                        self.color_marcador
                    } else {
                        self.color
                    };
                    iconos::dibujar(&mut img, &icono, i, tinta, acento, &self.rotulos)
                }
                None => {
                    // Botón de color: muestra el color actual; el tamaño indica el grosor.
                    let c = (icono.centro().0 as f32, icono.centro().1 as f32);
                    let opciones = self.opciones_grosor();
                    let t = ((self.grosor_actual() - opciones[0]) / (opciones[2] - opciones[0]))
                        .clamp(0.0, 1.0);
                    let radio = icono.ancho as f32 * (0.28 + 0.2 * t);
                    circulo(&mut img, &todo, c, radio + 1.5, TINTA_BGRA);
                    circulo(&mut img, &todo, c, radio, self.color_actual());
                }
            }
        }
        unsafe {
            SetDIBitsToDevice(
                hdc,
                barra.x,
                barra.y,
                barra.ancho as u32,
                barra.alto as u32,
                0,
                0,
                0,
                barra.alto as u32,
                img.datos.as_ptr() as *const _,
                &cabecera_32(barra.ancho, barra.alto),
                DIB_RGB_COLORS,
            );
            marco(hdc, barra, BORDE_BARRA);
        }
    }

    unsafe fn pintar_paleta(&self, hdc: HDC, r: &Rect) {
        let mut img = Imagen::nueva(r.ancho, r.alto, FONDO_BARRA_BGRA);
        let todo = img.limites();
        let opciones = self.opciones_grosor();
        for (e, caja) in self.elementos_paleta() {
            let local = Rect::nuevo(caja.x - r.x, caja.y - r.y, caja.ancho, caja.alto);
            let encima = caja.contiene(self.raton);
            match e {
                ElementoPaleta::Color(i) => {
                    let elegido = PALETA[i].0 == self.color_actual();
                    let c = (local.centro().0 as f32, local.centro().1 as f32);
                    let radio = local.ancho as f32 * 0.36;
                    if elegido || encima {
                        circulo(
                            &mut img,
                            &todo,
                            c,
                            radio + 3.0,
                            if elegido { ACENTO_BGRA } else { TINTA_BGRA },
                        );
                        circulo(&mut img, &todo, c, radio + 1.5, FONDO_BARRA_BGRA);
                    }
                    circulo(&mut img, &todo, c, radio, PALETA[i].0);
                }
                ElementoPaleta::Grosor(i) => {
                    let elegido = (opciones[i] - self.grosor_actual()).abs() < 0.5;
                    if elegido || encima {
                        let fondo = if elegido { ACENTO_BGRA } else { ENCIMA_BGRA };
                        caja_redondeada(
                            &mut img,
                            &todo,
                            &local.inflado(-self.px(2)),
                            self.px(5) as f32,
                            fondo,
                            fondo,
                            0.0,
                        );
                    }
                    let c = (local.centro().0 as f32, local.centro().1 as f32);
                    // Muestra del trazo: fino, medio y grueso (el texto muestra una «A» de cada tamaño).
                    if self.usa_texto() {
                        let m = self.rotulos.mascara(
                            "A",
                            self.px([12, 16, 22][i]),
                            true,
                            crate::anotaciones::Disposicion::Linea,
                        );
                        crate::anotaciones::pintar_mascara(
                            &mut img,
                            &todo,
                            &m,
                            c.0 as i32 - m.ancho / 2,
                            c.1 as i32 - m.alto / 2,
                            TINTA_BGRA,
                        );
                    } else {
                        let medio = [1.5, 3.0, 5.0][i] * self.escala;
                        let largo = local.ancho as f32 * 0.28;
                        crate::anotaciones::linea(
                            &mut img,
                            &todo,
                            (c.0 - largo, c.1),
                            (c.0 + largo, c.1),
                            medio * 2.0,
                            TINTA_BGRA,
                        );
                    }
                }
                ElementoPaleta::MasColores => {
                    if encima {
                        caja_redondeada(
                            &mut img,
                            &todo,
                            &local,
                            self.px(5) as f32,
                            ENCIMA_BGRA,
                            ENCIMA_BGRA,
                            0.0,
                        );
                    }
                }
            }
        }
        unsafe {
            SetDIBitsToDevice(
                hdc,
                r.x,
                r.y,
                r.ancho as u32,
                r.alto as u32,
                0,
                0,
                0,
                r.alto as u32,
                img.datos.as_ptr() as *const _,
                &cabecera_32(r.ancho, r.alto),
                DIB_RGB_COLORS,
            );
            marco(hdc, r, BORDE_BARRA);
            if let Some((_, mas)) = self
                .elementos_paleta()
                .into_iter()
                .find(|e| e.0 == ElementoPaleta::MasColores)
            {
                escribir(hdc, &mas, "Más colores…");
            }
        }
    }

    /// Descripción del botón bajo el ratón, junto a él y por fuera de la selección.
    unsafe fn pintar_descripcion(&self, hdc: HDC, sel: &Rect, monitor: &Rect) {
        if self.arrastre != Arrastre::Ninguno || self.paleta {
            return;
        }
        let Some((b, r)) = self
            .botones()
            .into_iter()
            .find(|(_, r)| r.contiene(self.raton))
        else {
            return;
        };
        let (_, _, nombre, atajo) = Self::info(b);
        let texto = format!("{nombre}   {atajo}");
        let ancho = unsafe { medir(hdc, &texto) } + self.px(20);
        let alto = self.px(28);
        let separacion = self.px(8);
        let vertical = HERRAMIENTAS.iter().any(|h| h.0 == b);
        let candidatos = if vertical {
            let y = r.y + (r.alto - alto) / 2;
            let barra = self.barras().map(|b| b.0).unwrap_or(r);
            [
                Rect::nuevo(barra.derecha() + separacion, y, ancho, alto),
                Rect::nuevo(barra.x - separacion - ancho, y, ancho, alto),
            ]
        } else {
            let x = (r.x + r.ancho / 2 - ancho / 2)
                .clamp(monitor.x, (monitor.derecha() - ancho).max(monitor.x));
            let barra = self.barras().map(|b| b.1).unwrap_or(r);
            [
                Rect::nuevo(x, barra.abajo() + separacion, ancho, alto),
                Rect::nuevo(x, barra.y - separacion - alto, ancho, alto),
            ]
        };
        let en_pantalla = |c: &Rect| monitor.interseccion(c) == *c;
        let fuera_de_la_seleccion = |c: &Rect| c.interseccion(sel).vacio();
        // Lo mejor: dentro de la pantalla y sin tapar la selección. Si no hay sitio, se permite
        // tapar un poco la selección (es temporal) antes que cortarse en el borde.
        let caja = candidatos
            .iter()
            .find(|c| en_pantalla(c) && fuera_de_la_seleccion(c))
            .or_else(|| candidatos.iter().find(|c| en_pantalla(c)))
            .copied()
            .unwrap_or_else(|| dentro_de(&candidatos[0], monitor));
        unsafe {
            rellenar(hdc, &caja, FONDO_BARRA);
            marco(hdc, &caja, BORDE_BARRA);
            escribir(hdc, &caja, &texto);
        }
    }

    /// Pinta la superposición completa en `destino` (doble búfer: sin parpadeo).
    ///
    /// # Safety
    /// `destino` debe ser un contexto de dispositivo válido.
    pub unsafe fn pintar(&mut self, destino: HDC) -> windows::core::Result<()> {
        self.asegurar_gdi()?;
        let gdi = self.gdi.as_ref().expect("creado arriba");
        let (ancho, alto) = (self.trabajo.ancho, self.trabajo.alto);
        unsafe {
            let mem = CreateCompatibleDC(Some(destino));
            let bufer = CreateCompatibleBitmap(destino, ancho, alto);
            let bufer_anterior = SelectObject(mem, bufer.into());
            let origen = CreateCompatibleDC(Some(destino));

            let anterior = SelectObject(origen, gdi.oscuro.mapa.into());
            let _ = BitBlt(mem, 0, 0, ancho, alto, Some(origen), 0, 0, SRCCOPY);
            SelectObject(mem, gdi.fuente.into());
            SetBkMode(mem, TRANSPARENT);
            SetTextColor(mem, BLANCO);

            let monitor_raton = monitor_de(
                &Rect::nuevo(self.raton.0, self.raton.1, 1, 1),
                &self.monitores,
            );
            match self.seleccion {
                Some(s) => {
                    SelectObject(origen, gdi.claro.mapa.into());
                    let _ = BitBlt(
                        mem,
                        s.x,
                        s.y,
                        s.ancho,
                        s.alto,
                        Some(origen),
                        s.x,
                        s.y,
                        SRCCOPY,
                    );
                    marco(mem, &s.inflado(1), ACENTO);
                    let monitor = monitor_de(&s, &self.monitores);

                    // Tiradores para redimensionar.
                    if matches!(
                        self.arrastre,
                        Arrastre::Ninguno
                            | Arrastre::Redimensionando { .. }
                            | Arrastre::MoviendoSeleccion { .. }
                    ) {
                        let t = self.px(7);
                        let (xs, ys) = (
                            [s.x, s.x + s.ancho / 2, s.derecha()],
                            [s.y, s.y + s.alto / 2, s.abajo()],
                        );
                        for (i, x) in xs.iter().enumerate() {
                            for (j, y) in ys.iter().enumerate() {
                                if i == 1 && j == 1 {
                                    continue;
                                }
                                let r = Rect::nuevo(x - t / 2, y - t / 2, t, t);
                                rellenar(mem, &r, BLANCO);
                                marco(mem, &r, ACENTO);
                            }
                        }
                    }

                    let texto = format!("{} × {}", s.ancho, s.alto);
                    let etiqueta =
                        posicion_etiqueta(&s, &monitor, self.px(96), self.px(24), self.px(6));
                    rellenar(mem, &etiqueta, FONDO_BARRA);
                    escribir(mem, &etiqueta, &texto);

                    if let Arrastre::Censurando(inicio, fin) = self.arrastre {
                        let zona = Rect::desde_puntos(inicio, fin).interseccion(&s);
                        if !zona.vacio() {
                            marco(mem, &zona, AMARILLO_GDI);
                            marco(mem, &zona.inflado(-1), AMARILLO_GDI);
                        }
                    }
                    // Texto en edición: recuadro discontinuo y cursor.
                    if let Some((i, _)) = self.editando {
                        let escena = self.escena();
                        let caja = escena.caja(&self.anotaciones[i]).inflado(self.px(4));
                        marco(mem, &caja, ACENTO);
                        if let Some(c) = escena.cursor_texto(i) {
                            let col = self.anotaciones[i].color();
                            rellenar(mem, &c, rgb(col[2], col[1], col[0]));
                        }
                    }
                    let botones = self.botones();
                    if let Some((herr, acc)) = self.barras() {
                        self.pintar_barra(mem, &herr, &botones);
                        self.pintar_barra(mem, &acc, &botones);
                    }
                    if let Some(p) = self.rect_paleta() {
                        self.pintar_paleta(mem, &p);
                    }
                    self.pintar_descripcion(mem, &s, &monitor);
                    if let Some(consejo) = self.consejo() {
                        let ancho = medir(mem, &consejo) + self.px(28);
                        let x = monitor.centro().0 - ancho / 2;
                        // Arriba; si tapa una barra o la paleta, abajo.
                        let arriba = Rect::nuevo(x, monitor.y + self.px(16), ancho, self.px(32));
                        let abajo =
                            Rect::nuevo(x, monitor.abajo() - self.px(48), ancho, self.px(32));
                        let mut ocupado: Vec<Rect> =
                            self.barras().map(|(h, a)| vec![h, a]).unwrap_or_default();
                        ocupado.extend(self.rect_paleta());
                        ocupado.push(etiqueta);
                        let libre = |r: &Rect| ocupado.iter().all(|o| o.interseccion(r).vacio());
                        let izquierda = monitor.x + self.px(16);
                        let candidatos = [
                            arriba,
                            abajo,
                            Rect::nuevo(izquierda, arriba.y, ancho, arriba.alto),
                            Rect::nuevo(izquierda, abajo.y, ancho, abajo.alto),
                        ];
                        let aviso = candidatos.into_iter().find(libre).unwrap_or(arriba);
                        rellenar(mem, &aviso, FONDO_BARRA);
                        marco(mem, &aviso, BORDE_BARRA);
                        escribir(mem, &aviso, &consejo);
                    }
                }
                None => {
                    let texto = "Arrastra para elegir el área   ·   Ctrl+A: pantalla completa   ·   Esc para salir";
                    let ancho_aviso = medir(mem, texto) + self.px(32);
                    let aviso = Rect::nuevo(
                        monitor_raton.centro().0 - ancho_aviso / 2,
                        monitor_raton.y + self.px(16),
                        ancho_aviso,
                        self.px(36),
                    );
                    rellenar(mem, &aviso, FONDO_BARRA);
                    marco(mem, &aviso, BORDE_BARRA);
                    escribir(mem, &aviso, texto);
                }
            }

            let _ = BitBlt(destino, 0, 0, ancho, alto, Some(mem), 0, 0, SRCCOPY);
            SelectObject(origen, anterior);
            let _ = DeleteDC(origen);
            SelectObject(mem, bufer_anterior);
            let _ = DeleteObject(bufer.into());
            let _ = DeleteDC(mem);
        }
        Ok(())
    }
}

fn a_rect(r: &Rect) -> RECT {
    RECT {
        left: r.x,
        top: r.y,
        right: r.derecha(),
        bottom: r.abajo(),
    }
}

unsafe fn rellenar(hdc: HDC, r: &Rect, color: COLORREF) {
    unsafe {
        let pincel = CreateSolidBrush(color);
        FillRect(hdc, &a_rect(r), pincel);
        let _ = DeleteObject(pincel.into());
    }
}

unsafe fn marco(hdc: HDC, r: &Rect, color: COLORREF) {
    unsafe {
        let pincel = CreateSolidBrush(color);
        FrameRect(hdc, &a_rect(r), pincel);
        let _ = DeleteObject(pincel.into());
    }
}

unsafe fn escribir(hdc: HDC, r: &Rect, texto: &str) {
    let mut t = Ancho::nuevo(texto);
    let mut rect = a_rect(r);
    unsafe {
        DrawTextW(
            hdc,
            t.sin_nulo(),
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }
}

/// Ancho en píxeles de un texto con la fuente seleccionada en `hdc`.
unsafe fn medir(hdc: HDC, texto: &str) -> i32 {
    let mut t = Ancho::nuevo(texto);
    let mut r = RECT::default();
    unsafe {
        DrawTextW(hdc, t.sin_nulo(), &mut r, DT_SINGLELINE | DT_CALCRECT);
    }
    r.right - r.left
}

// ---------- Ventana ----------

pub const WM_RESULTADO: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 2;
pub const WM_SUPERPOSICION_CERRADA: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 3;
const TEMPORIZADOR_AVISO: usize = 1;

struct Ventana {
    estado: Superposicion,
    aplicacion: HWND,
}

fn punto(lparam: LPARAM) -> Punto {
    (
        (lparam.0 & 0xFFFF) as i16 as i32,
        ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    )
}

/// Abre la superposición sobre todos los monitores. Al terminar envía `WM_RESULTADO`
/// (con un `Box<Resultado>` en `lparam`) y `WM_SUPERPOSICION_CERRADA` a la aplicación.
pub fn abrir(
    aplicacion: HWND,
    captura: Imagen,
    origen: Rect,
    monitores: &[Rect],
) -> windows::core::Result<HWND> {
    unsafe {
        let instancia = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?;
        let clase = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(procedimiento),
            hInstance: instancia.into(),
            hCursor: LoadCursorW(None, IDC_CROSS)?,
            lpszClassName: w!("Encuadre.Superposicion"),
            ..Default::default()
        };
        RegisterClassExW(&clase); // si ya estaba registrada, devuelve 0 y no pasa nada

        let relativos = monitores
            .iter()
            .map(|m| Rect::nuevo(m.x - origen.x, m.y - origen.y, m.ancho, m.alto))
            .collect();
        let ventana = Box::new(Ventana {
            estado: Superposicion {
                compartir: crate::nube::disponible(),
                ..Superposicion::nueva(captura, relativos, 96)
            },
            aplicacion,
        });
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("Encuadre.Superposicion"),
            w!("Encuadre"),
            WS_POPUP,
            origen.x,
            origen.y,
            origen.ancho,
            origen.alto,
            None,
            None,
            Some(instancia.into()),
            Some(Box::into_raw(ventana) as *const c_void),
        )?;
        if let Some(v) = ventana_de(hwnd) {
            v.estado.escala = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        Ok(hwnd)
    }
}

unsafe fn ventana_de<'a>(hwnd: HWND) -> Option<&'a mut Ventana> {
    unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Ventana).as_mut() }
}

/// Abre el cuadro de textos junto a la selección.
unsafe fn abrir_pasos(hwnd: HWND, estado: &Superposicion, foco: usize) {
    let Some(sel) = estado.seleccion else { return };
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd, &mut r);
    }
    let en_pantalla = |x: &Rect| Rect::nuevo(x.x + r.left, x.y + r.top, x.ancho, x.alto);
    let monitor = monitor_de(&sel, &estado.monitores);
    let resultado = pasos::abrir(
        hwnd,
        &estado.textos_pasos(),
        estado.leyenda(),
        foco,
        estado.escala,
        en_pantalla(&sel),
        en_pantalla(&monitor),
    );
    if let Err(e) = resultado {
        crate::rutas::error(&format!("No se pudo abrir el cuadro de textos: {e}"));
    }
}

unsafe extern "system" fn procedimiento(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        if msg == WM_NCCREATE {
            let creacion = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, creacion.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        if msg == WM_NCDESTROY {
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Ventana;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if !p.is_null() {
                drop(Box::from_raw(p));
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let Some(v) = ventana_de(hwnd) else {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        };
        let mayus = GetKeyState(VK_SHIFT.0 as i32) < 0;
        let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;

        let orden = match msg {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                if let Err(e) = v.estado.pintar(hdc) {
                    crate::rutas::error(&format!("No se pudo pintar la superposición: {e}"));
                }
                let _ = EndPaint(hwnd, &ps);
                return LRESULT(0);
            }
            WM_SETCURSOR => {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let mut r = RECT::default();
                let _ = GetWindowRect(hwnd, &mut r);
                let cursor = match v.estado.puntero((p.x - r.left, p.y - r.top)) {
                    Puntero::Mano => IDC_HAND,
                    Puntero::Mover => IDC_SIZEALL,
                    Puntero::Texto => IDC_IBEAM,
                    Puntero::NorteSur => IDC_SIZENS,
                    Puntero::EsteOeste => IDC_SIZEWE,
                    Puntero::NoroesteSureste => IDC_SIZENWSE,
                    Puntero::NoresteSuroeste => IDC_SIZENESW,
                    Puntero::Cruz => IDC_CROSS,
                };
                if let Ok(c) = LoadCursorW(None, cursor) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                v.estado.modificadores(mayus);
                v.estado.raton_abajo(punto(lparam))
            }
            WM_MOUSEMOVE => {
                v.estado.modificadores(mayus);
                v.estado.raton_mueve(punto(lparam))
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                v.estado.raton_arriba(punto(lparam))
            }
            WM_LBUTTONDBLCLK => v.estado.doble_clic(punto(lparam)),
            WM_RBUTTONUP => v.estado.clic_derecho(),
            WM_MOUSEWHEEL => v.estado.rueda(((wparam.0 >> 16) as i16 as i32) / 120),
            WM_KEYDOWN => v.estado.tecla(wparam.0 as u16, ctrl, mayus),
            WM_CHAR => match char::from_u32(wparam.0 as u32) {
                Some(c) if !ctrl || c == '\u{8}' => v.estado.caracter(c),
                _ => Orden::Nada,
            },
            WM_TIMER if wparam.0 == TEMPORIZADOR_AVISO => {
                let _ = KillTimer(Some(hwnd), TEMPORIZADOR_AVISO);
                v.estado.quitar_aviso();
                Orden::Repintar
            }
            // Mensajes del cuadro de textos (el texto se ve en la captura mientras se escribe).
            WM_PASO_TEXTO => {
                let texto = &*(lparam.0 as *const String);
                v.estado.poner_texto(wparam.0, texto);
                Orden::Repintar
            }
            WM_PASOS_LEYENDA => {
                v.estado.poner_leyenda(wparam.0 == 1);
                Orden::Repintar
            }
            WM_PASOS_CERRADO => v.estado.pasos_cerrados(wparam.0 == 1),
            WM_DESTROY => {
                let _ = PostMessageW(
                    Some(v.aplicacion),
                    WM_SUPERPOSICION_CERRADA,
                    WPARAM(0),
                    LPARAM(0),
                );
                return LRESULT(0);
            }
            _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
        };

        match orden {
            Orden::Nada => {}
            Orden::Repintar => {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            Orden::Aviso => {
                SetTimer(Some(hwnd), TEMPORIZADOR_AVISO, 1300, None);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            Orden::Pasos { foco } => {
                let _ = InvalidateRect(Some(hwnd), None, false);
                abrir_pasos(hwnd, &v.estado, foco);
            }
            Orden::MasColores => {
                let _ = InvalidateRect(Some(hwnd), None, false);
                if let Some(c) = crate::dialogos::elegir_color(hwnd, v.estado.color_actual()) {
                    v.estado.poner_color(c);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            Orden::Pegar => {
                if let Some(t) = crate::portapapeles::leer_texto(hwnd) {
                    v.estado.pegar(&t);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            Orden::Terminar(accion) => {
                if let Some(imagen) = v.estado.resultado() {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                    let resultado = Box::into_raw(Box::new(Resultado { imagen, accion }));
                    if PostMessageW(
                        Some(v.aplicacion),
                        WM_RESULTADO,
                        WPARAM(0),
                        LPARAM(resultado as isize),
                    )
                    .is_err()
                    {
                        drop(Box::from_raw(resultado));
                    }
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            Orden::Cerrar => {
                let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod pruebas;
