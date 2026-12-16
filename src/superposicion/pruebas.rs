//! Pruebas de la superposición: se simulan ratón y teclado y se pinta en memoria.

use super::*;
use crate::anotaciones::{AMARILLO, PALETA};

const FONDO: [u8; 4] = [250, 245, 245, 255];
const CTRL: bool = true;
const NADA: bool = false;

/// Captura sintética de 900×500: fondo claro y una «contraseña» roja oscura.
fn escena() -> Superposicion {
    let mut img = Imagen::nueva(900, 500, FONDO);
    for x in (120..420).step_by(3) {
        img.rellenar(&Rect::nuevo(x, 205, 2, 30), [20, 20, 150, 255]);
    }
    Superposicion::nueva(img, vec![Rect::nuevo(0, 0, 900, 500)], 96)
}

fn con_seleccion(a: Punto, b: Punto) -> Superposicion {
    let mut s = escena();
    arrastrar(&mut s, a, b);
    s
}

fn boton(s: &Superposicion, b: Boton) -> Punto {
    s.botones()
        .into_iter()
        .find(|x| x.0 == b)
        .unwrap()
        .1
        .centro()
}

fn herramienta(s: &mut Superposicion, h: Herramienta) -> Orden {
    s.raton_abajo(boton(s, Boton::Herramienta(h)))
}

fn arrastrar(s: &mut Superposicion, a: Punto, b: Punto) -> Orden {
    s.raton_abajo(a);
    s.raton_mueve(((a.0 + b.0) / 2, (a.1 + b.1) / 2));
    s.raton_mueve(b);
    s.raton_arriba(b)
}

fn escribir(s: &mut Superposicion, texto: &str) {
    for c in texto.chars() {
        s.caracter(c);
    }
}

/// Lo que se vería en pantalla.
fn pintar_en_memoria(s: &mut Superposicion) -> Imagen {
    s.componer().clone()
}

fn guardar(img: &Imagen, nombre: &str) {
    if let Some(carpeta) = std::env::var_os("ENCUADRE_CAPTURAS_UI") {
        let _ = std::fs::create_dir_all(&carpeta);
        std::fs::write(
            std::path::Path::new(&carpeta).join(nombre),
            img.a_png().unwrap(),
        )
        .unwrap();
    }
}

/// Píxeles del rojo oscuro de la «contraseña».
fn rojos(img: &Imagen) -> usize {
    img.datos
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[2] > 100 && p[2] < 180 && p[1] < 60 && p[0] < 60)
        .count()
}

/// Píxeles del rojo vivo de las anotaciones.
fn rojo_vivo(p: [u8; 4]) -> bool {
    p[2] > 200 && p[1] < 90 && p[0] < 90
}

/// La vista recompuesta por zonas debe coincidir con dibujarla de cero.
fn vista_coherente(s: &Superposicion) {
    let mut desde_cero = s.trabajo.clone();
    let todo = desde_cero.limites();
    s.escena().dibujar(&mut desde_cero, &todo);
    assert!(
        s.vista == desde_cero,
        "la vista recompuesta por zonas coincide con la dibujada de cero"
    );
}

#[test]
fn seleccionar_censurar_y_copiar() {
    let mut s = escena();
    let pantalla = pintar_en_memoria(&mut s);
    guardar(&pantalla, "rs-1-inicio.png");
    assert_eq!(
        pantalla.pixel(5, 480)[0],
        FONDO[0] / 2,
        "sin selección todo está oscurecido"
    );

    let mut s = con_seleccion((100, 150), (550, 300));
    assert_eq!(s.seleccion(), Some(Rect::nuevo(100, 150, 450, 150)));
    let vista = pintar_en_memoria(&mut s);
    guardar(&vista, "rs-2-seleccion.png");
    assert_eq!(
        vista.pixel(300, 170),
        FONDO,
        "dentro de la selección, sin oscurecer"
    );

    assert_eq!(herramienta(&mut s, Herramienta::Censurar), Orden::Repintar);
    s.raton_abajo((110, 195));
    s.raton_mueve((300, 240));
    guardar(&pintar_en_memoria(&mut s), "rs-3-censurando.png");
    s.raton_arriba((430, 245));
    let final_ = s.resultado().unwrap();
    assert_eq!((final_.ancho, final_.alto), (450, 150));
    assert_eq!(rojos(&final_), 0, "no queda nada del texto original");

    assert_eq!(s.tecla(0x5A, CTRL, NADA), Orden::Repintar, "Ctrl+Z");
    assert!(rojos(&s.resultado().unwrap()) > 0);
    assert_eq!(s.tecla(0x59, CTRL, NADA), Orden::Repintar, "Ctrl+Y rehace");
    assert_eq!(rojos(&s.resultado().unwrap()), 0);
    assert_eq!(s.tecla(0x43, CTRL, NADA), Orden::Terminar(Accion::Copiar));
}

#[test]
fn todas_las_acciones_y_sus_atajos() {
    let mut s = con_seleccion((10, 10), (300, 200));
    assert_eq!(s.botones().len(), HERRAMIENTAS.len() + ACCIONES.len());
    for (b, a) in [
        (Boton::Accion(Accion::Compartir), Accion::Compartir),
        (Boton::Accion(Accion::Imprimir), Accion::Imprimir),
        (Boton::Accion(Accion::Copiar), Accion::Copiar),
        (Boton::Accion(Accion::Guardar), Accion::Guardar),
        (Boton::Accion(Accion::GuardarComo), Accion::GuardarComo),
    ] {
        assert_eq!(s.raton_abajo(boton(&s, b)), Orden::Terminar(a));
    }
    assert_eq!(s.raton_abajo(boton(&s, Boton::Cerrar)), Orden::Cerrar);
    assert_eq!(s.tecla(0x53, CTRL, NADA), Orden::Terminar(Accion::Guardar));
    assert_eq!(
        s.tecla(0x53, CTRL, true),
        Orden::Terminar(Accion::GuardarComo)
    );
    assert_eq!(s.tecla(0x50, CTRL, NADA), Orden::Terminar(Accion::Imprimir));
    assert_eq!(
        s.tecla(0x44, CTRL, NADA),
        Orden::Terminar(Accion::Compartir)
    );
    assert_eq!(s.tecla(teclas::ESCAPE, NADA, NADA), Orden::Cerrar);
    let mut vacia = escena();
    assert_eq!(
        vacia.tecla(0x43, CTRL, NADA),
        Orden::Nada,
        "sin selección no se copia"
    );
}

#[test]
fn doble_clic_dentro_de_la_seleccion_copia() {
    let mut s = con_seleccion((10, 10), (200, 100));
    s.raton_abajo((50, 50));
    s.raton_arriba((50, 50));
    assert_eq!(
        s.seleccion(),
        Some(Rect::nuevo(10, 10, 190, 90)),
        "un clic no pierde la selección"
    );
    assert_eq!(s.doble_clic((50, 50)), Orden::Terminar(Accion::Copiar));
}

#[test]
fn mover_redimensionar_y_ctrl_a() {
    let mut s = con_seleccion((100, 100), (300, 200));
    assert_eq!(s.puntero((200, 150)), Puntero::Mover);
    arrastrar(&mut s, (200, 150), (250, 170));
    assert_eq!(
        s.seleccion(),
        Some(Rect::nuevo(150, 120, 200, 100)),
        "se mueve"
    );
    assert_eq!(s.puntero((350, 220)), Puntero::NoroesteSureste);
    arrastrar(&mut s, (350, 220), (400, 300));
    assert_eq!(
        s.seleccion(),
        Some(Rect::nuevo(150, 120, 250, 180)),
        "se agranda desde la esquina"
    );
    arrastrar(&mut s, (200, 150), (5000, 5000));
    assert_eq!(
        s.seleccion(),
        Some(Rect::nuevo(650, 320, 250, 180)),
        "no se sale de la pantalla"
    );
    s.raton_mueve((10, 10));
    s.tecla(0x41, CTRL, NADA);
    assert_eq!(
        s.seleccion(),
        Some(Rect::nuevo(0, 0, 900, 500)),
        "Ctrl+A: pantalla completa"
    );
}

#[test]
fn lapiz_linea_rectangulo_y_mayus() {
    let mut s = con_seleccion((20, 20), (880, 480));
    herramienta(&mut s, Herramienta::Lapiz);
    s.raton_abajo((100, 100));
    for x in (100..200).step_by(5) {
        s.raton_mueve((x, 100 + (x - 100) / 4));
    }
    s.raton_arriba((200, 125));
    assert!(matches!(&s.anotaciones[0], Anotacion::Lapiz { puntos, .. } if puntos.len() > 10));

    assert_eq!(s.tecla(0x49, NADA, NADA), Orden::Repintar, "I: línea");
    s.modificadores(true);
    arrastrar(&mut s, (300, 300), (500, 310));
    assert_eq!(
        s.anotaciones[1],
        Anotacion::Linea {
            desde: (300, 300),
            hasta: (500, 300),
            color: ROJO,
            grosor: 4.0
        },
        "Mayús: horizontal"
    );

    s.tecla(0x52, NADA, NADA);
    arrastrar(&mut s, (600, 100), (700, 160));
    assert!(
        matches!(
            s.anotaciones[2],
            Anotacion::Rectangulo {
                hasta: (700, 200),
                ..
            }
        ),
        "Mayús: cuadrado"
    );
    s.modificadores(false);

    // Un clic con la línea no deja nada.
    s.tecla(0x49, NADA, NADA);
    s.raton_abajo((50, 400));
    s.raton_arriba((51, 400));
    assert_eq!(s.anotaciones.len(), 3);
    vista_coherente(&s);
}

#[test]
fn marcador_con_su_propio_color() {
    let mut s = con_seleccion((20, 20), (880, 480));
    herramienta(&mut s, Herramienta::Marcador);
    assert_eq!(
        s.color_actual(),
        AMARILLO,
        "el marcador empieza en amarillo"
    );
    arrastrar(&mut s, (100, 220), (450, 220));
    let r = s.resultado().unwrap();
    let p = r.pixel(302 - 20, 216 - 20); // hueco entre las barras de la «contraseña»
    assert!(
        p[0] < 100 && p[1] > 200,
        "fondo resaltado en amarillo: {p:?}"
    );
    herramienta(&mut s, Herramienta::Flecha);
    assert_eq!(
        s.color_actual(),
        ROJO,
        "las demás herramientas conservan su color"
    );
}

#[test]
fn paleta_de_colores_grosor_y_rueda() {
    let mut s = con_seleccion((20, 20), (600, 400));
    herramienta(&mut s, Herramienta::Flecha);
    assert_eq!(s.raton_abajo(boton(&s, Boton::Color)), Orden::Repintar);
    assert!(s.rect_paleta().is_some());
    let pantalla = pintar_en_memoria(&mut s);
    guardar(&pantalla, "rs-ui-paleta.png");
    let verde = s
        .elementos_paleta()
        .into_iter()
        .find(|e| e.0 == ElementoPaleta::Color(3))
        .unwrap()
        .1;
    s.raton_abajo(verde.centro());
    assert_eq!(s.color_actual(), PALETA[3].0);
    assert!(!s.paleta, "elegir un color cierra la paleta");

    s.raton_abajo(boton(&s, Boton::Color));
    let grueso = s
        .elementos_paleta()
        .into_iter()
        .find(|e| e.0 == ElementoPaleta::Grosor(2))
        .unwrap()
        .1;
    s.raton_abajo(grueso.centro());
    assert_eq!(s.grosor, 8.0);
    s.raton_abajo(boton(&s, Boton::Color));
    let mas = s
        .elementos_paleta()
        .into_iter()
        .find(|e| e.0 == ElementoPaleta::MasColores)
        .unwrap()
        .1;
    assert_eq!(s.raton_abajo(mas.centro()), Orden::MasColores);

    assert_eq!(s.rueda(-3), Orden::Aviso);
    assert_eq!(s.grosor, 5.0);
    assert_eq!(s.consejo().as_deref(), Some("Grosor: 5 px"));
    arrastrar(&mut s, (100, 100), (300, 100));
    assert!(
        matches!(s.anotaciones[0], Anotacion::Flecha { color, grosor, .. } if color == PALETA[3].0 && grosor == 5.0)
    );
}

#[test]
fn texto_libre_escribir_editar_y_deshacer() {
    let mut s = con_seleccion((20, 20), (880, 480));
    assert_eq!(s.tecla(0x54, NADA, NADA), Orden::Repintar, "T: texto");
    assert_eq!(s.puntero((300, 300)), Puntero::Texto);
    s.raton_abajo((300, 300));
    s.raton_arriba((300, 300));
    escribir(&mut s, "Hola");
    // Las letras de los atajos no cambian de herramienta mientras se escribe.
    assert_eq!(s.tecla(0x4C, NADA, NADA), Orden::Nada);
    s.tecla(teclas::ENTER, NADA, true); // Mayús+Enter: nueva línea
    escribir(&mut s, "mundo!\u{8}");
    s.pegar(" y más\r\n");
    s.rueda(2);
    guardar(&pintar_en_memoria(&mut s), "rs-ui-texto.png");
    assert_eq!(
        s.tecla(teclas::ENTER, NADA, NADA),
        Orden::Repintar,
        "Enter termina"
    );
    let Anotacion::Texto { texto, tamano, .. } = &s.anotaciones[0] else {
        panic!()
    };
    assert_eq!(texto, "Hola\nmundo y más\n");
    assert_eq!(*tamano, 28);
    assert!(s.editando.is_none());

    // Clic sobre el texto con la herramienta: se edita.
    s.raton_abajo((310, 300));
    assert!(s.editando.is_some());
    escribir(&mut s, "!");
    s.raton_abajo((700, 100)); // clic fuera: termina y empieza otro texto vacío
    s.tecla(teclas::ESCAPE, NADA, NADA); // vacío: desaparece
    assert_eq!(s.anotaciones.len(), 1);
    let Anotacion::Texto { texto, .. } = &s.anotaciones[0] else {
        panic!()
    };
    assert!(texto.ends_with('!'));

    s.tecla(0x5A, CTRL, NADA);
    let Anotacion::Texto { texto, .. } = &s.anotaciones[0] else {
        panic!()
    };
    assert_eq!(texto, "Hola\nmundo y más\n", "deshacer la edición");
    s.tecla(0x5A, CTRL, NADA);
    assert!(s.anotaciones.is_empty(), "deshacer el texto");
    s.tecla(0x59, CTRL, NADA);
    assert_eq!(s.anotaciones.len(), 1, "rehacer");
    vista_coherente(&s);
}

#[test]
fn flechas_numeradas_textos_y_leyenda() {
    let mut s = con_seleccion((50, 40), (850, 460));
    assert_eq!(
        s.tecla(0x4E, NADA, NADA),
        Orden::Repintar,
        "N elige la flecha numerada"
    );
    arrastrar(&mut s, (520, 110), (700, 200));
    arrastrar(&mut s, (520, 250), (700, 300));
    s.raton_abajo((180, 380));
    s.raton_arriba((180, 380));
    assert_eq!(s.textos_pasos(), vec!["", "", ""]);
    guardar(&pintar_en_memoria(&mut s), "rs-pasos-1-numeros.png");

    assert_eq!(
        herramienta(&mut s, Herramienta::Flecha),
        Orden::Pasos { foco: 0 }
    );
    s.poner_texto(0, "Abrir el menú Archivo");
    s.poner_texto(1, "Elegir «Exportar como PDF»");
    s.poner_texto(2, "El botón queda deshabilitado (error)");
    assert_eq!(s.pasos_cerrados(true), Orden::Repintar);
    let vista = pintar_en_memoria(&mut s);
    guardar(&vista, "rs-pasos-2-textos.png");
    assert!(
        rojo_vivo(vista.pixel(520, 110 - 10)),
        "círculo del número 1"
    );

    s.poner_leyenda(true);
    guardar(&s.resultado().unwrap(), "rs-pasos-4-leyenda.png");
    s.poner_leyenda(false);

    assert_eq!(s.tecla(0x5A, CTRL, NADA), Orden::Repintar);
    assert_eq!(s.textos_pasos().len(), 2);
    vista_coherente(&s);
}

#[test]
fn cancelar_el_cuadro_restaura_los_textos() {
    let mut s = con_seleccion((50, 40), (850, 460));
    s.herramienta = Some(Herramienta::Paso);
    arrastrar(&mut s, (300, 200), (500, 200));
    assert_eq!(
        s.clic_derecho(),
        Orden::Pasos { foco: 0 },
        "clic derecho suelta la herramienta y pide textos"
    );
    s.poner_texto(0, "Primero");
    s.pasos_cerrados(true);
    assert_eq!(s.doble_clic((300, 200)), Orden::Pasos { foco: 0 });
    s.poner_texto(0, "Otro texto");
    s.poner_leyenda(true);
    s.pasos_cerrados(false);
    assert_eq!(s.textos_pasos(), vec!["Primero"]);
    assert!(!s.leyenda());
}

#[test]
fn copiar_con_la_numerada_activa_pide_textos_y_luego_copia() {
    let mut s = con_seleccion((50, 40), (850, 460));
    s.herramienta = Some(Herramienta::Paso);
    arrastrar(&mut s, (300, 200), (500, 200));
    assert_eq!(s.tecla(0x43, CTRL, NADA), Orden::Pasos { foco: 0 });
    assert_eq!(s.pasos_cerrados(true), Orden::Terminar(Accion::Copiar));
}

#[test]
fn arrastrar_un_numero_lo_mueve_y_se_puede_deshacer() {
    let mut s = con_seleccion((50, 40), (850, 460));
    s.herramienta = Some(Herramienta::Paso);
    arrastrar(&mut s, (300, 200), (500, 200));
    assert_eq!(s.puntero((302, 201)), Puntero::Mover);
    arrastrar(&mut s, (300, 200), (320, 260));
    assert_eq!(s.anotaciones.len(), 1, "arrastrar un número no crea otro");
    assert!(matches!(
        s.anotaciones[0],
        Anotacion::Paso {
            desde: (320, 260),
            hasta: (520, 260),
            ..
        }
    ));
    s.tecla(0x5A, CTRL, NADA);
    assert!(matches!(
        s.anotaciones[0],
        Anotacion::Paso {
            desde: (300, 200),
            hasta: (500, 200),
            ..
        }
    ));
}

#[test]
fn interfaz_completa_con_descripcion_de_boton() {
    let mut s = con_seleccion((80, 60), (560, 360));
    herramienta(&mut s, Herramienta::Flecha);
    arrastrar(&mut s, (150, 300), (400, 120));
    herramienta(&mut s, Herramienta::Rectangulo);
    arrastrar(&mut s, (380, 90), (520, 160));
    herramienta(&mut s, Herramienta::Marcador);
    arrastrar(&mut s, (110, 210), (420, 215));
    // Ratón sobre «Lápiz»: aparece su descripción con el atajo.
    let lapiz = boton(&s, Boton::Herramienta(Herramienta::Lapiz));
    s.raton_mueve(lapiz);
    let pantalla = pintar_en_memoria(&mut s);
    guardar(&pantalla, "rs-ui-completa.png");
    let (herr, acc) = s.barras().unwrap();
    assert!(herr.x >= 560, "herramientas a la derecha de la selección");
    assert!(acc.y >= 360, "acciones debajo");
    assert_eq!(
        pantalla.pixel(herr.x + 1, herr.abajo() - 2),
        [32, 28, 28, 255],
        "fondo de la barra"
    );
    vista_coherente(&s);
}

#[test]
fn el_consejo_no_tapa_las_barras() {
    // Selección pegada arriba a la derecha: la barra de herramientas llega al borde superior.
    let mut s = con_seleccion((20, 20), (600, 400));
    herramienta(&mut s, Herramienta::Flecha);
    s.raton_abajo(boton(&s, Boton::Color));
    let pantalla = pintar_en_memoria(&mut s);
    let (herr, acc) = s.barras().unwrap();
    // Ningún píxel del fondo del consejo dentro de las barras: su primer botón se ve completo.
    let primero = s.botones()[0].1;
    assert_eq!(
        pantalla.pixel(primero.centro().0, primero.y + 2),
        [32, 28, 28, 255]
    );
    assert!(herr.y >= 0 && acc.y >= 0);
}

/// Con `ENCUADRE_PRESENTACION=<carpeta>`, genera las imágenes del README sobre una pantalla
/// de ejemplo (datos ficticios): la interfaz completa y la imagen final que se copia.
#[test]
fn imagenes_de_presentacion() {
    use crate::anotaciones::{Disposicion, pintar_mascara};
    let Some(carpeta) = std::env::var_os("ENCUADRE_PRESENTACION") else {
        return;
    };
    let rot = Rotulador::default();
    let mut img = Imagen::nueva(1280, 760, [246, 244, 242, 255]);
    let todo = img.limites();
    let texto =
        |img: &mut Imagen, x: i32, y: i32, t: &str, px: i32, negrita: bool, color: [u8; 4]| {
            let m = rot.mascara(t, px, negrita, Disposicion::Linea);
            pintar_mascara(img, &todo, &m, x, y, color);
        };
    let tinta = [40, 36, 33, 255];
    let gris = [120, 112, 105, 255];
    // Barra superior y menú lateral.
    img.rellenar(&Rect::nuevo(0, 0, 1280, 56), [110, 62, 28, 255]);
    texto(
        &mut img,
        24,
        15,
        "Facturación",
        20,
        true,
        [255, 255, 255, 255],
    );
    texto(
        &mut img,
        1080,
        18,
        "ana.garcia",
        15,
        false,
        [230, 220, 210, 255],
    );
    img.rellenar(&Rect::nuevo(0, 56, 220, 704), [236, 232, 228, 255]);
    for (i, item) in ["Inicio", "Clientes", "Facturas", "Informes", "Ajustes"]
        .iter()
        .enumerate()
    {
        if i == 2 {
            img.rellenar(
                &Rect::nuevo(0, 76 + i as i32 * 44, 220, 40),
                [222, 210, 196, 255],
            );
        }
        texto(&mut img, 28, 85 + i as i32 * 44, item, 16, i == 2, tinta);
    }
    // Formulario.
    texto(&mut img, 280, 90, "Nueva factura", 28, true, tinta);
    let filas = [
        ("Cliente", "Comercial Andina S.A."),
        ("Correo", "pagos@andina.example"),
        ("Tarjeta", "4111 1111 1111 1111"),
        ("Importe", "1.250,00 €"),
    ];
    for (i, (etiqueta, valor)) in filas.iter().enumerate() {
        let y = 160 + i as i32 * 62;
        texto(&mut img, 280, y + 10, etiqueta, 16, false, gris);
        img.rellenar(&Rect::nuevo(400, y, 360, 40), [200, 195, 190, 255]);
        img.rellenar(&Rect::nuevo(401, y + 1, 358, 38), [255, 255, 255, 255]);
        texto(&mut img, 414, y + 10, valor, 16, false, tinta);
    }
    img.rellenar(&Rect::nuevo(400, 420, 170, 42), [225, 220, 215, 255]);
    texto(&mut img, 420, 431, "Guardar borrador", 16, false, tinta);
    img.rellenar(&Rect::nuevo(590, 420, 170, 42), [200, 110, 40, 255]);
    texto(
        &mut img,
        616,
        431,
        "Emitir factura",
        16,
        true,
        [255, 255, 255, 255],
    );
    texto(
        &mut img,
        400,
        490,
        "No se pudo emitir: falta el NIF del cliente.",
        16,
        false,
        [40, 40, 190, 255],
    );

    let mut s = Superposicion::nueva(img, vec![Rect::nuevo(0, 0, 1280, 760)], 96);
    arrastrar(&mut s, (250, 70), (1100, 560));
    // Pasos.
    herramienta(&mut s, Herramienta::Paso);
    arrastrar(&mut s, (880, 180), (770, 180));
    arrastrar(&mut s, (880, 330), (765, 435));
    arrastrar(&mut s, (300, 535), (395, 505));
    herramienta(&mut s, Herramienta::Marcador);
    s.poner_texto(0, "Elegir el cliente");
    s.poner_texto(1, "Pulsar «Emitir factura»");
    s.poner_texto(2, "Aparece este error");
    s.pasos_cerrados(true);
    arrastrar(&mut s, (398, 500), (735, 500));
    // Censura del número de tarjeta.
    herramienta(&mut s, Herramienta::Censurar);
    s.raton_abajo((408, 290));
    s.raton_mueve((600, 310));
    s.raton_arriba((610, 312));
    herramienta(&mut s, Herramienta::Censurar); // soltar la herramienta
    s.raton_mueve(boton(&s, Boton::Herramienta(Herramienta::Paso)));
    let pantalla = pintar_en_memoria(&mut s);
    let _ = std::fs::create_dir_all(&carpeta);
    let ruta = std::path::Path::new(&carpeta);
    std::fs::write(ruta.join("encuadre.png"), pantalla.a_png().unwrap()).unwrap();
    std::fs::write(
        ruta.join("resultado.png"),
        s.resultado().unwrap().a_png().unwrap(),
    )
    .unwrap();
    s.poner_leyenda(true);
    std::fs::write(
        ruta.join("leyenda.png"),
        s.resultado().unwrap().a_png().unwrap(),
    )
    .unwrap();
}

#[test]
fn la_descripcion_del_boton_no_se_corta_en_el_borde() {
    // La barra queda pegada al borde derecho: la descripción va a la izquierda aunque tape algo.
    let mut s = con_seleccion((300, 100), (840, 400));
    let numerada = boton(&s, Boton::Herramienta(Herramienta::Paso));
    s.raton_mueve(numerada);
    let pantalla = pintar_en_memoria(&mut s);
    let (herr, _) = s.barras().unwrap();
    assert!(herr.derecha() > 870, "la barra está junto al borde");
    // Fondo oscuro de la descripción a la izquierda de la barra, a la altura del botón.
    assert_eq!(pantalla.pixel(herr.x - 12, numerada.1)[..3], [32, 28, 28]);
}

#[test]
fn sin_google_drive_no_aparece_compartir() {
    let mut s = escena();
    s.compartir = false;
    arrastrar(&mut s, (10, 10), (300, 200));
    assert_eq!(s.botones().len(), HERRAMIENTAS.len() + ACCIONES.len() - 1);
    assert!(
        s.botones()
            .iter()
            .all(|b| b.0 != Boton::Accion(Accion::Compartir))
    );
    assert_eq!(
        s.tecla(0x44, CTRL, NADA),
        Orden::Nada,
        "Ctrl+D no hace nada"
    );
    assert_eq!(s.tecla(0x43, CTRL, NADA), Orden::Terminar(Accion::Copiar));
}

#[test]
fn cuadro_de_pasos_dentro_de_la_superposicion() {
    // Así funciona en Linux: el cuadro se dibuja en la superposición y recibe teclado y ratón.
    let mut s = con_seleccion((50, 40), (850, 460));
    s.mas_colores = false;
    herramienta(&mut s, Herramienta::Paso);
    arrastrar(&mut s, (520, 110), (700, 200));
    arrastrar(&mut s, (520, 250), (700, 300));
    let Orden::Pasos { foco } = herramienta(&mut s, Herramienta::Flecha) else {
        panic!("pide los textos")
    };
    s.abrir_cuadro_pasos(foco);
    assert!(s.cuadro_abierto());
    escribir(&mut s, "Abrir el menúX\u{8}");
    assert_eq!(
        s.textos_pasos(),
        vec!["Abrir el menú", ""],
        "se ve en la captura mientras se escribe"
    );
    assert_eq!(
        s.tecla(teclas::ENTER, NADA, NADA),
        Orden::Repintar,
        "Enter pasa al siguiente campo"
    );
    s.pegar("Pulsar\nGuardar");
    assert_eq!(s.textos_pasos()[1], "Pulsar Guardar", "una sola línea");
    // Las letras no cambian de herramienta ni Esc cierra Encuadre: van al cuadro.
    assert_eq!(s.tecla(0x4C, NADA, NADA), Orden::Nada);
    guardar(&pintar_en_memoria(&mut s), "rs-linux-cuadro.png");
    // Clic en la casilla de la leyenda y en Aceptar.
    let caja = s.rect_cuadro().unwrap();
    let partes = s.cuadro.as_ref().unwrap().partes(&caja, |v| v);
    let centro = |p: ParteCuadro| partes.iter().find(|x| x.0 == p).unwrap().1.centro();
    s.raton_abajo(centro(ParteCuadro::Leyenda));
    assert!(s.leyenda());
    assert_eq!(s.raton_abajo(centro(ParteCuadro::Aceptar)), Orden::Repintar);
    assert!(!s.cuadro_abierto());
    assert_eq!(s.textos_pasos(), vec!["Abrir el menú", "Pulsar Guardar"]);

    // Esc cancela y deja todo como estaba.
    s.abrir_cuadro_pasos(0);
    escribir(&mut s, " más");
    s.tecla(teclas::TABULADOR, NADA, NADA);
    assert_eq!(s.tecla(teclas::ESCAPE, NADA, NADA), Orden::Repintar);
    assert!(!s.cuadro_abierto());
    assert_eq!(s.textos_pasos(), vec!["Abrir el menú", "Pulsar Guardar"]);
    vista_coherente(&s);
}
