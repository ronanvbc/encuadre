//! Ventana de la superposición en Windows: recibe ratón y teclado, se los pasa a
//! `Superposicion` y copia a la pantalla la imagen que esta compone.

use std::ffi::c_void;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, DIB_RGB_COLORS, EndPaint, InvalidateRect, PAINTSTRUCT, SetDIBitsToDevice,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VK_CONTROL, VK_SHIFT,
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

use crate::geometria::{Punto, Rect, monitor_de};
use crate::imagen::Imagen;
use crate::superposicion::{Orden, Puntero, Resultado, Superposicion};
use crate::win::captura::cabecera_32;
use crate::win::pasos::{self, WM_PASO_TEXTO, WM_PASOS_CERRADO, WM_PASOS_LEYENDA};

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
        let mut estado = Superposicion::nueva(captura, relativos, 96);
        estado.compartir = crate::nube::disponible();
        let ventana = Box::new(Ventana { estado, aplicacion });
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

/// Copia a la pantalla la imagen compuesta por la superposición.
unsafe fn pintar(hwnd: HWND, estado: &mut Superposicion) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let imagen = estado.componer();
        SetDIBitsToDevice(
            hdc,
            0,
            0,
            imagen.ancho as u32,
            imagen.alto as u32,
            0,
            0,
            0,
            imagen.alto as u32,
            imagen.datos.as_ptr() as *const _,
            &cabecera_32(imagen.ancho, imagen.alto),
            DIB_RGB_COLORS,
        );
        let _ = EndPaint(hwnd, &ps);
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
                pintar(hwnd, &mut v.estado);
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
                if let Some(c) = crate::win::dialogos::elegir_color(hwnd, v.estado.color_actual()) {
                    v.estado.poner_color(c);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            Orden::Pegar => {
                if let Some(t) = crate::win::portapapeles::leer_texto(hwnd) {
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
