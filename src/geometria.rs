//! Rectángulos en píxeles y colocación de los elementos de la superposición.

/// Punto en píxeles (x, y).
pub type Punto = (i32, i32);

/// Rectángulo con origen arriba a la izquierda.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

impl Rect {
    pub const fn nuevo(x: i32, y: i32, ancho: i32, alto: i32) -> Self {
        Self { x, y, ancho, alto }
    }

    /// Rectángulo entre dos esquinas cualesquiera (el arrastre puede ir en cualquier dirección).
    pub fn desde_puntos(a: Punto, b: Punto) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            ancho: (a.0 - b.0).abs(),
            alto: (a.1 - b.1).abs(),
        }
    }

    pub fn derecha(&self) -> i32 {
        self.x + self.ancho
    }

    pub fn abajo(&self) -> i32 {
        self.y + self.alto
    }

    pub fn vacio(&self) -> bool {
        self.ancho <= 0 || self.alto <= 0
    }

    pub fn contiene(&self, p: Punto) -> bool {
        p.0 >= self.x && p.0 < self.derecha() && p.1 >= self.y && p.1 < self.abajo()
    }

    /// Parte común de dos rectángulos (vacía si no se tocan).
    pub fn interseccion(&self, otro: &Rect) -> Rect {
        let x = self.x.max(otro.x);
        let y = self.y.max(otro.y);
        let d = self.derecha().min(otro.derecha());
        let a = self.abajo().min(otro.abajo());
        if d <= x || a <= y {
            Rect::default()
        } else {
            Rect::nuevo(x, y, d - x, a - y)
        }
    }

    pub fn centro(&self) -> Punto {
        (self.x + self.ancho / 2, self.y + self.alto / 2)
    }

    /// Mismo rectángulo agrandado `d` píxeles por cada lado (o reducido si es negativo).
    pub fn inflado(&self, d: i32) -> Rect {
        Rect::nuevo(
            self.x - d,
            self.y - d,
            self.ancho + 2 * d,
            self.alto + 2 * d,
        )
    }
}

/// Monitor que contiene el centro del rectángulo (o el que más se solapa, o el primero).
pub fn monitor_de(r: &Rect, monitores: &[Rect]) -> Rect {
    if let Some(m) = monitores.iter().find(|m| m.contiene(r.centro())) {
        return *m;
    }
    monitores
        .iter()
        .max_by_key(|m| {
            let i = m.interseccion(r);
            i.ancho as i64 * i.alto as i64
        })
        .copied()
        .unwrap_or(*r)
}

/// Posición de la barra de botones: debajo de la selección y alineada a su derecha;
/// si no cabe, encima; si tampoco, dentro de la selección (abajo). Nunca se sale del monitor.
pub fn posicion_barra(sel: &Rect, monitor: &Rect, ancho: i32, alto: i32, margen: i32) -> Rect {
    let x_min = monitor.x + margen;
    let x_max = (monitor.derecha() - ancho - margen).max(x_min);
    let x = (sel.derecha() - ancho).clamp(x_min, x_max);

    let y = if sel.abajo() + margen + alto <= monitor.abajo() {
        sel.abajo() + margen
    } else if sel.y - margen - alto >= monitor.y {
        sel.y - margen - alto
    } else {
        (sel.abajo() - alto - margen).max(monitor.y + margen)
    };
    Rect::nuevo(x, y, ancho, alto)
}

/// Posición de la etiqueta con el tamaño: encima de la selección o, si no cabe, dentro.
pub fn posicion_etiqueta(sel: &Rect, monitor: &Rect, ancho: i32, alto: i32, margen: i32) -> Rect {
    let x = sel
        .x
        .clamp(monitor.x, (monitor.derecha() - ancho).max(monitor.x));
    let y = if sel.y - alto - margen >= monitor.y {
        sel.y - alto - margen
    } else {
        sel.y + margen
    };
    Rect::nuevo(x, y, ancho, alto)
}

/// Parte de la selección bajo el puntero: un borde o esquina (para redimensionar) o el interior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zona {
    Dentro,
    Norte,
    Sur,
    Este,
    Oeste,
    NorOeste,
    NorEste,
    SurOeste,
    SurEste,
}

/// Zona de `sel` en `p` con una tolerancia de `tol` píxeles alrededor del borde.
pub fn zona_en(sel: &Rect, p: Punto, tol: i32) -> Option<Zona> {
    let fuera = !sel.inflado(tol).contiene(p);
    if fuera {
        return None;
    }
    let cerca = |a: i32, b: i32| (a - b).abs() <= tol;
    let (n, s) = (cerca(p.1, sel.y), cerca(p.1, sel.abajo()));
    let (o, e) = (cerca(p.0, sel.x), cerca(p.0, sel.derecha()));
    Some(match (n, s, o, e) {
        (true, _, true, _) => Zona::NorOeste,
        (true, _, _, true) => Zona::NorEste,
        (_, true, true, _) => Zona::SurOeste,
        (_, true, _, true) => Zona::SurEste,
        (true, ..) => Zona::Norte,
        (_, true, ..) => Zona::Sur,
        (_, _, true, _) => Zona::Oeste,
        (_, _, _, true) => Zona::Este,
        _ if sel.contiene(p) => Zona::Dentro,
        _ => return None,
    })
}

/// Selección tras arrastrar una zona (dx, dy). Si se cruza un borde, se da la vuelta sola.
pub fn redimensionar(sel: &Rect, zona: Zona, dx: i32, dy: i32) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (sel.x, sel.y, sel.derecha(), sel.abajo());
    match zona {
        Zona::Dentro => return Rect::nuevo(sel.x + dx, sel.y + dy, sel.ancho, sel.alto),
        Zona::Norte => y0 += dy,
        Zona::Sur => y1 += dy,
        Zona::Oeste => x0 += dx,
        Zona::Este => x1 += dx,
        Zona::NorOeste => (x0, y0) = (x0 + dx, y0 + dy),
        Zona::NorEste => (x1, y0) = (x1 + dx, y0 + dy),
        Zona::SurOeste => (x0, y1) = (x0 + dx, y1 + dy),
        Zona::SurEste => (x1, y1) = (x1 + dx, y1 + dy),
    }
    Rect::desde_puntos((x0, y0), (x1, y1))
}

/// Mueve `r` dentro de `limites` sin cambiar su tamaño.
pub fn dentro_de(r: &Rect, limites: &Rect) -> Rect {
    let x =
        r.x.clamp(limites.x, (limites.derecha() - r.ancho).max(limites.x));
    let y =
        r.y.clamp(limites.y, (limites.abajo() - r.alto).max(limites.y));
    Rect::nuevo(x, y, r.ancho.min(limites.ancho), r.alto.min(limites.alto))
}

/// Con Mayús: el punto `b` se ajusta al ángulo múltiplo de 45° más cercano desde `a`.
pub fn restringir_45(a: Punto, b: Punto) -> Punto {
    let (dx, dy) = ((b.0 - a.0) as f64, (b.1 - a.1) as f64);
    let largo = dx.hypot(dy);
    let angulo = (dy.atan2(dx) / std::f64::consts::FRAC_PI_4).round() * std::f64::consts::FRAC_PI_4;
    (
        a.0 + (largo * angulo.cos()).round() as i32,
        a.1 + (largo * angulo.sin()).round() as i32,
    )
}

/// Con Mayús: el punto `b` forma un cuadrado con `a`.
pub fn restringir_cuadrado(a: Punto, b: Punto) -> Punto {
    let lado = (b.0 - a.0).abs().max((b.1 - a.1).abs());
    (
        a.0 + lado * (b.0 - a.0).signum(),
        a.1 + lado * (b.1 - a.1).signum(),
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn desde_puntos_normaliza_cualquier_direccion() {
        assert_eq!(
            Rect::desde_puntos((50, 40), (10, 100)),
            Rect::nuevo(10, 40, 40, 60)
        );
        assert_eq!(Rect::desde_puntos((5, 5), (5, 5)), Rect::nuevo(5, 5, 0, 0));
    }

    #[test]
    fn interseccion() {
        let a = Rect::nuevo(0, 0, 100, 100);
        assert_eq!(
            a.interseccion(&Rect::nuevo(50, 80, 100, 100)),
            Rect::nuevo(50, 80, 50, 20)
        );
        assert!(a.interseccion(&Rect::nuevo(100, 0, 10, 10)).vacio());
    }

    #[test]
    fn contiene_excluye_el_borde_derecho_e_inferior() {
        let r = Rect::nuevo(10, 10, 5, 5);
        assert!(r.contiene((10, 10)));
        assert!(r.contiene((14, 14)));
        assert!(!r.contiene((15, 10)));
    }

    #[test]
    fn la_barra_va_debajo_si_cabe() {
        let monitor = Rect::nuevo(0, 0, 1920, 1080);
        let b = posicion_barra(&Rect::nuevo(100, 100, 600, 300), &monitor, 300, 34, 8);
        assert_eq!(b, Rect::nuevo(400, 408, 300, 34));
    }

    #[test]
    fn la_barra_sube_si_la_seleccion_llega_abajo_y_entra_si_ocupa_todo() {
        let monitor = Rect::nuevo(0, 0, 1920, 1080);
        let arriba = posicion_barra(&Rect::nuevo(100, 500, 600, 570), &monitor, 300, 34, 8);
        assert_eq!(arriba.y, 500 - 8 - 34);
        let dentro = posicion_barra(&monitor, &monitor, 300, 34, 8);
        assert_eq!(dentro, Rect::nuevo(1920 - 300 - 8, 1080 - 34 - 8, 300, 34));
    }

    #[test]
    fn la_barra_no_se_sale_por_la_izquierda() {
        let monitor = Rect::nuevo(0, 0, 1920, 1080);
        let b = posicion_barra(&Rect::nuevo(0, 100, 50, 50), &monitor, 300, 34, 8);
        assert_eq!(b.x, 8);
    }

    #[test]
    fn monitor_de_elige_el_del_centro() {
        let monitores = [
            Rect::nuevo(0, 0, 1920, 1080),
            Rect::nuevo(1920, 0, 1280, 1024),
        ];
        assert_eq!(
            monitor_de(&Rect::nuevo(1900, 10, 200, 100), &monitores),
            monitores[1]
        );
        assert_eq!(
            monitor_de(&Rect::nuevo(10, 10, 20, 20), &monitores),
            monitores[0]
        );
    }

    #[test]
    fn etiqueta_encima_o_dentro() {
        let monitor = Rect::nuevo(0, 0, 1920, 1080);
        assert_eq!(
            posicion_etiqueta(&Rect::nuevo(100, 100, 50, 50), &monitor, 80, 22, 4).y,
            74
        );
        assert_eq!(
            posicion_etiqueta(&Rect::nuevo(100, 5, 50, 50), &monitor, 80, 22, 4).y,
            9
        );
    }

    #[test]
    fn zonas_de_la_seleccion() {
        let s = Rect::nuevo(100, 100, 200, 100);
        assert_eq!(zona_en(&s, (100, 100), 6), Some(Zona::NorOeste));
        assert_eq!(zona_en(&s, (303, 205), 6), Some(Zona::SurEste));
        assert_eq!(zona_en(&s, (200, 97), 6), Some(Zona::Norte));
        assert_eq!(zona_en(&s, (296, 150), 6), Some(Zona::Este));
        assert_eq!(zona_en(&s, (200, 150), 6), Some(Zona::Dentro));
        assert_eq!(zona_en(&s, (200, 250), 6), None);
    }

    #[test]
    fn redimensionar_y_dar_la_vuelta() {
        let s = Rect::nuevo(100, 100, 200, 100);
        assert_eq!(
            redimensionar(&s, Zona::SurEste, 10, 20),
            Rect::nuevo(100, 100, 210, 120)
        );
        assert_eq!(
            redimensionar(&s, Zona::Oeste, 250, 0),
            Rect::nuevo(300, 100, 50, 100)
        );
        assert_eq!(
            redimensionar(&s, Zona::Dentro, -5, 7),
            Rect::nuevo(95, 107, 200, 100)
        );
        assert_eq!(
            dentro_de(
                &Rect::nuevo(-20, 950, 100, 100),
                &Rect::nuevo(0, 0, 1000, 1000)
            ),
            Rect::nuevo(0, 900, 100, 100)
        );
    }

    #[test]
    fn restricciones_con_mayus() {
        assert_eq!(restringir_45((0, 0), (100, 8)), (100, 0));
        assert_eq!(restringir_45((0, 0), (0, -50)), (0, -50));
        let d = restringir_45((0, 0), (90, 110));
        assert_eq!(d.0, d.1, "diagonal");
        assert_eq!(restringir_cuadrado((10, 10), (60, 30)), (60, 60));
        assert_eq!(restringir_cuadrado((10, 10), (-20, 30)), (-20, 40));
    }
}
