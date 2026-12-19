//! Ventana «Opciones de Encuadre»: cuenta de Google, teclas, carpeta y arranque con Windows.
//! Pensada para cualquiera: pocas opciones, todas con palabras normales.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_WINDOW, CreateFontW,
    CreateSolidBrush, DEFAULT_CHARSET, DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER,
    DeleteObject, DrawTextW, EndPaint, FW_NORMAL, FW_SEMIBOLD, FillRect, GetMonitorInfoW,
    GetSysColorBrush, HBRUSH, HDC, HFONT, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromPoint, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SelectObject, SetBkMode, SetTextColor,
    TRANSPARENT,
};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CreateWindowExW, DLGC_WANTALLKEYS, DefWindowProcW, DestroyWindow, GWLP_USERDATA,
    GetClientRect, GetCursorPos, GetDlgItem, GetParent, GetWindowLongPtrW, HMENU, IDC_ARROW,
    LoadCursorW, LoadIconW, MB_ICONWARNING, MB_OK, MSG, MessageBoxW, RegisterClassExW, SW_SHOW,
    SWP_NOMOVE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
    SetWindowTextW, ShowWindow, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND,
    WM_CTLCOLORSTATIC, WM_DESTROY, WM_GETDLGCODE, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS,
    WM_LBUTTONDOWN, WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_SETFOCUS, WM_SETFONT, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_EX_APPWINDOW, WS_EX_CONTROLPARENT,
    WS_EX_DLGMODALFRAME, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use crate::nube;
use crate::win::opciones::{
    Atajo, MOD_ALT, MOD_CONTROL, MOD_MAYUS, MOD_WIN, Opciones, inicia_con_windows,
};
use crate::win::texto::Ancho;

/// Lo que la ventana pide a la aplicación.
pub struct Acciones {
    /// Aplica y guarda las opciones; `Err` con el mensaje para el usuario si no se pudo.
    pub aplicar: fn(&Opciones, bool) -> Result<(), String>,
    pub iniciar_sesion: fn(),
    pub cerrar_sesion: fn(),
}

const ID_ACEPTAR: usize = 1;
const ID_CANCELAR: usize = 2;
const ID_GOOGLE_TEXTO: usize = 10;
const ID_GOOGLE_BOTON: usize = 11;
const ID_CAJA_CAPTURA: usize = 20;
const ID_CAJA_PANTALLA: usize = 21;
const ID_AYUDA_TECLAS: usize = 22;
const ID_CARPETA_TEXTO: usize = 30;
const ID_CARPETA_BOTON: usize = 31;
const ID_INICIO: usize = 40;

const BN_CLICKED: u32 = 0;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const DM_GETDEFID: u32 = 0x0400;
const DC_HASDEFID: isize = 0x534B;
const BS_PUSHBUTTON: u32 = 0;
const BS_DEFPUSHBUTTON: u32 = 1;
const BS_AUTOCHECKBOX: u32 = 3;
const SS_NOPREFIX: u32 = 0x80;
const SS_PATHELLIPSIS: u32 = 0x8000;
const SS_CENTERIMAGE: u32 = 0x200;

const VK_IMPR_PANT: u32 = 0x2C;
const VK_RETROCESO: u32 = 0x08;

/// Ventana abierta (para `IsDialogMessageW`: Tab, Enter y Esc).
static ACTIVA: AtomicIsize = AtomicIsize::new(0);

pub fn activa() -> Option<HWND> {
    let h = ACTIVA.load(Ordering::SeqCst);
    (h != 0).then_some(HWND(h as *mut _))
}

struct Ventana {
    escala: f32,
    fuente: HFONT,
    titulos: HFONT,
    pincel_fondo: HBRUSH,
    acciones: Acciones,
    carpeta: RefCell<PathBuf>,
    carpeta_por_defecto: PathBuf,
    /// Cajas de teclas (para la tecla que llega como atajo global mientras está abierta).
    cajas: [isize; 2],
}

impl Ventana {
    fn px(&self, v: i32) -> i32 {
        (v as f32 * self.escala).round() as i32
    }
}

impl Drop for Ventana {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.fuente.into());
            let _ = DeleteObject(self.titulos.into());
            let _ = DeleteObject(self.pincel_fondo.into());
        }
    }
}

fn fuente(tamano: f32, peso: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -(tamano.round() as i32),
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
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        )
    }
}

/// Crea un control hijo.
#[allow(clippy::too_many_arguments)]
unsafe fn hijo(
    padre: HWND,
    clase: PCWSTR,
    texto: &str,
    estilo: u32,
    id: usize,
    r: (i32, i32, i32, i32),
    fuente: HFONT,
) -> windows::core::Result<HWND> {
    let t = Ancho::nuevo(texto);
    unsafe {
        let h = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            clase,
            t.pcwstr(),
            WS_CHILD | WS_VISIBLE | WINDOW_STYLE(estilo),
            r.0,
            r.1,
            r.2,
            r.3,
            Some(padre),
            Some(HMENU(id as *mut _)),
            None,
            None,
        )?;
        SendMessageW(
            h,
            WM_SETFONT,
            Some(WPARAM(fuente.0 as usize)),
            Some(LPARAM(1)),
        );
        Ok(h)
    }
}

fn registrar_clases(instancia: HINSTANCE) -> windows::core::Result<()> {
    unsafe {
        let flecha = LoadCursorW(None, IDC_ARROW)?;
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedimiento),
            hInstance: instancia,
            hCursor: flecha,
            hIcon: LoadIconW(
                Some(instancia),
                PCWSTR(std::ptr::without_provenance(1)), /* recurso 1: el icono */
            )
            .unwrap_or_default(),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: w!("Encuadre.Opciones"),
            ..Default::default()
        });
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(caja_procedimiento),
            hInstance: instancia,
            hCursor: flecha,
            lpszClassName: w!("Encuadre.CajaTeclas"),
            ..Default::default()
        });
    }
    Ok(())
}

/// Abre la ventana (o la trae al frente si ya está abierta). `fuera`: fuera de la pantalla (pruebas).
pub fn abrir(
    opciones: &Opciones,
    carpeta_por_defecto: PathBuf,
    acciones: Acciones,
    fuera: bool,
) -> windows::core::Result<HWND> {
    if let Some(v) = activa() {
        unsafe {
            let _ = SetForegroundWindow(v);
        }
        return Ok(v);
    }
    unsafe {
        let instancia: HINSTANCE =
            windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?.into();
        registrar_clases(instancia)?;
        let escala = GetDpiForSystem().max(96) as f32 / 96.0;
        let datos = Box::new(Ventana {
            escala,
            fuente: fuente(15.0 * escala, FW_NORMAL.0 as i32),
            titulos: fuente(17.0 * escala, FW_SEMIBOLD.0 as i32),
            pincel_fondo: CreateSolidBrush(COLORREF(0x00FF_FFFF)),
            acciones,
            carpeta: RefCell::new(opciones.carpeta_capturas()),
            carpeta_por_defecto,
            cajas: [0, 0],
        });
        let estilo = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let extendido = WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT | WS_EX_APPWINDOW;
        let hwnd = CreateWindowExW(
            extendido,
            w!("Encuadre.Opciones"),
            w!("Opciones de Encuadre"),
            estilo,
            0,
            0,
            100,
            100,
            None,
            None,
            Some(instancia),
            Some(Box::into_raw(datos) as *const _),
        )?;
        let v = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Ventana);
        let alto_cliente = crear_controles(hwnd, v, opciones)?;

        // Tamaño y posición: centrada en el monitor del puntero.
        let ancho_cliente = v.px(ANCHO);
        let mut r = RECT {
            left: 0,
            top: 0,
            right: ancho_cliente,
            bottom: alto_cliente,
        };
        let _ = AdjustWindowRectExForDpi(&mut r, estilo, false, extendido, (96.0 * escala) as u32);
        let (ancho, alto) = (r.right - r.left, r.bottom - r.top);
        let (x, y) = if fuera {
            (-30000, -30000)
        } else {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut info);
            let t = info.rcWork;
            (
                t.left + ((t.right - t.left) - ancho).max(0) / 2,
                t.top + ((t.bottom - t.top) - alto).max(0) / 2,
            )
        };
        SetWindowPos(hwnd, None, x, y, ancho, alto, SWP_NOZORDER)?;
        if fuera {
            let _ = SetWindowPos(hwnd, None, 0, 0, ancho, alto, SWP_NOMOVE | SWP_NOZORDER);
        }

        ACTIVA.store(hwnd.0 as isize, Ordering::SeqCst);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        if let Ok(b) = GetDlgItem(Some(hwnd), ID_ACEPTAR as i32) {
            let _ = SetFocus(Some(b));
        }
        Ok(hwnd)
    }
}

/// Medidas a 96 ppp.
const ANCHO: i32 = 500;
const MARGEN: i32 = 20;
const ALTO_TITULO: i32 = 26;
const ALTO_FILA: i32 = 32;
const ANCHO_BOTON: i32 = 110;
const ALTO_BOTON: i32 = 32;
const SEPARACION: i32 = 22;

/// Crea los controles y devuelve el alto del área cliente.
unsafe fn crear_controles(
    hwnd: HWND,
    v: &mut Ventana,
    opciones: &Opciones,
) -> windows::core::Result<i32> {
    let escala = v.escala;
    let px = |n: i32| (n as f32 * escala).round() as i32;
    let (f, ft) = (v.fuente, v.titulos);
    let util = px(ANCHO - 2 * MARGEN);
    let x0 = px(MARGEN);
    let mut y = px(16);
    unsafe {
        // ── Cuenta de Google (solo si esta copia incluye Google Drive) ──
        if nube::disponible() {
            hijo(
                hwnd,
                w!("STATIC"),
                "Cuenta de Google",
                SS_NOPREFIX,
                0,
                (x0, y, util, px(ALTO_TITULO)),
                ft,
            )?;
            y += px(ALTO_TITULO + 4);
            let ancho_boton = px(190);
            hijo(
                hwnd,
                w!("STATIC"),
                "",
                SS_NOPREFIX,
                ID_GOOGLE_TEXTO,
                (x0, y, util - ancho_boton - px(12), px(44)),
                f,
            )?;
            hijo(
                hwnd,
                w!("BUTTON"),
                "",
                BS_PUSHBUTTON | WS_TABSTOP.0,
                ID_GOOGLE_BOTON,
                (
                    x0 + util - ancho_boton,
                    y + px(4),
                    ancho_boton,
                    px(ALTO_BOTON),
                ),
                f,
            )?;
            y += px(44 + SEPARACION);
        }

        // ── Teclas ──
        hijo(
            hwnd,
            w!("STATIC"),
            "Teclas",
            SS_NOPREFIX,
            0,
            (x0, y, util, px(ALTO_TITULO)),
            ft,
        )?;
        y += px(ALTO_TITULO + 4);
        let ancho_etiqueta = px(220);
        for (i, (texto, id, valor)) in [
            ("Capturar un área", ID_CAJA_CAPTURA, opciones.atajo_captura),
            (
                "Guardar la pantalla entera",
                ID_CAJA_PANTALLA,
                opciones.atajo_pantalla,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            hijo(
                hwnd,
                w!("STATIC"),
                texto,
                SS_NOPREFIX | SS_CENTERIMAGE,
                0,
                (x0, y, ancho_etiqueta, px(ALTO_FILA)),
                f,
            )?;
            let caja = hijo(
                hwnd,
                w!("Encuadre.CajaTeclas"),
                "",
                WS_TABSTOP.0,
                id,
                (x0 + ancho_etiqueta, y, util - ancho_etiqueta, px(ALTO_FILA)),
                f,
            )?;
            establecer(caja, valor);
            v.cajas[i] = caja.0 as isize;
            y += px(ALTO_FILA + 8);
        }
        hijo(
            hwnd,
            w!("STATIC"),
            "Haz clic en un recuadro y pulsa las teclas que quieras usar. \
             Retroceso lo deja sin tecla.",
            SS_NOPREFIX,
            ID_AYUDA_TECLAS,
            (x0, y, util, px(40)),
            f,
        )?;
        y += px(40 + SEPARACION - 6);

        // ── Capturas ──
        hijo(
            hwnd,
            w!("STATIC"),
            "Dónde se guardan las capturas",
            SS_NOPREFIX,
            0,
            (x0, y, util, px(ALTO_TITULO)),
            ft,
        )?;
        y += px(ALTO_TITULO + 4);
        hijo(
            hwnd,
            w!("STATIC"),
            &v.carpeta.borrow().to_string_lossy(),
            SS_NOPREFIX | SS_PATHELLIPSIS | SS_CENTERIMAGE,
            ID_CARPETA_TEXTO,
            (x0, y, util - px(ANCHO_BOTON + 12), px(ALTO_BOTON)),
            f,
        )?;
        hijo(
            hwnd,
            w!("BUTTON"),
            "Cambiar…",
            BS_PUSHBUTTON | WS_TABSTOP.0,
            ID_CARPETA_BOTON,
            (
                x0 + util - px(ANCHO_BOTON),
                y,
                px(ANCHO_BOTON),
                px(ALTO_BOTON),
            ),
            f,
        )?;
        y += px(ALTO_BOTON + SEPARACION);

        let casilla = hijo(
            hwnd,
            w!("BUTTON"),
            "Iniciar Encuadre al encender el equipo",
            BS_AUTOCHECKBOX | WS_TABSTOP.0,
            ID_INICIO,
            (x0, y, util, px(28)),
            f,
        )?;
        SendMessageW(
            casilla,
            BM_SETCHECK,
            Some(WPARAM(inicia_con_windows() as usize)),
            None,
        );
        y += px(28 + SEPARACION + 4);

        // ── Aceptar / Cancelar ──
        let x_cancelar = x0 + util - px(ANCHO_BOTON);
        hijo(
            hwnd,
            w!("BUTTON"),
            "Aceptar",
            BS_DEFPUSHBUTTON | WS_TABSTOP.0,
            ID_ACEPTAR,
            (
                x_cancelar - px(10) - px(ANCHO_BOTON),
                y,
                px(ANCHO_BOTON),
                px(ALTO_BOTON),
            ),
            f,
        )?;
        hijo(
            hwnd,
            w!("BUTTON"),
            "Cancelar",
            BS_PUSHBUTTON | WS_TABSTOP.0,
            ID_CANCELAR,
            (x_cancelar, y, px(ANCHO_BOTON), px(ALTO_BOTON)),
            f,
        )?;
        y += px(ALTO_BOTON + 18);
        actualizar_cuenta_en(hwnd);
    }
    Ok(y)
}

/// Pone al día la parte de la cuenta de Google (al conectar o desconectar).
pub fn actualizar_cuenta() {
    if let Some(v) = activa() {
        actualizar_cuenta_en(v);
    }
}

fn actualizar_cuenta_en(hwnd: HWND) {
    let (texto, boton, activo) = match nube::conectada() {
        Some(correo) => (
            format!("Conectada: {correo}\nCada captura se guarda también en tu Google Drive."),
            "Cerrar sesión",
            true,
        ),
        None if nube::iniciando_sesion() => (
            "Termina de iniciar sesión en el navegador que se ha abierto.".into(),
            "Esperando a Google…",
            false,
        ),
        None => (
            "Guarda tus capturas en Google Drive y compártelas con un enlace.".into(),
            "Iniciar sesión con Google…",
            true,
        ),
    };
    unsafe {
        if let Ok(t) = GetDlgItem(Some(hwnd), ID_GOOGLE_TEXTO as i32) {
            let _ = SetWindowTextW(t, Ancho::nuevo(&texto).pcwstr());
        }
        if let Ok(b) = GetDlgItem(Some(hwnd), ID_GOOGLE_BOTON as i32) {
            let _ = SetWindowTextW(b, Ancho::nuevo(boton).pcwstr());
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow(b, activo);
        }
    }
}

/// Una tecla que llega como atajo global (Impr Pant…) mientras la ventana está abierta: si el
/// foco está en un recuadro, se escribe ahí. Devuelve `true` si la ventana está abierta (así la
/// aplicación no abre una captura mientras se eligen las teclas).
pub fn tecla_global(modificadores: u32, tecla: u32) -> bool {
    let Some(v) = activa() else { return false };
    unsafe {
        let d = &*(GetWindowLongPtrW(v, GWLP_USERDATA) as *const Ventana);
        let foco = GetFocus();
        if d.cajas.contains(&(foco.0 as isize)) {
            establecer(foco, Some(Atajo::nuevo(modificadores & 0xF, tecla)));
        }
    }
    true
}

// ───────────── Recuadro de teclas ─────────────

/// Valor del recuadro: 0 = sin tecla; si no, `(modificadores << 16) | tecla`.
fn establecer(caja: HWND, atajo: Option<Atajo>) {
    let valor = atajo.map_or(0, |a| ((a.modificadores as isize) << 16) | a.tecla as isize);
    unsafe {
        SetWindowLongPtrW(caja, GWLP_USERDATA, valor);
        let _ = InvalidateRect(Some(caja), None, true);
    }
}

fn valor(caja: HWND) -> Option<Atajo> {
    let v = unsafe { GetWindowLongPtrW(caja, GWLP_USERDATA) };
    (v != 0).then(|| Atajo::nuevo((v >> 16) as u32, (v & 0xFFFF) as u32))
}

fn modificadores_pulsados() -> u32 {
    let pulsada = |vk: i32| unsafe { GetKeyState(vk) } < 0;
    let mut m = 0;
    if pulsada(0x11) {
        m |= MOD_CONTROL;
    }
    if pulsada(0x12) {
        m |= MOD_ALT;
    }
    if pulsada(0x10) {
        m |= MOD_MAYUS;
    }
    if pulsada(0x5B) || pulsada(0x5C) {
        m |= MOD_WIN;
    }
    m
}

fn es_modificador(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

unsafe fn pintar_caja(hwnd: HWND) {
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        let con_foco = GetFocus() == hwnd;
        let padre = GetParent(hwnd).unwrap_or_default();
        let v = (GetWindowLongPtrW(padre, GWLP_USERDATA) as *const Ventana).as_ref();
        let grosor = v.map_or(1, |v| v.px(if con_foco { 2 } else { 1 }));

        // Borde (azul con el foco) y fondo blanco.
        let borde = CreateSolidBrush(COLORREF(if con_foco { 0x00D4_7800 } else { 0x008A_8A8A }));
        FillRect(hdc, &r, borde);
        let _ = DeleteObject(borde.into());
        let dentro = RECT {
            left: r.left + grosor,
            top: r.top + grosor,
            right: r.right - grosor,
            bottom: r.bottom - grosor,
        };
        FillRect(hdc, &dentro, GetSysColorBrush(COLOR_WINDOW));

        let (texto, gris) = match valor(hwnd) {
            Some(a) => (a.nombre(), false),
            None if con_foco => ("Pulsa las teclas…".to_string(), true),
            None => ("Sin tecla".to_string(), true),
        };
        if let Some(v) = v {
            SelectObject(hdc, v.fuente.into());
        }
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, COLORREF(if gris { 0x0080_8080 } else { 0x0020_2020 }));
        let mut t = RECT {
            left: dentro.left + v.map_or(8, |v| v.px(8)),
            ..dentro
        };
        let mut a = Ancho::nuevo(&texto);
        DrawTextW(
            hdc,
            a.sin_nulo(),
            &mut t,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let _ = EndPaint(hwnd, &ps);
    }
}

unsafe extern "system" fn caja_procedimiento(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            // Todas las teclas para el recuadro, salvo Tab, Esc y Entrar (las del diálogo).
            WM_GETDLGCODE => {
                let m = lparam.0 as *const MSG;
                if let Some(m) = m.as_ref()
                    && m.message == WM_KEYDOWN
                    && matches!(m.wParam.0, 0x09 | 0x1B | 0x0D)
                {
                    return LRESULT(0);
                }
                LRESULT(DLGC_WANTALLKEYS as isize)
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let vk = wparam.0 as u32;
                if !es_modificador(vk) {
                    let m = modificadores_pulsados();
                    if vk == VK_RETROCESO && m == 0 {
                        establecer(hwnd, None);
                    } else {
                        establecer(hwnd, Some(Atajo::nuevo(m, vk)));
                    }
                }
                LRESULT(0)
            }
            // Windows solo entrega Impr Pant al soltarla.
            WM_KEYUP | WM_SYSKEYUP if wparam.0 as u32 == VK_IMPR_PANT => {
                establecer(
                    hwnd,
                    Some(Atajo::nuevo(modificadores_pulsados(), VK_IMPR_PANT)),
                );
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let _ = SetFocus(Some(hwnd));
                LRESULT(0)
            }
            WM_SETFOCUS | WM_KILLFOCUS => {
                let _ = InvalidateRect(Some(hwnd), None, true);
                LRESULT(0)
            }
            WM_PAINT => {
                pintar_caja(hwnd);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

// ───────────── Ventana ─────────────

fn aviso(hwnd: HWND, texto: &str) {
    let t = Ancho::nuevo(texto);
    unsafe {
        MessageBoxW(
            Some(hwnd),
            t.pcwstr(),
            w!("Opciones de Encuadre"),
            MB_OK | MB_ICONWARNING,
        );
    }
}

/// Lo elegido en la ventana.
fn leer(hwnd: HWND, v: &Ventana) -> (Opciones, bool) {
    unsafe {
        let caja = |id: usize| GetDlgItem(Some(hwnd), id as i32).ok().and_then(valor);
        let carpeta = v.carpeta.borrow().clone();
        let opciones = Opciones {
            atajo_captura: caja(ID_CAJA_CAPTURA),
            atajo_pantalla: caja(ID_CAJA_PANTALLA),
            carpeta: (carpeta != v.carpeta_por_defecto).then_some(carpeta),
        };
        let inicio = GetDlgItem(Some(hwnd), ID_INICIO as i32)
            .map(|c| SendMessageW(c, BM_GETCHECK, None, None).0 == 1)
            .unwrap_or(false);
        (opciones, inicio)
    }
}

fn aceptar(hwnd: HWND, v: &Ventana) {
    let (opciones, inicio) = leer(hwnd, v);
    if opciones.repetidas() {
        aviso(
            hwnd,
            "«Capturar un área» y «Guardar la pantalla entera» tienen las mismas teclas. \
             Cambia una de las dos.",
        );
        return;
    }
    match (v.acciones.aplicar)(&opciones, inicio) {
        Ok(()) => unsafe {
            let _ = DestroyWindow(hwnd);
        },
        Err(e) => aviso(hwnd, &e),
    }
}

fn cambiar_carpeta(hwnd: HWND, v: &Ventana) {
    let actual = v.carpeta.borrow().clone();
    if let Some(nueva) = elegir_carpeta(hwnd, &actual) {
        unsafe {
            if let Ok(t) = GetDlgItem(Some(hwnd), ID_CARPETA_TEXTO as i32) {
                let _ = SetWindowTextW(t, Ancho::nuevo(&nueva.to_string_lossy()).pcwstr());
            }
        }
        *v.carpeta.borrow_mut() = nueva;
    }
}

/// Selector de carpetas de Windows.
fn elegir_carpeta(dueno: HWND, inicial: &std::path::Path) -> Option<PathBuf> {
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    unsafe {
        let iniciado = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let resultado = (|| -> windows::core::Result<PathBuf> {
            let dialogo: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            dialogo.SetOptions(dialogo.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            dialogo.SetTitle(w!("Elige dónde guardar las capturas"))?;
            let _ = std::fs::create_dir_all(inicial);
            let ruta = Ancho::nuevo(&inicial.to_string_lossy());
            if let Ok(carpeta) =
                SHCreateItemFromParsingName::<_, _, IShellItem>(ruta.pcwstr(), None)
            {
                let _ = dialogo.SetFolder(&carpeta);
            }
            dialogo.Show(Some(dueno))?;
            let elegida = dialogo.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let texto = crate::win::texto::desde_puntero(elegida.0);
            CoTaskMemFree(Some(elegida.0 as *const _));
            Ok(PathBuf::from(texto))
        })();
        if iniciado {
            CoUninitialize();
        }
        resultado.ok()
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
            let c = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, c.lpCreateParams as isize);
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
        let Some(v) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Ventana).as_ref() else {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        };
        match msg {
            // Fondo blanco para textos y casillas; la ayuda, en gris.
            WM_CTLCOLORSTATIC => {
                let hdc = HDC(wparam.0 as *mut _);
                SetBkMode(hdc, TRANSPARENT);
                let control = HWND(lparam.0 as *mut _);
                if GetDlgItem(Some(hwnd), ID_AYUDA_TECLAS as i32).ok() == Some(control) {
                    SetTextColor(hdc, COLORREF(0x0070_7070));
                }
                LRESULT(v.pincel_fondo.0 as isize)
            }
            DM_GETDEFID => LRESULT((DC_HASDEFID << 16) | ID_ACEPTAR as isize),
            WM_COMMAND => {
                let id = wparam.0 & 0xFFFF;
                let codigo = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if codigo == BN_CLICKED {
                    match id {
                        ID_ACEPTAR => aceptar(hwnd, v),
                        ID_CANCELAR => {
                            let _ = DestroyWindow(hwnd);
                        }
                        ID_CARPETA_BOTON => cambiar_carpeta(hwnd, v),
                        ID_GOOGLE_BOTON => {
                            if nube::conectada().is_some() {
                                (v.acciones.cerrar_sesion)();
                            } else {
                                (v.acciones.iniciar_sesion)();
                            }
                            actualizar_cuenta_en(hwnd);
                        }
                        _ => {}
                    }
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                ACTIVA.store(0, Ordering::SeqCst);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::win::opciones::{ATAJO_CAPTURA, ATAJO_PANTALLA};
    use std::sync::Mutex;
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, PM_REMOVE, PeekMessageW, TranslateMessage,
    };

    static APLICADO: Mutex<Option<(Opciones, bool)>> = Mutex::new(None);

    fn aplicar_falso(o: &Opciones, inicio: bool) -> Result<(), String> {
        *APLICADO.lock().unwrap() = Some((o.clone(), inicio));
        Ok(())
    }

    fn nada() {}

    fn bombear() {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }

    #[test]
    fn la_ventana_de_opciones_elige_teclas_y_las_aplica() {
        let por_defecto = crate::rutas::capturas();
        let opciones = Opciones {
            carpeta: None,
            ..Opciones::default()
        };
        let acciones = Acciones {
            aplicar: aplicar_falso,
            iniciar_sesion: nada,
            cerrar_sesion: nada,
        };
        unsafe {
            let v = abrir(&opciones, por_defecto.clone(), acciones, true).unwrap();
            assert_eq!(activa(), Some(v));
            let caja = GetDlgItem(Some(v), ID_CAJA_CAPTURA as i32).unwrap();
            let pantalla = GetDlgItem(Some(v), ID_CAJA_PANTALLA as i32).unwrap();
            assert_eq!(valor(caja), Some(ATAJO_CAPTURA));
            assert_eq!(valor(pantalla), Some(ATAJO_PANTALLA));

            // Pulsar F9 en el primer recuadro; Retroceso en el segundo lo deja sin tecla.
            SendMessageW(caja, WM_KEYDOWN, Some(WPARAM(0x78)), None);
            assert_eq!(valor(caja), Some(Atajo::nuevo(0, 0x78)));
            SendMessageW(pantalla, WM_KEYDOWN, Some(WPARAM(0x08)), None);
            assert_eq!(valor(pantalla), None);
            // Las teclas modificadoras solas no cuentan.
            SendMessageW(caja, WM_KEYDOWN, Some(WPARAM(0x10)), None);
            assert_eq!(valor(caja), Some(Atajo::nuevo(0, 0x78)));
            // Impr Pant llega como atajo global: va al recuadro con el foco.
            let _ = SetFocus(Some(caja));
            assert!(tecla_global(MOD_CONTROL, VK_IMPR_PANT));
            assert_eq!(valor(caja), Some(Atajo::nuevo(MOD_CONTROL, VK_IMPR_PANT)));

            guardar_imagen(v);

            SendMessageW(v, WM_COMMAND, Some(WPARAM(ID_ACEPTAR)), None);
            bombear();
            let (aplicado, _) = APLICADO.lock().unwrap().clone().expect("se aplicó");
            assert_eq!(
                aplicado.atajo_captura,
                Some(Atajo::nuevo(MOD_CONTROL, VK_IMPR_PANT))
            );
            assert_eq!(aplicado.atajo_pantalla, None);
            assert_eq!(aplicado.carpeta, None, "la carpeta de siempre no se guarda");
            assert_eq!(activa(), None, "se cerró al aceptar");
            assert!(!tecla_global(0, VK_IMPR_PANT), "cerrada: la tecla captura");
        }
    }

    /// Con ENCUADRE_CAPTURAS_UI, guarda cómo se ve la ventana.
    unsafe fn guardar_imagen(hwnd: HWND) {
        let Some(carpeta) = std::env::var_os("ENCUADRE_CAPTURAS_UI") else {
            return;
        };
        unsafe {
            use crate::imagen::Imagen;
            use crate::win::captura::cabecera_32;
            use windows::Win32::Graphics::Gdi::{
                CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
            };
            use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
            let mut r = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut r);
            let (ancho, alto) = (r.right - r.left, r.bottom - r.top);
            let dc = CreateCompatibleDC(None);
            let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
            let mapa = CreateDIBSection(
                Some(dc),
                &cabecera_32(ancho, alto),
                DIB_RGB_COLORS,
                &mut bits,
                None,
                0,
            )
            .unwrap();
            let anterior = SelectObject(dc, mapa.into());
            let _ = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(2));
            let mut img = Imagen {
                ancho,
                alto,
                datos: std::slice::from_raw_parts(bits as *const u8, (ancho * alto * 4) as usize)
                    .to_vec(),
            };
            for p in img.datos.as_chunks_mut::<4>().0 {
                p[3] = 255;
            }
            SelectObject(dc, anterior);
            let _ = DeleteObject(mapa.into());
            let _ = DeleteDC(dc);
            let _ = std::fs::create_dir_all(&carpeta);
            std::fs::write(
                std::path::Path::new(&carpeta).join("rs-opciones.png"),
                img.a_png().unwrap(),
            )
            .unwrap();
        }
    }
}
