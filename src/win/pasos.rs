//! Cuadro «Textos de los pasos»: una fila por número (insignia + campo de texto).
//! Lo que se escribe se envía al momento a la superposición, que lo dibuja junto a cada número.

use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_WINDOW, CreateFontW,
    DEFAULT_CHARSET, DIB_RGB_COLORS, DeleteObject, EndPaint, FW_NORMAL, GetSysColorBrush, HDC,
    HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SetBkMode, SetDIBitsToDevice, TRANSPARENT,
};
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetDlgItem,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, HMENU, IDC_ARROW, LoadCursorW,
    RegisterClassExW, SW_SHOW, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_SETFONT, WNDCLASSEXW, WS_CAPTION, WS_CHILD,
    WS_EX_CLIENTEDGE, WS_EX_CONTROLPARENT, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_POPUP,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use crate::anotaciones::{ROJO, Rotulador, insignia};
use crate::geometria::Rect;
use crate::imagen::Imagen;
use crate::win::captura::cabecera_32;
use crate::win::texto::Ancho;

const WM_APP: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP;
/// Texto de un paso: `wparam` = índice, `lparam` = `*const String` (válido durante el envío).
pub const WM_PASO_TEXTO: u32 = WM_APP + 20;
/// Leyenda activada (`wparam` = 1) o no (0).
pub const WM_PASOS_LEYENDA: u32 = WM_APP + 21;
/// Cuadro cerrado: `wparam` = 1 si se aceptó, 0 si se canceló.
pub const WM_PASOS_CERRADO: u32 = WM_APP + 22;

const ID_ACEPTAR: usize = 1;
const ID_CANCELAR: usize = 2;
const ID_LEYENDA: usize = 50;
const ID_PRIMER_CAMPO: usize = 100;

const EN_CHANGE: u32 = 0x0300;
const BN_CLICKED: u32 = 0;
const BM_GETCHECK: u32 = 0x00F0;
const BM_SETCHECK: u32 = 0x00F1;
const EM_SETSEL: u32 = 0x00B1;
const EM_SETCUEBANNER: u32 = 0x1501;
const DM_GETDEFID: u32 = 0x0400;
const DC_HASDEFID: isize = 0x534B;
const BS_PUSHBUTTON: u32 = 0;
const BS_DEFPUSHBUTTON: u32 = 1;
const BS_AUTOCHECKBOX: u32 = 3;
const ES_AUTOHSCROLL: u32 = 0x80;

/// Cuadro abierto (para `IsDialogMessageW` en el bucle de mensajes: Tab, Enter, Esc).
static ACTIVO: AtomicIsize = AtomicIsize::new(0);

pub fn activo() -> Option<HWND> {
    let h = ACTIVO.load(Ordering::SeqCst);
    (h != 0).then_some(HWND(h as *mut _))
}

/// Medidas a 96 ppp.
struct Medidas {
    margen: i32,
    cabecera: i32,
    fila: i32,
    diametro: i32,
    campo_ancho: i32,
    campo_alto: i32,
    casilla: i32,
    boton_ancho: i32,
    boton_alto: i32,
}

const M: Medidas = Medidas {
    margen: 16,
    cabecera: 44,
    fila: 38,
    diametro: 28,
    campo_ancho: 400,
    campo_alto: 28,
    casilla: 28,
    boton_ancho: 104,
    boton_alto: 32,
};

/// Tamaño del área cliente para `n` filas, ya escalado.
pub fn tamano_cliente(n: usize, escala: f32) -> (i32, i32) {
    let px = |v: i32| (v as f32 * escala).round() as i32;
    let ancho = 2 * M.margen + M.diametro + 12 + M.campo_ancho;
    let alto =
        M.margen + M.cabecera + n as i32 * M.fila + 8 + M.casilla + 14 + M.boton_alto + M.margen;
    (px(ancho), px(alto))
}

struct Dialogo {
    dueno: HWND,
    n: usize,
    escala: f32,
    fuente: HFONT,
    rotulos: Rotulador,
}

impl Dialogo {
    fn px(&self, v: i32) -> i32 {
        (v as f32 * self.escala).round() as i32
    }

    fn fila_y(&self, i: usize) -> i32 {
        self.px(M.margen + M.cabecera + i as i32 * M.fila)
    }
}

impl Drop for Dialogo {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.fuente.into());
        }
    }
}

/// Crea un control hijo (envoltorio fino de CreateWindowExW: de ahí tantos parámetros).
#[allow(clippy::too_many_arguments)]
unsafe fn hijo(
    padre: HWND,
    clase: PCWSTR,
    texto: &str,
    estilo: u32,
    extendido: WINDOW_EX_STYLE,
    id: usize,
    r: (i32, i32, i32, i32),
    fuente: HFONT,
) -> windows::core::Result<HWND> {
    let t = Ancho::nuevo(texto);
    unsafe {
        let h = CreateWindowExW(
            extendido,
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

/// Abre el cuadro junto a la selección (`cerca` y `monitor` en coordenadas de pantalla).
/// Desactiva la superposición (`dueno`) hasta que se cierre.
pub fn abrir(
    dueno: HWND,
    textos: &[String],
    leyenda: bool,
    foco: usize,
    escala: f32,
    cerca: Rect,
    monitor: Rect,
) -> windows::core::Result<HWND> {
    unsafe {
        let instancia = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?;
        let clase = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedimiento),
            hInstance: instancia.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: w!("Encuadre.Pasos"),
            ..Default::default()
        };
        RegisterClassExW(&clase);

        let estilo = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let extendido = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT;
        let (ancho_c, alto_c) = tamano_cliente(textos.len(), escala);
        let mut r = RECT {
            left: 0,
            top: 0,
            right: ancho_c,
            bottom: alto_c,
        };
        let _ = AdjustWindowRectExForDpi(&mut r, estilo, false, extendido, (96.0 * escala) as u32);
        let (ancho, alto) = (r.right - r.left, r.bottom - r.top);
        let (cx, cy) = cerca.centro();
        let x = (cx - ancho / 2).clamp(monitor.x, (monitor.derecha() - ancho).max(monitor.x));
        let y = (cy - alto / 2).clamp(monitor.y, (monitor.abajo() - alto).max(monitor.y));

        let fuente = CreateFontW(
            -((15.0 * escala).round() as i32),
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let datos = Box::new(Dialogo {
            dueno,
            n: textos.len(),
            escala,
            fuente,
            rotulos: Rotulador::default(),
        });
        let hwnd = CreateWindowExW(
            extendido,
            w!("Encuadre.Pasos"),
            w!("Textos de los pasos"),
            estilo,
            x,
            y,
            ancho,
            alto,
            Some(dueno),
            None,
            Some(instancia.into()),
            Some(Box::into_raw(datos) as *const _),
        )?;
        let d = &*(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Dialogo);
        let px = |v: i32| d.px(v);
        let ancho_util = ancho_c - 2 * px(M.margen);

        hijo(
            hwnd,
            w!("STATIC"),
            "Escribe qué indica cada número. Se ve en la captura mientras escribes.",
            0,
            WINDOW_EX_STYLE(0),
            0,
            (px(M.margen), px(M.margen), ancho_util, px(M.cabecera - 8)),
            fuente,
        )?;
        let x_campo = px(M.margen + M.diametro + 12);
        for (i, texto) in textos.iter().enumerate() {
            let y_fila = d.fila_y(i) + (px(M.fila) - px(M.campo_alto)) / 2;
            let campo = hijo(
                hwnd,
                w!("EDIT"),
                texto,
                WS_TABSTOP.0 | ES_AUTOHSCROLL,
                WS_EX_CLIENTEDGE,
                ID_PRIMER_CAMPO + i,
                (x_campo, y_fila, px(M.campo_ancho), px(M.campo_alto)),
                fuente,
            )?;
            let pista = Ancho::nuevo(&format!("Qué indica el número {}", i + 1));
            SendMessageW(
                campo,
                EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(pista.pcwstr().0 as isize)),
            );
        }
        let y_casilla = d.fila_y(textos.len()) + px(8);
        let casilla = hijo(
            hwnd,
            w!("BUTTON"),
            "Mostrar los textos como leyenda, en una esquina",
            BS_AUTOCHECKBOX | WS_TABSTOP.0,
            WINDOW_EX_STYLE(0),
            ID_LEYENDA,
            (px(M.margen), y_casilla, ancho_util, px(M.casilla)),
            fuente,
        )?;
        SendMessageW(casilla, BM_SETCHECK, Some(WPARAM(leyenda as usize)), None);
        let y_botones = y_casilla + px(M.casilla + 14);
        let (ab, alb) = (px(M.boton_ancho), px(M.boton_alto));
        let x_cancelar = ancho_c - px(M.margen) - ab;
        hijo(
            hwnd,
            w!("BUTTON"),
            "Aceptar",
            BS_DEFPUSHBUTTON | WS_TABSTOP.0,
            WINDOW_EX_STYLE(0),
            ID_ACEPTAR,
            (x_cancelar - px(8) - ab, y_botones, ab, alb),
            fuente,
        )?;
        hijo(
            hwnd,
            w!("BUTTON"),
            "Cancelar",
            BS_PUSHBUTTON | WS_TABSTOP.0,
            WINDOW_EX_STYLE(0),
            ID_CANCELAR,
            (x_cancelar, y_botones, ab, alb),
            fuente,
        )?;

        ACTIVO.store(hwnd.0 as isize, Ordering::SeqCst);
        let _ = EnableWindow(dueno, false);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        enfocar(hwnd, foco.min(textos.len().saturating_sub(1)));
        Ok(hwnd)
    }
}

unsafe fn enfocar(hwnd: HWND, i: usize) {
    unsafe {
        if let Ok(campo) = GetDlgItem(Some(hwnd), (ID_PRIMER_CAMPO + i) as i32) {
            let _ = SetFocus(Some(campo));
            SendMessageW(campo, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
    }
}

fn texto_de(campo: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(campo).max(0) as usize;
        let mut b = vec![0u16; n + 1];
        let leidos = GetWindowTextW(campo, &mut b).max(0) as usize;
        String::from_utf16_lossy(&b[..leidos])
    }
}

/// Pinta los números de cada fila igual que en la captura.
unsafe fn pintar_insignias(hdc: HDC, d: &Dialogo) {
    let lado = d.px(M.diametro) + 4;
    let radio = (d.px(M.diametro) as f32 - 3.0) / 2.0;
    for i in 0..d.n {
        let mut img = Imagen {
            ancho: lado,
            alto: lado,
            datos: [255u8, 255, 255, 255].repeat((lado * lado) as usize),
        };
        let todo = img.limites();
        insignia(
            &mut img,
            &todo,
            (lado / 2, lado / 2),
            i + 1,
            radio,
            ROJO,
            &d.rotulos,
            d.px(15),
        );
        let y = d.fila_y(i) + (d.px(M.fila) - lado) / 2;
        let info: BITMAPINFO = cabecera_32(lado, lado);
        unsafe {
            SetDIBitsToDevice(
                hdc,
                d.px(M.margen) - 2,
                y,
                lado as u32,
                lado as u32,
                0,
                0,
                0,
                lado as u32,
                img.datos.as_ptr() as *const _,
                &info,
                DIB_RGB_COLORS,
            );
        }
    }
}

unsafe fn cerrar(hwnd: HWND, d: &Dialogo, aceptado: bool) {
    unsafe {
        SendMessageW(
            d.dueno,
            WM_PASOS_CERRADO,
            Some(WPARAM(aceptado as usize)),
            None,
        );
        let _ = DestroyWindow(hwnd);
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
            let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Dialogo;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if !p.is_null() {
                drop(Box::from_raw(p));
            }
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let Some(d) = (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Dialogo).as_ref() else {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        };
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                pintar_insignias(hdc, d);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            // Fondo blanco también para el texto y la casilla.
            WM_CTLCOLORSTATIC => {
                SetBkMode(HDC(wparam.0 as *mut _), TRANSPARENT);
                LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize)
            }
            // Enter en un campo = botón «Aceptar» (que pasa al siguiente campo si no es el último).
            DM_GETDEFID => LRESULT((DC_HASDEFID << 16) | ID_ACEPTAR as isize),
            WM_COMMAND => {
                let id = wparam.0 & 0xFFFF;
                let codigo = ((wparam.0 >> 16) & 0xFFFF) as u32;
                match id {
                    ID_ACEPTAR => {
                        // Si el foco está en un campo que no es el último, Enter pasa al siguiente.
                        let foco = GetFocus();
                        let siguiente = (0..d.n.saturating_sub(1)).find(|i| {
                            GetDlgItem(Some(hwnd), (ID_PRIMER_CAMPO + i) as i32).ok() == Some(foco)
                        });
                        // (Al hacer clic en «Aceptar» el foco ya está en el botón: se acepta.)
                        match siguiente {
                            Some(i) => enfocar(hwnd, i + 1),
                            None => cerrar(hwnd, d, true),
                        }
                    }
                    ID_CANCELAR => cerrar(hwnd, d, false),
                    ID_LEYENDA if codigo == BN_CLICKED => {
                        let marcada =
                            SendMessageW(HWND(lparam.0 as *mut _), BM_GETCHECK, None, None).0 == 1;
                        SendMessageW(
                            d.dueno,
                            WM_PASOS_LEYENDA,
                            Some(WPARAM(marcada as usize)),
                            None,
                        );
                    }
                    i if i >= ID_PRIMER_CAMPO
                        && i < ID_PRIMER_CAMPO + d.n
                        && codigo == EN_CHANGE =>
                    {
                        let texto = texto_de(HWND(lparam.0 as *mut _));
                        SendMessageW(
                            d.dueno,
                            WM_PASO_TEXTO,
                            Some(WPARAM(i - ID_PRIMER_CAMPO)),
                            Some(LPARAM(&texto as *const String as isize)),
                        );
                    }
                    _ => {}
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                cerrar(hwnd, d, false);
                LRESULT(0)
            }
            WM_DESTROY => {
                ACTIVO.store(0, Ordering::SeqCst);
                let _ = EnableWindow(d.dueno, true);
                let _ = SetForegroundWindow(d.dueno);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::Mutex;
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, HWND_MESSAGE, MSG, PM_REMOVE, PeekMessageW, SetWindowTextW,
        TranslateMessage,
    };

    /// Mensajes que recibe la «superposición» falsa.
    static RECIBIDOS: Mutex<Vec<(u32, usize, String)>> = Mutex::new(Vec::new());

    unsafe extern "system" fn falso(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        unsafe {
            match msg {
                WM_PASO_TEXTO => {
                    let t = (*(lparam.0 as *const String)).clone();
                    RECIBIDOS.lock().unwrap().push((msg, wparam.0, t));
                }
                WM_PASOS_LEYENDA | WM_PASOS_CERRADO => {
                    RECIBIDOS
                        .lock()
                        .unwrap()
                        .push((msg, wparam.0, String::new()))
                }
                _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
            }
            LRESULT(0)
        }
    }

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
    fn el_cuadro_tiene_una_fila_por_paso_y_envia_los_textos() {
        unsafe {
            let instancia = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(falso),
                hInstance: instancia.into(),
                lpszClassName: w!("Encuadre.PruebaDueno"),
                ..Default::default()
            });
            let dueno = CreateWindowExW(
                Default::default(),
                w!("Encuadre.PruebaDueno"),
                w!(""),
                Default::default(),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                Some(instancia.into()),
                None,
            )
            .unwrap();
            // Fuera de la pantalla: no aparece ni roba el foco al usuario.
            let lejos = Rect::nuevo(-30000, -30000, 2000, 2000);
            let textos = vec![
                "Abrir el menú".to_string(),
                String::new(),
                "Pulsar Guardar".to_string(),
            ];
            let dlg = abrir(dueno, &textos, false, 1, 1.0, lejos, lejos).unwrap();
            assert_eq!(activo(), Some(dlg));
            for i in 0..3 {
                assert!(GetDlgItem(Some(dlg), (ID_PRIMER_CAMPO + i) as i32).is_ok());
            }
            assert_eq!(
                texto_de(GetDlgItem(Some(dlg), ID_PRIMER_CAMPO as i32).unwrap()),
                "Abrir el menú"
            );

            guardar_imagen(dlg);

            let campo = GetDlgItem(Some(dlg), (ID_PRIMER_CAMPO + 1) as i32).unwrap();
            SetWindowTextW(campo, w!("Elegir «Exportar»")).unwrap();
            let casilla = GetDlgItem(Some(dlg), ID_LEYENDA as i32).unwrap();
            SendMessageW(casilla, BM_SETCHECK, Some(WPARAM(1)), None);
            SendMessageW(
                dlg,
                WM_COMMAND,
                Some(WPARAM(ID_LEYENDA)),
                Some(LPARAM(casilla.0 as isize)),
            );
            SendMessageW(dlg, WM_COMMAND, Some(WPARAM(ID_CANCELAR)), None);
            bombear();

            let r = RECIBIDOS.lock().unwrap().clone();
            assert!(
                r.contains(&(WM_PASO_TEXTO, 1, "Elegir «Exportar»".into())),
                "{r:?}"
            );
            assert!(r.contains(&(WM_PASOS_LEYENDA, 1, String::new())));
            assert_eq!(r.last(), Some(&(WM_PASOS_CERRADO, 0, String::new())));
            assert_eq!(activo(), None);
            let _ = DestroyWindow(dueno);
        }
    }

    /// Con ENCUADRE_CAPTURAS_UI, guarda cómo se ve el cuadro.
    unsafe fn guardar_imagen(hwnd: HWND) {
        let Some(carpeta) = std::env::var_os("ENCUADRE_CAPTURAS_UI") else {
            return;
        };
        unsafe {
            use windows::Win32::Graphics::Gdi::{
                CreateCompatibleDC, CreateDIBSection, DeleteDC, SelectObject,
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
            let _ = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(2)); // PW_RENDERFULLCONTENT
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
                std::path::Path::new(&carpeta).join("rs-pasos-cuadro.png"),
                img.a_png().unwrap(),
            )
            .unwrap();
        }
    }
}
