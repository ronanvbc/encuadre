//! Superposición en Linux: una ventana a pantalla completa por monitor (Wayland no deja que una
//! ventana cubra varios), creada con winit. Cada ventana copia su parte de la imagen que compone
//! `Superposicion` (dibujo por software con softbuffer), igual que en Windows.

use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::{CursorIcon, Fullscreen, Window, WindowId, WindowLevel};

use crate::geometria::{Punto, Rect};
use crate::imagen::Imagen;
use crate::superposicion::{Orden, Puntero, Resultado, Superposicion};
use crate::teclas;

/// Tiempo máximo entre dos clics para que cuenten como doble clic.
const DOBLE_CLIC: Duration = Duration::from_millis(450);

struct Pantalla {
    ventana: Rc<Window>,
    superficie: Surface<Rc<Window>, Rc<Window>>,
    /// Zona del monitor en coordenadas de la superposición.
    monitor: Rect,
    puntero: CursorIcon,
}

struct App {
    captura: Option<Imagen>,
    estado: Option<Superposicion>,
    pantallas: Vec<Pantalla>,
    modificadores: ModifiersState,
    raton: Punto,
    sucio: bool,
    ultimo_clic: Option<(Instant, Punto)>,
    quitar_aviso: Option<Instant>,
    rueda_px: f64,
    resultado: Option<Resultado>,
    error: Option<String>,
}

/// Muestra la superposición sobre la captura y devuelve lo que el usuario decidió
/// (`None` si cerró sin copiar ni guardar).
pub fn ejecutar(captura: Imagen) -> Result<Option<Resultado>, String> {
    let bucle = EventLoop::new().map_err(|e| format!("No hay pantalla gráfica: {e}"))?;
    bucle.set_control_flow(ControlFlow::Wait);
    let mut app = App {
        captura: Some(captura),
        estado: None,
        pantallas: Vec::new(),
        modificadores: ModifiersState::empty(),
        raton: (0, 0),
        sucio: true,
        ultimo_clic: None,
        quitar_aviso: None,
        rueda_px: 0.0,
        resultado: None,
        error: None,
    };
    bucle.run_app(&mut app).map_err(|e| e.to_string())?;
    match app.error {
        Some(e) => Err(e),
        None => Ok(app.resultado),
    }
}

/// Rectángulo que contiene a todos.
fn union(rects: &[Rect]) -> Rect {
    let x0 = rects.iter().map(|r| r.x).min().unwrap_or(0);
    let y0 = rects.iter().map(|r| r.y).min().unwrap_or(0);
    let x1 = rects.iter().map(|r| r.derecha()).max().unwrap_or(0);
    let y1 = rects.iter().map(|r| r.abajo()).max().unwrap_or(0);
    Rect::nuevo(x0, y0, x1 - x0, y1 - y0)
}

fn cursor(p: Puntero) -> CursorIcon {
    match p {
        Puntero::Cruz => CursorIcon::Crosshair,
        Puntero::Mano => CursorIcon::Pointer,
        Puntero::Mover => CursorIcon::Move,
        Puntero::Texto => CursorIcon::Text,
        Puntero::NorteSur => CursorIcon::NsResize,
        Puntero::EsteOeste => CursorIcon::EwResize,
        Puntero::NoroesteSureste => CursorIcon::NwseResize,
        Puntero::NoresteSuroeste => CursorIcon::NeswResize,
    }
}

/// Tecla de winit → código de tecla de la superposición (el de Windows).
fn codigo_tecla(tecla: &Key) -> Option<u16> {
    match tecla {
        Key::Named(NamedKey::Escape) => Some(teclas::ESCAPE),
        Key::Named(NamedKey::Enter) => Some(teclas::ENTER),
        Key::Named(NamedKey::Backspace) => Some(teclas::RETROCESO),
        Key::Named(NamedKey::Tab) => Some(teclas::TABULADOR),
        Key::Named(NamedKey::ArrowUp) => Some(teclas::ARRIBA),
        Key::Named(NamedKey::ArrowDown) => Some(teclas::ABAJO),
        Key::Character(s) => s
            .chars()
            .next()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase() as u16),
        _ => None,
    }
}

impl App {
    fn crear(&mut self, bucle: &ActiveEventLoop) -> Result<(), String> {
        let monitores: Vec<_> = bucle.available_monitors().collect();
        if monitores.is_empty() {
            return Err("No se encontró ningún monitor".into());
        }
        let rects: Vec<Rect> = monitores
            .iter()
            .map(|m| {
                let (p, t) = (m.position(), m.size());
                Rect::nuevo(p.x, p.y, t.width as i32, t.height as i32)
            })
            .collect();
        let todo = union(&rects);
        let mut captura = self.captura.take().ok_or("sin captura")?;
        if (captura.ancho, captura.alto) != (todo.ancho, todo.alto) {
            crate::rutas::info(&format!(
                "La captura mide {}×{} y los monitores {}×{}: se ajusta",
                captura.ancho, captura.alto, todo.ancho, todo.alto
            ));
            captura = captura.escalada(todo.ancho, todo.alto);
        }
        let relativos: Vec<Rect> = rects
            .iter()
            .map(|r| Rect::nuevo(r.x - todo.x, r.y - todo.y, r.ancho, r.alto))
            .collect();
        let ppp = (monitores[0].scale_factor() * 96.0).round() as u32;
        let mut estado = Superposicion::nueva(captura, relativos.clone(), ppp);
        // Aún no disponibles en Linux: se ocultan en vez de fallar.
        estado.compartir = false;
        estado.imprimir = false;
        estado.mas_colores = false;
        self.estado = Some(estado);

        for (monitor, zona) in monitores.into_iter().zip(relativos) {
            let mut atributos = Window::default_attributes()
                .with_title("Encuadre")
                .with_decorations(false)
                .with_resizable(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_position(monitor.position())
                // También el tamaño: sin gestor de ventanas se ignora la pantalla completa.
                .with_inner_size(monitor.size())
                .with_fullscreen(Some(Fullscreen::Borderless(Some(monitor))));
            {
                use winit::platform::wayland::WindowAttributesExtWayland;
                atributos =
                    WindowAttributesExtWayland::with_name(atributos, "encuadre", "encuadre");
            }
            let ventana = Rc::new(bucle.create_window(atributos).map_err(|e| e.to_string())?);
            ventana.set_cursor(CursorIcon::Crosshair);
            let contexto = Context::new(ventana.clone()).map_err(|e| e.to_string())?;
            let superficie = Surface::new(&contexto, ventana.clone()).map_err(|e| e.to_string())?;
            ventana.request_redraw();
            self.pantallas.push(Pantalla {
                ventana,
                superficie,
                monitor: zona,
                puntero: CursorIcon::Crosshair,
            });
        }
        Ok(())
    }

    fn repintar_todo(&mut self) {
        self.sucio = true;
        for p in &self.pantallas {
            p.ventana.request_redraw();
        }
    }

    /// Copia la parte de la imagen compuesta que corresponde a la pantalla `i`.
    fn pintar(&mut self, i: usize) {
        let Some(estado) = self.estado.as_mut() else {
            return;
        };
        if self.sucio {
            estado.componer();
            self.sucio = false;
        }
        let lienzo = estado.lienzo();
        let p = &mut self.pantallas[i];
        let tamano = p.ventana.inner_size();
        let (Some(ancho), Some(alto)) = (
            NonZeroU32::new(tamano.width),
            NonZeroU32::new(tamano.height),
        ) else {
            return;
        };
        if p.superficie.resize(ancho, alto).is_err() {
            return;
        }
        let Ok(mut bufer) = p.superficie.buffer_mut() else {
            return;
        };
        let (w, h) = (tamano.width as i32, tamano.height as i32);
        bufer.fill(0);
        for y in 0..h {
            let gy = p.monitor.y + y;
            if gy < 0 || gy >= lienzo.alto {
                continue;
            }
            let x0 = p.monitor.x.max(0);
            let x1 = (p.monitor.x + w).min(lienzo.ancho);
            if x1 <= x0 {
                continue;
            }
            let origen = &lienzo.datos
                [((gy * lienzo.ancho + x0) * 4) as usize..((gy * lienzo.ancho + x1) * 4) as usize];
            let destino = &mut bufer[(y * w + (x0 - p.monitor.x)) as usize..][..(x1 - x0) as usize];
            for (d, s) in destino.iter_mut().zip(origen.as_chunks::<4>().0) {
                // BGRA → 0x00RRGGBB
                *d = u32::from_le_bytes([s[0], s[1], s[2], 0]);
            }
        }
        let _ = bufer.present();
    }

    fn aplicar(&mut self, bucle: &ActiveEventLoop, orden: Orden) {
        let Some(estado) = self.estado.as_mut() else {
            return;
        };
        match orden {
            Orden::Nada => {}
            Orden::Repintar => self.repintar_todo(),
            Orden::Aviso => {
                self.quitar_aviso = Some(Instant::now() + Duration::from_millis(1300));
                self.repintar_todo();
            }
            Orden::Pasos { foco } => {
                estado.abrir_cuadro_pasos(foco);
                self.repintar_todo();
            }
            Orden::MasColores => {}
            Orden::Pegar => {
                if let Some(t) = crate::linux::portapapeles::leer_texto() {
                    let o = estado.pegar(&t);
                    self.aplicar(bucle, o);
                }
            }
            Orden::Terminar(accion) => {
                if let Some(imagen) = estado.resultado() {
                    self.resultado = Some(Resultado { imagen, accion });
                }
                for p in &self.pantallas {
                    p.ventana.set_visible(false);
                }
                bucle.exit();
            }
            Orden::Cerrar => bucle.exit(),
        }
    }

    fn actualizar_puntero(&mut self, i: usize) {
        let Some(estado) = &self.estado else { return };
        let icono = cursor(estado.puntero(self.raton));
        let p = &mut self.pantallas[i];
        if p.puntero != icono {
            p.ventana.set_cursor(icono);
            p.puntero = icono;
        }
    }

    fn tecla(&mut self, evento: &KeyEvent) -> Vec<Orden> {
        let Some(estado) = self.estado.as_mut() else {
            return Vec::new();
        };
        let ctrl = self.modificadores.control_key();
        let mayus = self.modificadores.shift_key();
        let mut ordenes = Vec::new();
        // Con Ctrl, la letra de la tecla sin modificadores (Ctrl+C → «C»).
        let tecla = evento.key_without_modifiers();
        if let Some(vk) = codigo_tecla(&tecla) {
            ordenes.push(estado.tecla(vk, ctrl, mayus));
        }
        // Como en Windows: tras la tecla, el carácter escrito (si se está escribiendo un texto).
        if tecla == Key::Named(NamedKey::Backspace) {
            ordenes.push(estado.caracter('\u{8}'));
        } else if !ctrl && let Some(texto) = &evento.text {
            for c in texto.chars().filter(|c| *c as u32 >= 0x20) {
                ordenes.push(estado.caracter(c));
            }
        }
        ordenes
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, bucle: &ActiveEventLoop) {
        if !self.pantallas.is_empty() {
            return;
        }
        if let Err(e) = self.crear(bucle) {
            self.error = Some(e);
            bucle.exit();
        }
    }

    fn window_event(&mut self, bucle: &ActiveEventLoop, id: WindowId, evento: WindowEvent) {
        let Some(i) = self.pantallas.iter().position(|p| p.ventana.id() == id) else {
            return;
        };
        let monitor = self.pantallas[i].monitor;
        let global = |p: PhysicalPosition<f64>| {
            (
                monitor.x + p.x.floor() as i32,
                monitor.y + p.y.floor() as i32,
            )
        };
        let ordenes: Vec<Orden> = match evento {
            WindowEvent::CloseRequested => vec![Orden::Cerrar],
            WindowEvent::RedrawRequested => {
                self.pintar(i);
                Vec::new()
            }
            WindowEvent::Resized(_) => {
                self.pantallas[i].ventana.request_redraw();
                Vec::new()
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modificadores = m.state();
                Vec::new()
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.raton = global(position);
                let Some(estado) = self.estado.as_mut() else {
                    return;
                };
                estado.modificadores(self.modificadores.shift_key());
                let o = estado.raton_mueve(self.raton);
                self.actualizar_puntero(i);
                vec![o]
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let p = self.raton;
                let Some(estado) = self.estado.as_mut() else {
                    return;
                };
                estado.modificadores(self.modificadores.shift_key());
                match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        let ahora = Instant::now();
                        let doble = self.ultimo_clic.is_some_and(|(t, q)| {
                            ahora - t < DOBLE_CLIC
                                && (q.0 - p.0).abs() <= 4
                                && (q.1 - p.1).abs() <= 4
                        });
                        if doble {
                            self.ultimo_clic = None;
                            vec![estado.doble_clic(p)]
                        } else {
                            self.ultimo_clic = Some((ahora, p));
                            vec![estado.raton_abajo(p)]
                        }
                    }
                    (MouseButton::Left, ElementState::Released) => vec![estado.raton_arriba(p)],
                    (MouseButton::Right, ElementState::Released) => vec![estado.clic_derecho()],
                    _ => Vec::new(),
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let pasos = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y.round() as i32,
                    MouseScrollDelta::PixelDelta(p) => {
                        self.rueda_px += p.y;
                        let pasos = (self.rueda_px / 40.0).trunc();
                        self.rueda_px -= pasos * 40.0;
                        pasos as i32
                    }
                };
                match (pasos, self.estado.as_mut()) {
                    (0, _) | (_, None) => Vec::new(),
                    (n, Some(estado)) => vec![estado.rueda(n)],
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.tecla(&event)
            }
            _ => Vec::new(),
        };
        for o in ordenes {
            self.aplicar(bucle, o);
        }
    }

    fn about_to_wait(&mut self, bucle: &ActiveEventLoop) {
        match self.quitar_aviso {
            Some(t) if Instant::now() >= t => {
                self.quitar_aviso = None;
                if let Some(e) = self.estado.as_mut() {
                    e.quitar_aviso();
                }
                self.repintar_todo();
                bucle.set_control_flow(ControlFlow::Wait);
            }
            Some(t) => bucle.set_control_flow(ControlFlow::WaitUntil(t)),
            None => bucle.set_control_flow(ControlFlow::Wait),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn union_de_monitores() {
        let r = union(&[
            Rect::nuevo(0, 0, 1920, 1080),
            Rect::nuevo(1920, -200, 1280, 1024),
        ]);
        assert_eq!(r, Rect::nuevo(0, -200, 3200, 1280));
    }

    #[test]
    fn teclas_de_winit() {
        assert_eq!(
            codigo_tecla(&Key::Named(NamedKey::Escape)),
            Some(teclas::ESCAPE)
        );
        assert_eq!(codigo_tecla(&Key::Character("c".into())), Some(0x43));
        assert_eq!(codigo_tecla(&Key::Character("ñ".into())), None);
    }
}
