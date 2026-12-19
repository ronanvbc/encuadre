//! Aplicación de bandeja: icono, menú, atajo de teclado, avisos y qué hacer con cada captura.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey, UnregisterHotKey,
    VK_SNAPSHOT,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_INFO, NIIF_WARNING, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT,
    NOTIFY_ICON_INFOTIP_FLAGS, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics,
    HICON, HWND_MESSAGE, IsDialogMessageW, KillTimer, LR_DEFAULTCOLOR, MB_ICONINFORMATION, MB_OK,
    MF_GRAYED, MF_SEPARATOR, MF_STRING, MSG, MessageBoxW, PostMessageW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SM_CXSMICON, SW_SHOWNORMAL, SetForegroundWindow,
    SetMenuDefaultItem, SetTimer, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage,
    WM_APP, WM_CONTEXTMENU, WM_DESTROY, WM_HOTKEY, WM_NULL, WM_TIMER, WNDCLASSEXW,
};
use windows::core::w;

use crate::nube::{self, Aviso, ErrorNube};
use crate::rutas;
use crate::superposicion::{Accion, Resultado};
use crate::win::captura;
use crate::win::texto::{Ancho, copiar_en};
use crate::win::ventana::{self, WM_RESULTADO, WM_SUPERPOSICION_CERRADA};

const WM_BANDEJA: u32 = WM_APP + 1;
/// Selección del icono con el teclado (NIN_SELECT | NINF_KEY).
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
const WM_NUBE: u32 = WM_APP + 4;
const WM_CAPTURAR: u32 = WM_APP + 5;
const WM_SALIR: u32 = WM_APP + 6;

const ID_CAPTURAR: usize = 1;
const ID_CARPETA: usize = 2;
const ID_INICIAR_SESION: usize = 3;
const ID_CERRAR_SESION: usize = 4;
const ID_SALIR: usize = 9;

const TEMPORIZADOR_NUBE: usize = 1;
const TEMPORIZADOR_INICIO: usize = 2;
const TEMPORIZADOR_CAPTURA: usize = 3;
const ID_ATAJO: i32 = 1;

/// Ventana de mensajes de la aplicación (accesible desde otros hilos).
static VENTANA: AtomicIsize = AtomicIsize::new(0);

struct Estado {
    icono: HICON,
    superposicion: Option<HWND>,
    atajo: Option<&'static str>,
    /// Qué abrir al pulsar el último aviso.
    al_pulsar_aviso: Option<PathBuf>,
    msg_barra_creada: u32,
    /// Para no repetir el aviso de «sin conexión» en cada reintento.
    aviso_red_mostrado: bool,
}

thread_local! {
    static ESTADO: RefCell<Option<Estado>> = const { RefCell::new(None) };
}

fn con<R>(f: impl FnOnce(&mut Estado) -> R) -> R {
    ESTADO.with(|e| f(e.borrow_mut().as_mut().expect("estado iniciado")))
}

fn ventana() -> HWND {
    HWND(VENTANA.load(Ordering::SeqCst) as *mut _)
}

/// Entrega avisos de los hilos de la nube al hilo de la interfaz.
fn avisar(aviso: Aviso) {
    let p = Box::into_raw(Box::new(aviso));
    unsafe {
        if PostMessageW(Some(ventana()), WM_NUBE, WPARAM(0), LPARAM(p as isize)).is_err() {
            drop(Box::from_raw(p));
        }
    }
}

/// Icono de la bandeja desde el .ico incrustado, eligiendo el tamaño adecuado a los ppp.
fn cargar_icono() -> HICON {
    const ICO: &[u8] = include_bytes!("../../recursos/encuadre.ico");
    let deseado = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let entrada = elegir_icono(ICO, deseado);
    match entrada {
        Some((inicio, tamano, lado)) => unsafe {
            CreateIconFromResourceEx(
                &ICO[inicio..inicio + tamano],
                true,
                0x0003_0000,
                lado,
                lado,
                LR_DEFAULTCOLOR,
            )
            .unwrap_or_default()
        },
        None => HICON::default(),
    }
}

/// Entrada de un .ico (posición, tamaño, lado): la menor que sea ≥ `deseado`, o la mayor.
pub fn elegir_icono(ico: &[u8], deseado: i32) -> Option<(usize, usize, i32)> {
    let n = u16::from_le_bytes(ico.get(4..6)?.try_into().ok()?) as usize;
    let entradas: Vec<(usize, usize, i32)> = (0..n)
        .filter_map(|i| {
            let e = ico.get(6 + i * 16..6 + (i + 1) * 16)?;
            let lado = if e[0] == 0 { 256 } else { e[0] as i32 };
            let tamano = u32::from_le_bytes(e[8..12].try_into().ok()?) as usize;
            let inicio = u32::from_le_bytes(e[12..16].try_into().ok()?) as usize;
            (inicio + tamano <= ico.len()).then_some((inicio, tamano, lado))
        })
        .collect();
    entradas
        .iter()
        .filter(|e| e.2 >= deseado)
        .min_by_key(|e| e.2)
        .or_else(|| entradas.iter().max_by_key(|e| e.2))
        .copied()
}

fn datos_icono(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

fn agregar_icono() {
    let (icono, atajo) = con(|e| (e.icono, e.atajo));
    let mut d = datos_icono(ventana());
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
    d.uCallbackMessage = WM_BANDEJA;
    d.hIcon = icono;
    let consejo = match atajo {
        Some(a) => format!("Encuadre — {a} para capturar"),
        None => "Encuadre — clic para capturar".into(),
    };
    copiar_en(&mut d.szTip, &consejo);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &d);
        d.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &d);
    }
}

/// Globo de notificación. `al_pulsar`: archivo o carpeta que se abre si el usuario lo pulsa.
fn notificar(titulo: &str, texto: &str, advertencia: bool, al_pulsar: Option<PathBuf>) {
    con(|e| e.al_pulsar_aviso = al_pulsar);
    let mut d = datos_icono(ventana());
    d.uFlags = NIF_INFO;
    d.dwInfoFlags =
        if advertencia { NIIF_WARNING } else { NIIF_INFO } | NOTIFY_ICON_INFOTIP_FLAGS(0);
    copiar_en(&mut d.szInfoTitle, titulo);
    copiar_en(&mut d.szInfo, texto);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &d);
    }
}

fn abrir(ruta: &std::path::Path) {
    let carpeta = ruta.is_dir();
    let ruta = ruta.to_string_lossy().into_owned();
    unsafe {
        if carpeta {
            let r = Ancho::nuevo(&ruta);
            ShellExecuteW(None, w!("open"), r.pcwstr(), None, None, SW_SHOWNORMAL);
        } else {
            // Abre el Explorador con el archivo seleccionado.
            let parametros = Ancho::nuevo(&format!("/select,\"{ruta}\""));
            ShellExecuteW(
                None,
                w!("open"),
                w!("explorer.exe"),
                parametros.pcwstr(),
                None,
                SW_SHOWNORMAL,
            );
        }
    }
}

fn registrar_atajo(hwnd: HWND) -> Option<&'static str> {
    let opciones: [(HOT_KEY_MODIFIERS, u32, &'static str); 3] = [
        (MOD_NOREPEAT, VK_SNAPSHOT.0 as u32, "Impr Pant"),
        (
            MOD_CONTROL | MOD_NOREPEAT,
            VK_SNAPSHOT.0 as u32,
            "Ctrl + Impr Pant",
        ),
        (
            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
            0x32,
            "Ctrl + Mayús + 2",
        ),
    ];
    for (modificadores, tecla, nombre) in opciones {
        if unsafe { RegisterHotKey(Some(hwnd), ID_ATAJO, modificadores, tecla) }.is_ok() {
            rutas::info(&format!("Atajo registrado: {nombre}"));
            return Some(nombre);
        }
        rutas::info(&format!("Atajo ocupado por otra aplicación: {nombre}"));
    }
    None
}

fn capturar() {
    if let Some(s) = con(|e| e.superposicion) {
        unsafe {
            let _ = SetForegroundWindow(s);
        }
        return;
    }
    let origen = captura::pantalla_virtual();
    match captura::capturar(&origen) {
        Ok(imagen) => match ventana::abrir(ventana(), imagen, origen, &captura::monitores()) {
            Ok(hwnd) => con(|e| e.superposicion = Some(hwnd)),
            Err(e) => rutas::error(&format!("No se pudo abrir la superposición: {e}")),
        },
        Err(e) => {
            rutas::error(&format!("No se pudo capturar la pantalla: {e}"));
            notificar("Encuadre", "No se pudo capturar la pantalla.", true, None);
        }
    }
}

fn al_terminar(resultado: Resultado) {
    let png = match resultado.imagen.a_png() {
        Ok(p) => p,
        Err(e) => {
            rutas::error(&format!("No se pudo codificar el PNG: {e}"));
            return;
        }
    };
    let nombre = rutas::nombre_captura(rutas::ahora());
    match resultado.accion {
        Accion::Copiar => {
            if let Err(e) = crate::win::portapapeles::copiar(ventana(), &resultado.imagen, &png) {
                rutas::error(&format!("No se pudo copiar al portapapeles: {e}"));
                notificar(
                    "Encuadre",
                    "No se pudo copiar al portapapeles. Inténtalo de nuevo.",
                    true,
                    None,
                );
            }
        }
        Accion::Guardar => {
            let carpeta = rutas::capturas();
            let ruta = rutas::ruta_libre(&carpeta, &nombre);
            match std::fs::create_dir_all(&carpeta).and_then(|_| std::fs::write(&ruta, &png)) {
                Ok(()) => {
                    rutas::info(&format!("Captura guardada: {}", ruta.display()));
                    let extra = if nube::conectada().is_some() {
                        "\nTambién se guardará en tu Google Drive."
                    } else {
                        ""
                    };
                    notificar(
                        "Captura guardada",
                        &format!(
                            "{}{extra}\nPulsa aquí para verla.",
                            ruta.file_name().unwrap_or_default().to_string_lossy()
                        ),
                        false,
                        Some(ruta),
                    );
                }
                Err(e) => {
                    rutas::error(&format!("No se pudo guardar {}: {e}", ruta.display()));
                    notificar(
                        "Encuadre",
                        &format!("No se pudo guardar la captura: {e}"),
                        true,
                        None,
                    );
                }
            }
        }
        Accion::GuardarComo => {
            match crate::win::dialogos::guardar_como(&rutas::capturas(), &nombre) {
                Some(ruta) => match std::fs::write(&ruta, &png) {
                    Ok(()) => {
                        rutas::info(&format!("Captura guardada: {}", ruta.display()));
                        notificar(
                            "Captura guardada",
                            &format!(
                                "{}
Pulsa aquí para verla.",
                                ruta.file_name().unwrap_or_default().to_string_lossy()
                            ),
                            false,
                            Some(ruta),
                        );
                    }
                    Err(e) => {
                        rutas::error(&format!("No se pudo guardar {}: {e}", ruta.display()));
                        notificar(
                            "Encuadre",
                            &format!("No se pudo guardar la captura: {e}"),
                            true,
                            None,
                        );
                    }
                },
                None => return, // cancelado: no se guarda en ningún sitio
            }
        }
        Accion::Imprimir => match crate::win::dialogos::imprimir(&resultado.imagen) {
            Ok(true) => rutas::info("Captura enviada a la impresora"),
            Ok(false) => return,
            Err(e) => {
                rutas::error(&format!("No se pudo imprimir: {e}"));
                notificar("No se pudo imprimir", &e, true, None);
                return;
            }
        },
        Accion::Compartir => {
            // Se sube aparte (y se comparte); no hace falta además la copia automática.
            nube::compartir(png, nombre, avisar);
            return;
        }
    }
    nube::guardar_en_drive(&png, &nombre, avisar);
}

fn al_aviso_nube(aviso: Aviso) {
    match aviso {
        Aviso::Enlace(Ok(enlace)) => {
            let copiado = crate::win::portapapeles::copiar_texto(ventana(), &enlace).is_ok();
            let texto = if copiado {
                format!(
                    "Enlace copiado: pégalo donde quieras (Ctrl+V).
{enlace}"
                )
            } else {
                enlace.clone()
            };
            notificar("Captura compartida", &texto, false, None);
        }
        Aviso::Enlace(Err(ErrorNube::SinCuenta)) => notificar(
            "Para compartir, inicia sesión con Google",
            "Haz clic derecho en el icono de Encuadre → «Iniciar sesión con Google…». Solo se hace una vez.",
            true,
            None,
        ),
        Aviso::Enlace(Err(e)) => notificar("No se pudo compartir", &e.to_string(), true, None),
        Aviso::Sesion(Ok(correo)) => notificar(
            "Google Drive conectado",
            &format!(
                "{correo}\nCada captura que copies o guardes se guardará también en tu Drive, carpeta «Encuadre»."
            ),
            false,
            None,
        ),
        Aviso::Sesion(Err(ErrorNube::Cancelado)) => {}
        Aviso::Sesion(Err(e)) => {
            notificar("No se pudo conectar con Google", &e.to_string(), true, None)
        }
        Aviso::Subidas {
            error: None,
            subidas,
            ..
        } => {
            // Si antes se avisó de que no había conexión, confirmar que ya se subieron.
            if con(|e| std::mem::replace(&mut e.aviso_red_mostrado, false)) && subidas > 0 {
                notificar(
                    "Google Drive",
                    &format!("Conexión recuperada: {subidas} captura(s) subida(s)."),
                    false,
                    None,
                );
            }
        }
        Aviso::Subidas {
            error: Some(ErrorNube::Autorizacion(_) | ErrorNube::SinCuenta),
            pendientes,
            ..
        } => notificar(
            "Vuelve a iniciar sesión con Google",
            &format!(
                "Google ha retirado el permiso de Encuadre. Haz clic derecho en el icono → «Iniciar sesión con Google». \
                 {pendientes} captura(s) esperan para subirse."
            ),
            true,
            None,
        ),
        Aviso::Subidas {
            error: Some(_),
            pendientes,
            ..
        } => {
            if !con(|e| std::mem::replace(&mut e.aviso_red_mostrado, true)) {
                notificar(
                    "Google Drive sin conexión",
                    &format!(
                        "{pendientes} captura(s) se subirán en cuanto vuelva la conexión. No se pierde ninguna."
                    ),
                    true,
                    None,
                );
            }
        }
    }
}

fn mostrar_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let atajo = con(|e| e.atajo);
        let capturar = Ancho::nuevo(&match atajo {
            Some(a) => format!("Capturar\t{a}"),
            None => "Capturar".into(),
        });
        let _ = AppendMenuW(menu, MF_STRING, ID_CAPTURAR, capturar.pcwstr());
        let _ = AppendMenuW(menu, MF_STRING, ID_CARPETA, w!("Abrir carpeta de capturas"));
        if nube::disponible() {
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        }
        match nube::conectada() {
            None if !nube::disponible() => {}
            Some(correo) => {
                let cuenta = Ancho::nuevo(&format!("Google Drive: {correo}"));
                let _ = AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, cuenta.pcwstr());
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    ID_CERRAR_SESION,
                    w!("Cerrar sesión de Google"),
                );
            }
            None if nube::iniciando_sesion() => {
                let _ = AppendMenuW(
                    menu,
                    MF_STRING | MF_GRAYED,
                    0,
                    w!("Esperando a Google en el navegador…"),
                );
            }
            None => {
                let _ = AppendMenuW(
                    menu,
                    MF_STRING,
                    ID_INICIAR_SESION,
                    w!("Iniciar sesión con Google…"),
                );
            }
        }
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
        let _ = AppendMenuW(menu, MF_STRING, ID_SALIR, w!("Salir"));
        let _ = SetMenuDefaultItem(menu, ID_CAPTURAR as u32, 0);

        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(hwnd);
        let comando = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            None,
            hwnd,
            None,
        )
        .0 as usize;
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);

        match comando {
            // Esperar a que el menú desaparezca de la pantalla antes de capturar.
            ID_CAPTURAR => {
                SetTimer(Some(hwnd), TEMPORIZADOR_CAPTURA, 200, None);
            }
            ID_CARPETA => {
                let carpeta = rutas::capturas();
                let _ = std::fs::create_dir_all(&carpeta);
                abrir(&carpeta);
            }
            ID_INICIAR_SESION => iniciar_sesion(),
            ID_CERRAR_SESION => {
                nube::cerrar_sesion();
                notificar(
                    "Sesión de Google cerrada",
                    "Las capturas ya no se guardarán en Google Drive.",
                    false,
                    None,
                );
            }
            ID_SALIR => {
                let _ = DestroyWindow(hwnd);
            }
            _ => {}
        }
    }
}

fn iniciar_sesion() {
    match nube::iniciar_sesion(avisar) {
        Ok(()) => notificar(
            "Iniciar sesión con Google",
            "Se ha abierto tu navegador: elige tu cuenta y pulsa «Continuar».",
            false,
            None,
        ),
        Err(ErrorNube::SinCliente) => unsafe {
            MessageBoxW(
                None,
                w!(
                    "Esta copia de Encuadre se compiló sin el acceso a Google configurado.\n\n\
                    Quien compila Encuadre debe registrarlo una sola vez (ver docs/GOOGLE-DRIVE.md)."
                ),
                w!("Encuadre"),
                MB_OK | MB_ICONINFORMATION,
            );
        },
        Err(e) => notificar("No se pudo conectar con Google", &e.to_string(), true, None),
    }
}

unsafe extern "system" fn procedimiento(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        match msg {
            WM_HOTKEY | WM_CAPTURAR => capturar(),
            // El instalador pide cerrar (actualización o desinstalación).
            WM_SALIR => {
                rutas::info("Cierre pedido por el instalador");
                let _ = DestroyWindow(hwnd);
            }
            WM_BANDEJA => match (lparam.0 & 0xFFFF) as u32 {
                NIN_SELECT | NIN_KEYSELECT => capturar(),
                WM_CONTEXTMENU => mostrar_menu(hwnd),
                NIN_BALLOONUSERCLICK => {
                    if let Some(ruta) = con(|e| e.al_pulsar_aviso.take()) {
                        abrir(&ruta);
                    }
                }
                _ => {}
            },
            WM_RESULTADO => al_terminar(*Box::from_raw(lparam.0 as *mut Resultado)),
            WM_SUPERPOSICION_CERRADA => con(|e| e.superposicion = None),
            WM_NUBE => al_aviso_nube(*Box::from_raw(lparam.0 as *mut Aviso)),
            WM_TIMER => match wparam.0 {
                TEMPORIZADOR_CAPTURA => {
                    let _ = KillTimer(Some(hwnd), TEMPORIZADOR_CAPTURA);
                    capturar();
                }
                TEMPORIZADOR_INICIO => {
                    let _ = KillTimer(Some(hwnd), TEMPORIZADOR_INICIO);
                    nube::procesar(avisar);
                }
                TEMPORIZADOR_NUBE if nube::hay_pendientes() => nube::procesar(avisar),
                _ => {}
            },
            WM_DESTROY => {
                let _ = UnregisterHotKey(Some(hwnd), ID_ATAJO);
                let _ = Shell_NotifyIconW(NIM_DELETE, &datos_icono(hwnd));
                rutas::info("Encuadre cerrado");
                PostQuitMessage(0);
            }
            // El Explorador se reinició: volver a poner el icono. (Durante CreateWindowExW
            // llegan mensajes antes de que exista el estado: no usar `con` aquí.)
            m if m != 0
                && ESTADO.with(|e| e.borrow().as_ref().map(|e| e.msg_barra_creada)) == Some(m) =>
            {
                agregar_icono()
            }
            _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
        }
        LRESULT(0)
    }
}

/// Arranca la aplicación y procesa mensajes hasta que el usuario elige «Salir».
/// `al_iniciar_windows`: arranque automático, sin aviso de bienvenida.
pub fn ejecutar(al_iniciar_windows: bool) -> windows::core::Result<()> {
    unsafe {
        let instancia = GetModuleHandleW(None)?;
        let clase = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedimiento),
            hInstance: instancia.into(),
            lpszClassName: w!("Encuadre.Aplicacion"),
            ..Default::default()
        };
        RegisterClassExW(&clase);
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("Encuadre.Aplicacion"),
            w!("Encuadre"),
            Default::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instancia.into()),
            None,
        )?;
        VENTANA.store(hwnd.0 as isize, Ordering::SeqCst);

        let atajo = registrar_atajo(hwnd);
        ESTADO.with(|e| {
            *e.borrow_mut() = Some(Estado {
                icono: cargar_icono(),
                superposicion: None,
                atajo,
                al_pulsar_aviso: None,
                msg_barra_creada: RegisterWindowMessageW(w!("TaskbarCreated")),
                aviso_red_mostrado: false,
            })
        });
        agregar_icono();

        // Una segunda ejecución de Encuadre pide una captura a esta instancia.
        let evento = CreateEventW(None, false, false, w!("Local\\EncuadreRs.Capturar"))?;
        let evento_n = evento.0 as isize;
        std::thread::spawn(move || {
            loop {
                WaitForSingleObject(HANDLE(evento_n as *mut _), INFINITE);
                let _ = PostMessageW(Some(ventana()), WM_CAPTURAR, WPARAM(0), LPARAM(0));
            }
        });
        // `encuadre --salir` (lo usa el instalador) cierra esta instancia.
        let salir = CreateEventW(None, false, false, w!("Local\\EncuadreRs.Salir"))?;
        let salir_n = salir.0 as isize;
        std::thread::spawn(move || {
            WaitForSingleObject(HANDLE(salir_n as *mut _), INFINITE);
            let _ = PostMessageW(Some(ventana()), WM_SALIR, WPARAM(0), LPARAM(0));
        });

        nube::cargar();
        SetTimer(Some(hwnd), TEMPORIZADOR_NUBE, 5 * 60 * 1000, None);
        SetTimer(Some(hwnd), TEMPORIZADOR_INICIO, 15_000, None);

        let bienvenida = match atajo {
            Some(a) => format!("Pulsa {a} o haz clic en este icono para capturar."),
            None => "Las teclas de captura están ocupadas por otra app: haz clic en este icono para capturar.".into(),
        };
        let cuenta = match nube::conectada() {
            Some(c) => format!("\nGuardando en Google Drive: {c}"),
            None if nube::disponible() => {
                "\nClic derecho → «Iniciar sesión con Google» para guardar en tu Drive.".into()
            }
            None => String::new(),
        };
        if !al_iniciar_windows {
            notificar("Encuadre está listo", &(bienvenida + &cuenta), false, None);
        }
        rutas::info(&format!("Encuadre {} iniciado", env!("CARGO_PKG_VERSION")));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            // Tab, Enter y Esc en el cuadro de textos de los pasos.
            if let Some(cuadro) = crate::win::pasos::activo()
                && IsDialogMessageW(cuadro, &msg).as_bool()
            {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn elige_el_tamano_de_icono_adecuado() {
        let ico = include_bytes!("../../recursos/encuadre.ico");
        let lados: Vec<i32> = [16, 20, 24, 32, 48, 300]
            .iter()
            .map(|d| elegir_icono(ico, *d).unwrap().2)
            .collect();
        assert!(lados[0] >= 16 && lados[3] >= 32);
        assert_eq!(lados[5], 256, "si se pide más grande que todos, el mayor");
        let (inicio, tamano, _) = elegir_icono(ico, 32).unwrap();
        assert!(inicio + tamano <= ico.len());
        assert_eq!(elegir_icono(&[0, 0, 1, 0], 16), None);
    }

    #[test]
    fn el_icono_incrustado_se_carga() {
        let ico = include_bytes!("../../recursos/encuadre.ico");
        let (inicio, tamano, lado) = elegir_icono(ico, 32).unwrap();
        let icono = unsafe {
            CreateIconFromResourceEx(
                &ico[inicio..inicio + tamano],
                true,
                0x0003_0000,
                lado,
                lado,
                LR_DEFAULTCOLOR,
            )
        };
        assert!(icono.is_ok());
    }
}
