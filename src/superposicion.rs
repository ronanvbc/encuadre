//! Superposición de captura: la pantalla congelada y oscurecida; el usuario elige el área
//! (y la mueve o redimensiona), la anota, censura zonas y decide qué hacer con ella.
//!
//! La lógica (`Superposicion`) no depende de la ventana: se prueba dibujando en memoria.
//! Capas: `trabajo` (captura con censuras) + anotaciones = `vista`, que es lo que se pinta y
//! lo que se entrega. Al cambiar algo solo se recomponen las zonas afectadas.

use std::rc::Rc;

use crate::anotaciones::{
    AMARILLO, Anotacion, Color, Disposicion, Escena, Estilo, Mascara, ModoTextos, PALETA, ROJO,
    Rotulador, caja_redondeada, cajas_cambiadas, circulo, insignia, linea, pintar_mascara,
};
use crate::cuadro_pasos::{self, CuadroPasos, ParteCuadro};
use crate::geometria::{
    Punto, Rect, Zona, dentro_de, monitor_de, posicion_barra, posicion_etiqueta, redimensionar,
    restringir_45, restringir_cuadrado, zona_en,
};
use crate::iconos::{self, Icono};
use crate::imagen::Imagen;
use crate::teclas;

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

/// Colores de la interfaz (BGRA).
const BORDE_BARRA_BGRA: Color = [78, 70, 70, 255];
const BLANCO_BGRA: Color = [255, 255, 255, 255];
const AMARILLO_UI: Color = [0, 210, 255, 255];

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
    pub(crate) monitores: Vec<Rect>,
    pub(crate) seleccion: Option<Rect>,
    arrastre: Arrastre,
    herramienta: Option<Herramienta>,
    anotaciones: Vec<Anotacion>,
    modo: ModoTextos,
    historial: Vec<Cambio>,
    rehacer: Vec<Cambio>,
    pub(crate) escala: f32,
    raton: Punto,
    mayus: bool,
    /// La vista oscurecida (fondo fuera de la selección) y la imagen que se pinta.
    oscuro: Imagen,
    lienzo: Imagen,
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
    /// Se puede imprimir en este sistema: si no, no se muestra «Imprimir».
    pub imprimir: bool,
    /// Hay selector de color del sistema: si no, la paleta no muestra «Más colores…».
    pub mas_colores: bool,
    /// Cuadro de textos de los pasos dibujado en la superposición (si está abierto).
    cuadro: Option<CuadroPasos>,
}

impl Superposicion {
    pub fn nueva(captura: Imagen, monitores: Vec<Rect>, ppp: u32) -> Self {
        let mut oscuro = Imagen::nueva(captura.ancho, captura.alto, [0, 0, 0, 255]);
        captura.oscurecer_en(&mut oscuro.datos, &captura.limites());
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
            oscuro,
            lienzo: Imagen::nueva(0, 0, [0; 4]),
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
            imprimir: true,
            mas_colores: true,
            cuadro: None,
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
        if self.cuadro.is_some() {
            return Orden::Nada;
        }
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

    /// Abre el cuadro de textos dibujado en la superposición (sistemas sin cuadro nativo).
    #[cfg_attr(windows, allow(dead_code))] // Windows usa el cuadro nativo
    pub fn abrir_cuadro_pasos(&mut self, foco: usize) {
        if self.respaldo.is_none() {
            self.respaldo = Some((self.textos_pasos(), self.modo));
        }
        self.cuadro = Some(CuadroPasos::nuevo(
            self.textos_pasos(),
            foco,
            self.leyenda(),
        ));
    }

    #[cfg(test)]
    pub fn cuadro_abierto(&self) -> bool {
        self.cuadro.is_some()
    }

    /// Dónde va el cuadro: centrado en la selección, sin salirse del monitor.
    fn rect_cuadro(&self) -> Option<Rect> {
        let c = self.cuadro.as_ref()?;
        let sel = self.seleccion?;
        let (ancho, alto) = c.tamano();
        let (ancho, alto) = (self.px(ancho), self.px(alto));
        let (cx, cy) = sel.centro();
        Some(dentro_de(
            &Rect::nuevo(cx - ancho / 2, cy - alto / 2, ancho, alto),
            &monitor_de(&sel, &self.monitores),
        ))
    }

    fn parte_cuadro_en(&self, p: Punto) -> Option<ParteCuadro> {
        let (c, caja) = (self.cuadro.as_ref()?, self.rect_cuadro()?);
        c.parte_en(&caja, |v| self.px(v), p)
    }

    fn cerrar_cuadro(&mut self, aceptado: bool) -> Orden {
        self.cuadro = None;
        self.pasos_cerrados(aceptado)
    }

    /// Lo escrito en el campo con el foco pasa al paso (se ve en la captura al momento).
    fn cuadro_cambiado(&mut self) -> Orden {
        let Some(c) = &self.cuadro else {
            return Orden::Nada;
        };
        let (k, texto) = (c.foco, c.textos[c.foco].clone());
        self.poner_texto(k, &texto);
        Orden::Repintar
    }

    fn tecla_en_cuadro(&mut self, vk: u16, ctrl: bool, mayus: bool) -> Orden {
        let Some(c) = &mut self.cuadro else {
            return Orden::Nada;
        };
        match (vk, ctrl) {
            (teclas::ESCAPE, _) => self.cerrar_cuadro(false),
            (teclas::ENTER, _) if c.foco + 1 < c.textos.len() => {
                c.foco += 1;
                Orden::Repintar
            }
            (teclas::ENTER, _) => self.cerrar_cuadro(true),
            (teclas::TABULADOR, _) => {
                c.mover_foco(mayus);
                Orden::Repintar
            }
            (teclas::ARRIBA, _) => {
                c.mover_foco(true);
                Orden::Repintar
            }
            (teclas::ABAJO, _) => {
                c.mover_foco(false);
                Orden::Repintar
            }
            (0x56, true) => Orden::Pegar, // Ctrl+V
            _ => Orden::Nada,
        }
    }

    fn clic_en_cuadro(&mut self, p: Punto) -> Orden {
        match self.parte_cuadro_en(p) {
            Some(ParteCuadro::Campo(i)) => {
                if let Some(c) = &mut self.cuadro {
                    c.foco = i;
                }
                Orden::Repintar
            }
            Some(ParteCuadro::Leyenda) => {
                let si = self.cuadro.as_mut().map(|c| {
                    c.leyenda = !c.leyenda;
                    c.leyenda
                });
                self.poner_leyenda(si.unwrap_or(false));
                Orden::Repintar
            }
            Some(ParteCuadro::Aceptar) => self.cerrar_cuadro(true),
            Some(ParteCuadro::Cancelar) => self.cerrar_cuadro(false),
            None => Orden::Nada,
        }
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
        if let Some(cuadro) = &mut self.cuadro {
            match c {
                '\u{8}' => cuadro.borrar(),
                c if (c as u32) < 0x20 => return Orden::Nada,
                c => cuadro.escribir(&c.to_string()),
            }
            return self.cuadro_cambiado();
        }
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
        if let Some(cuadro) = &mut self.cuadro {
            cuadro.escribir(texto);
            return self.cuadro_cambiado();
        }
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
        self.actualizar_oscuro(&z);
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
        let (compartir, imprimir) = (self.compartir, self.imprimir);
        ACCIONES.iter().filter(move |b| match b.0 {
            Boton::Accion(Accion::Compartir) => compartir,
            Boton::Accion(Accion::Imprimir) => imprimir,
            _ => true,
        })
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
        let alto_mas = if self.mas_colores { 34 } else { 0 };
        let (ancho, alto) = (self.px(5 * 30 + 16), self.px(2 * 30 + 44 + alto_mas + 16));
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
        if !self.mas_colores {
            return v;
        }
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
        if self.cuadro.is_some() {
            return match self.parte_cuadro_en(p) {
                Some(ParteCuadro::Campo(_)) => Puntero::Texto,
                Some(_) => Puntero::Mano,
                None => Puntero::Cruz,
            };
        }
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
        if self.cuadro.is_some() {
            self.raton = p;
            return self.clic_en_cuadro(p);
        }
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
        if self.cuadro.is_some() {
            let antes = self.parte_cuadro_en(self.raton);
            self.raton = p;
            return if antes != self.parte_cuadro_en(p) {
                Orden::Repintar
            } else {
                Orden::Nada
            };
        }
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
        if self.cuadro.is_some() {
            return Orden::Nada;
        }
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
        if self.cuadro.is_some() {
            return self.clic_en_cuadro(p);
        }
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
        if self.cuadro.is_some() {
            return Orden::Nada;
        }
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
        if self.cuadro.is_some() {
            return self.tecla_en_cuadro(vk, ctrl, mayus);
        }
        // Escribiendo un texto: las letras llegan por `caracter`; aquí solo las teclas especiales.
        if self.editando.is_some() {
            return match (vk, ctrl) {
                (v, _) if v == teclas::ESCAPE => {
                    self.confirmar_texto();
                    Orden::Repintar
                }
                (v, false) if v == teclas::ENTER && mayus => self.editar_texto(|t| t.push('\n')),
                (v, false) if v == teclas::ENTER => {
                    self.confirmar_texto();
                    Orden::Repintar
                }
                (v, false) if v == teclas::RETROCESO => Orden::Nada, // llega como WM_CHAR
                (0x56, true) => Orden::Pegar,                        // Ctrl+V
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
            (v, _) if v == teclas::ESCAPE => {
                if self.paleta {
                    self.paleta = false;
                    Orden::Repintar
                } else {
                    Orden::Cerrar
                }
            }
            (v, _) if v == teclas::ENTER => self.terminar(Accion::Copiar),
            (0x43, true) => self.terminar(Accion::Copiar),
            (0x53, true) if mayus => self.terminar(Accion::GuardarComo),
            (0x53, true) => self.terminar(Accion::Guardar),
            (0x50, true) if self.imprimir => self.terminar(Accion::Imprimir),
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

    // ---------- Pintado (en memoria, igual en todos los sistemas) ----------

    /// Actualiza la versión oscurecida de una zona de la vista (el fondo fuera de la selección).
    fn actualizar_oscuro(&mut self, zona: &Rect) {
        let r = zona.interseccion(&self.limites());
        self.vista.oscurecer_en(&mut self.oscuro.datos, &r);
    }

    fn consejo(&self) -> Option<String> {
        if let Some(a) = &self.aviso {
            return Some(a.clone());
        }
        if self.cuadro.is_some() {
            return Some("Enter: siguiente   ·   Tab: cambiar de campo   ·   Esc: cancelar".into());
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

    /// Texto de la interfaz (barras, avisos): Segoe UI / sans del sistema, seminegrita, 14 px.
    fn texto_ui(&self, texto: &str) -> Rc<Mascara> {
        self.rotulos.mascara_peso(
            texto,
            self.px(14),
            crate::fuente::SEMINEGRITA,
            Disposicion::Linea,
        )
    }

    /// Ancho de un texto de la interfaz.
    fn medir(&self, texto: &str) -> i32 {
        self.texto_ui(texto).ancho - 2
    }

    /// Escribe un texto de la interfaz centrado en `r` (en blanco, recortado a `r`).
    fn escribir(&self, l: &mut Imagen, r: &Rect, texto: &str) {
        let m = self.texto_ui(texto);
        let (x, y) = (r.x + (r.ancho - m.ancho) / 2, r.y + (r.alto - m.alto) / 2);
        pintar_mascara(l, r, &m, x, y, BLANCO_BGRA);
    }

    /// Caja de la interfaz: fondo oscuro, borde y texto centrado.
    fn cartel(&self, l: &mut Imagen, r: &Rect, texto: &str) {
        l.rellenar(r, FONDO_BARRA_BGRA);
        marco(l, r, BORDE_BARRA_BGRA);
        self.escribir(l, r, texto);
    }

    /// Dibuja una barra (fondo, botones e iconos).
    fn pintar_barra(&self, l: &mut Imagen, barra: &Rect, botones: &[(Boton, Rect)]) {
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
        l.pegar(&img, barra.x, barra.y);
        marco(l, barra, BORDE_BARRA_BGRA);
    }

    fn pintar_paleta(&self, l: &mut Imagen, r: &Rect) {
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
                        let aro = if elegido { ACENTO_BGRA } else { TINTA_BGRA };
                        circulo(&mut img, &todo, c, radio + 3.0, aro);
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
                            Disposicion::Linea,
                        );
                        pintar_mascara(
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
                        linea(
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
        l.pegar(&img, r.x, r.y);
        marco(l, r, BORDE_BARRA_BGRA);
        if let Some((_, mas)) = self
            .elementos_paleta()
            .into_iter()
            .find(|e| e.0 == ElementoPaleta::MasColores)
        {
            self.escribir(l, &mas, "Más colores…");
        }
    }

    /// Descripción del botón bajo el ratón, junto a él y por fuera de la selección.
    fn pintar_descripcion(&self, l: &mut Imagen, sel: &Rect, monitor: &Rect) {
        if self.arrastre != Arrastre::Ninguno || self.paleta || self.cuadro.is_some() {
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
        let ancho = self.medir(&texto) + self.px(20);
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
        self.cartel(l, &caja, &texto);
    }

    /// Dibuja la superposición completa (fondo oscurecido, selección, barras, avisos…) y la
    /// devuelve. La ventana de cada sistema solo tiene que copiar esta imagen a la pantalla.
    /// La última imagen compuesta.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn lienzo(&self) -> &Imagen {
        &self.lienzo
    }

    pub fn componer(&mut self) -> &Imagen {
        let mut l = std::mem::replace(&mut self.lienzo, Imagen::nueva(0, 0, [0; 4]));
        if (l.ancho, l.alto) != (self.oscuro.ancho, self.oscuro.alto) {
            l = Imagen::nueva(self.oscuro.ancho, self.oscuro.alto, [0, 0, 0, 255]);
        }
        l.datos.copy_from_slice(&self.oscuro.datos);
        self.dibujar_interfaz(&mut l);
        self.lienzo = l;
        &self.lienzo
    }

    fn dibujar_interfaz(&self, l: &mut Imagen) {
        let monitor_raton = monitor_de(
            &Rect::nuevo(self.raton.0, self.raton.1, 1, 1),
            &self.monitores,
        );
        let Some(s) = self.seleccion else {
            let texto =
                "Arrastra para elegir el área   ·   Ctrl+A: pantalla completa   ·   Esc para salir";
            let ancho = self.medir(texto) + self.px(32);
            let aviso = Rect::nuevo(
                monitor_raton.centro().0 - ancho / 2,
                monitor_raton.y + self.px(16),
                ancho,
                self.px(36),
            );
            self.cartel(l, &aviso, texto);
            return;
        };
        l.copiar_zona(&self.vista, &s);
        marco(l, &s.inflado(1), ACENTO_BGRA);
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
                    l.rellenar(&r, BLANCO_BGRA);
                    marco(l, &r, ACENTO_BGRA);
                }
            }
        }

        let texto = format!("{} × {}", s.ancho, s.alto);
        let etiqueta = posicion_etiqueta(&s, &monitor, self.px(96), self.px(24), self.px(6));
        l.rellenar(&etiqueta, FONDO_BARRA_BGRA);
        self.escribir(l, &etiqueta, &texto);

        if let Arrastre::Censurando(inicio, fin) = self.arrastre {
            let zona = Rect::desde_puntos(inicio, fin).interseccion(&s);
            if !zona.vacio() {
                marco(l, &zona, AMARILLO_UI);
                marco(l, &zona.inflado(-1), AMARILLO_UI);
            }
        }
        // Texto en edición: recuadro y cursor.
        if let Some((i, _)) = self.editando {
            let escena = self.escena();
            let caja = escena.caja(&self.anotaciones[i]).inflado(self.px(4));
            marco(l, &caja, ACENTO_BGRA);
            if let Some(c) = escena.cursor_texto(i) {
                l.rellenar(&c, self.anotaciones[i].color());
            }
        }
        let botones = self.botones();
        if let Some((herr, acc)) = self.barras() {
            self.pintar_barra(l, &herr, &botones);
            self.pintar_barra(l, &acc, &botones);
        }
        if let Some(p) = self.rect_paleta() {
            self.pintar_paleta(l, &p);
        }
        self.pintar_descripcion(l, &s, &monitor);
        if let Some(consejo) = self.consejo() {
            let ancho = self.medir(&consejo) + self.px(28);
            let x = monitor.centro().0 - ancho / 2;
            // Arriba; si tapa una barra, la paleta o el tamaño, en otro sitio libre.
            let arriba = Rect::nuevo(x, monitor.y + self.px(16), ancho, self.px(32));
            let abajo = Rect::nuevo(x, monitor.abajo() - self.px(48), ancho, self.px(32));
            let mut ocupado: Vec<Rect> = self.barras().map(|(h, a)| vec![h, a]).unwrap_or_default();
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
            self.cartel(l, &aviso, &consejo);
        }
        if let (Some(c), Some(caja)) = (&self.cuadro, self.rect_cuadro()) {
            self.pintar_cuadro(l, c, &caja);
        }
    }

    /// Texto con fuente, peso y color dados; alineado a la izquierda (o centrado) y recortado a `r`.
    #[allow(clippy::too_many_arguments)]
    fn texto_en(
        &self,
        l: &mut Imagen,
        r: &Rect,
        texto: &str,
        px: i32,
        peso: i32,
        color: Color,
        centrado: bool,
    ) {
        let m = self
            .rotulos
            .mascara_peso(texto, self.px(px), peso, Disposicion::Linea);
        let x = if centrado {
            r.x + (r.ancho - m.ancho) / 2
        } else {
            r.x
        };
        pintar_mascara(l, r, &m, x, r.y + (r.alto - m.alto) / 2, color);
    }

    /// Cuadro «Textos de los pasos» (claro, como un diálogo del sistema).
    fn pintar_cuadro(&self, l: &mut Imagen, c: &CuadroPasos, caja: &Rect) {
        use crate::fuente::{NEGRITA, NORMAL};
        const FONDO: Color = [250, 250, 250, 255];
        const BORDE: Color = [200, 196, 196, 255];
        const GRIS: Color = [128, 122, 122, 255];
        const TINTA: Color = [36, 32, 32, 255];
        let px = |v: i32| self.px(v);
        caja_redondeada(
            l,
            &caja.inflado(px(1)),
            &caja.inflado(px(1)),
            px(10) as f32,
            FONDO,
            BORDE,
            1.5,
        );
        let ancho_util = caja.ancho - 2 * px(cuadro_pasos::MARGEN);
        let x = caja.x + px(cuadro_pasos::MARGEN);
        self.texto_en(
            l,
            &Rect::nuevo(x, caja.y + px(10), ancho_util, px(22)),
            "Textos de los pasos",
            16,
            NEGRITA,
            TINTA,
            false,
        );
        self.texto_en(
            l,
            &Rect::nuevo(x, caja.y + px(32), ancho_util, px(18)),
            "Escribe qué indica cada número: se ve en la captura mientras escribes.",
            12,
            NORMAL,
            GRIS,
            false,
        );
        let pasos: Vec<Color> = self.escena().pasos().map(|p| p.4).collect();
        let encima = self.parte_cuadro_en(self.raton);
        for (parte, r) in c.partes(caja, px) {
            match parte {
                ParteCuadro::Campo(i) => {
                    let centro = (x + px(cuadro_pasos::DIAMETRO) / 2, r.y + r.alto / 2);
                    let color = pasos.get(i).copied().unwrap_or(ROJO);
                    insignia(
                        l,
                        caja,
                        centro,
                        i + 1,
                        px(cuadro_pasos::DIAMETRO) as f32 / 2.0 - 1.5,
                        color,
                        &self.rotulos,
                        px(15),
                    );
                    let foco = c.foco == i;
                    l.rellenar(&r, [255, 255, 255, 255]);
                    marco(l, &r, if foco { ACENTO_BGRA } else { BORDE });
                    if foco {
                        marco(l, &r.inflado(-1), ACENTO_BGRA);
                    }
                    let interior = r.inflado(-px(8));
                    let texto = &c.textos[i];
                    let m = self.rotulos.mascara(
                        if texto.is_empty() { " " } else { texto },
                        px(15),
                        false,
                        Disposicion::Linea,
                    );
                    // Si no cabe, se ve el final (donde se escribe).
                    let tx = if m.ancho > interior.ancho {
                        interior.derecha() - m.ancho
                    } else {
                        interior.x
                    };
                    if texto.is_empty() && !foco {
                        self.texto_en(
                            l,
                            &interior,
                            &format!("Qué indica el número {}", i + 1),
                            15,
                            NORMAL,
                            GRIS,
                            false,
                        );
                    } else {
                        pintar_mascara(
                            l,
                            &interior,
                            &m,
                            tx,
                            interior.y + (interior.alto - m.alto) / 2,
                            TINTA,
                        );
                    }
                    if foco {
                        let fin = if texto.is_empty() {
                            interior.x
                        } else {
                            tx + m.ancho + px(1)
                        };
                        l.rellenar(
                            &Rect::nuevo(
                                fin.min(interior.derecha() - 1),
                                interior.y + px(3),
                                px(2).max(1),
                                interior.alto - px(6),
                            ),
                            TINTA,
                        );
                    }
                }
                ParteCuadro::Leyenda => {
                    let lado = px(16);
                    let casilla = Rect::nuevo(r.x, r.y + (r.alto - lado) / 2, lado, lado);
                    if c.leyenda {
                        l.rellenar(&casilla, ACENTO_BGRA);
                        let (a, b, d) = (
                            (
                                casilla.x as f32 + lado as f32 * 0.22,
                                casilla.y as f32 + lado as f32 * 0.52,
                            ),
                            (
                                casilla.x as f32 + lado as f32 * 0.42,
                                casilla.y as f32 + lado as f32 * 0.72,
                            ),
                            (
                                casilla.x as f32 + lado as f32 * 0.78,
                                casilla.y as f32 + lado as f32 * 0.3,
                            ),
                        );
                        linea(l, &casilla, a, b, px(2) as f32, [255, 255, 255, 255]);
                        linea(l, &casilla, b, d, px(2) as f32, [255, 255, 255, 255]);
                    } else {
                        l.rellenar(&casilla, [255, 255, 255, 255]);
                        marco(
                            l,
                            &casilla,
                            if encima == Some(parte) {
                                ACENTO_BGRA
                            } else {
                                GRIS
                            },
                        );
                    }
                    let texto = Rect::nuevo(
                        casilla.derecha() + px(8),
                        r.y,
                        r.ancho - lado - px(8),
                        r.alto,
                    );
                    self.texto_en(
                        l,
                        &texto,
                        "Mostrar los textos como leyenda, en una esquina",
                        14,
                        NORMAL,
                        TINTA,
                        false,
                    );
                }
                ParteCuadro::Aceptar | ParteCuadro::Cancelar => {
                    let aceptar = parte == ParteCuadro::Aceptar;
                    let (fondo, tinta) = match (aceptar, encima == Some(parte)) {
                        (true, false) => (ACENTO_BGRA, [255, 255, 255, 255]),
                        (true, true) => ([255, 160, 80, 255], [255, 255, 255, 255]),
                        (false, false) => ([232, 228, 228, 255], TINTA),
                        (false, true) => ([216, 212, 212, 255], TINTA),
                    };
                    caja_redondeada(l, &r, &r, px(6) as f32, fondo, fondo, 0.0);
                    let texto = if aceptar { "Aceptar" } else { "Cancelar" };
                    self.texto_en(
                        l,
                        &r,
                        texto,
                        14,
                        if aceptar { NEGRITA } else { NORMAL },
                        tinta,
                        true,
                    );
                }
            }
        }
    }
}

/// Borde de 1 píxel (recortado a la imagen).
fn marco(l: &mut Imagen, r: &Rect, color: Color) {
    l.rellenar(&Rect::nuevo(r.x, r.y, r.ancho, 1), color);
    l.rellenar(&Rect::nuevo(r.x, r.abajo() - 1, r.ancho, 1), color);
    l.rellenar(&Rect::nuevo(r.x, r.y, 1, r.alto), color);
    l.rellenar(&Rect::nuevo(r.derecha() - 1, r.y, 1, r.alto), color);
}

#[cfg(test)]
mod pruebas;
