use crate::model::{Component, Point, is_resistor};
use eframe::egui::{self, Color32, Pos2, Stroke, vec2};

pub fn pins(kind: &str) -> Vec<&'static str> {
    let k = kind.to_lowercase();
    if crate::logic::gate_name(kind) == Some("NOT") {
        vec!["A", "Y"]
    } else if k == "osciloscopio" {
        vec!["SIG", "REF"]
    } else if kind == crate::model::AC_GENERATOR {
        vec!["OUT", "REF"]
    } else if k.contains("batería") || matches!(k.as_str(), "voltímetro" | "amperímetro") {
        vec!["+", "−"]
    } else if k == "fototransistor" {
        vec!["C", "E"]
    } else if k.starts_with("bjt") || k == "par darlington" {
        vec!["B", "C", "E"]
    } else if k.contains("mosfet") || k.contains("jfet") {
        vec!["G", "D", "S"]
    } else if k == "igbt" {
        vec!["G", "C", "E"]
    } else if k == "potenciómetro" || k.contains("potenciómetro de ajuste") {
        vec!["1", "3", "W"]
    } else if k.starts_with("diodo") || k == "fotodiodo" || k.starts_with("led ") {
        match k.as_str() {
            "led rgb" => vec!["R", "COM", "G", "B"],
            _ => vec!["A", "K"],
        }
    } else if matches!(k.as_str(), "and" | "or" | "nand" | "nor" | "xor" | "xnor") {
        vec!["A", "Y", "B"]
    } else if k.contains("spdt") {
        vec!["COM", "NO", "NC"]
    } else if k.contains("dpdt") {
        vec!["C1", "NO1", "NC1", "C2", "NO2", "NC2"]
    } else if k.contains("dpst") {
        vec!["1", "2", "3", "4"]
    } else if k.contains("relevador") {
        vec!["A1", "A2", "COM", "NO", "NC"]
    } else if k.starts_with("transformador") {
        vec!["P1", "P2", "S1", "S2"]
    } else if k.starts_with("servo") {
        vec!["+", "−", "PWM"]
    } else if k.contains("operacional") {
        vec!["+", "OUT", "−", "V+", "V−"]
    } else if k.starts_with("terminal") {
        vec![if k.contains("tierra") {
            "GND"
        } else if k.contains("negativo") {
            "−"
        } else {
            "+"
        }]
    } else {
        vec!["1", "2"]
    }
}
pub fn symbol_pin_layout(kind: &str) -> Option<&'static [(i32, i32)]> {
    let k = kind.to_lowercase();
    if k.starts_with("relevador de estado sólido") {
        Some(&[(-1, -1), (-1, 1), (1, -1), (1, 1)])
    } else if k.starts_with("relevador") {
        Some(&[(-1, -1), (-1, 1), (0, 1), (1, -1), (1, 1)])
    } else if let Some(g) = crate::logic::gate_name(kind) {
        if g == "NOT" {
            Some(&[(-1, 0), (1, 0)])
        } else {
            Some(&[(-1, -1), (1, 0), (-1, 1)])
        }
    } else if k.starts_with("transformador") {
        Some(&[(-1, -1), (-1, 1), (1, -1), (1, 1)])
    } else if k == "fototransistor" {
        Some(&[(0, -1), (0, 1)])
    } else if k.starts_with("bjt")
        || k.contains("fet")
        || matches!(k.as_str(), "igbt" | "par darlington")
    {
        Some(&[(-1, 0), (0, -1), (0, 1)])
    } else {
        None
    }
}
impl Component {
    pub fn pin_labels(&self) -> Vec<&str> {
        if self.schematic_pins && self.kind.starts_with("Relevador de estado sólido") {
            return vec!["+", "−", "T1", "T2"];
        }
        if let Some(chip) = &self.chip {
            chip.inputs
                .iter()
                .map(String::as_str)
                .chain(["Y"])
                .collect()
        } else {
            pins(&self.kind)
        }
    }
    pub fn half_size(&self, step: f32) -> egui::Vec2 {
        let size = if self.chip.is_some() {
            vec2(2., self.chip_height())
        } else if self.schematic_pins {
            vec2(1., 1.)
        } else {
            vec2(1., 0.64)
        };
        if self.rotation.is_multiple_of(180) {
            size * step
        } else {
            vec2(size.y, size.x) * step
        }
    }
    pub fn chip_height(&self) -> f32 {
        self.chip
            .as_ref()
            .map_or(1., |c| (c.inputs.len() as f32 / 2.).ceil().max(1.))
    }

    pub fn terminals(&self) -> Vec<Point> {
        if let Some(chip) = &self.chip {
            let n = chip.inputs.len() as i32;
            return (0..n)
                .map(|i| self.grid_pin((-2, i - n / 2)))
                .chain([self.grid_pin((2, 0))])
                .collect();
        }
        if self.schematic_pins
            && let Some(layout) = symbol_pin_layout(&self.kind)
        {
            return layout.iter().map(|&p| self.grid_pin(p)).collect();
        }
        pins(&self.kind)
            .iter()
            .enumerate()
            .map(|(i, _)| {
                self.grid_pin(match i {
                    0 => (-1, 0),
                    1 => (1, 0),
                    _ => (((i as i32 - 2) / 2), if i % 2 == 0 { 1 } else { -1 }),
                })
            })
            .collect()
    }
}
pub fn pin_label(c: &Component, pin: Point) -> (egui::Vec2, egui::Align2) {
    if c.schematic_pins && pin.y != c.pos.y {
        let side = if pin.x < c.pos.x { -1. } else { 1. };
        (
            vec2(side * 7., 0.),
            if side < 0. {
                egui::Align2::RIGHT_CENTER
            } else {
                egui::Align2::LEFT_CENTER
            },
        )
    } else {
        (vec2(0., 5.), egui::Align2::CENTER_TOP)
    }
}
pub fn description(family: &str) -> &'static str {
    match family {
        "Baterías" => "Mantiene una diferencia de potencial continua entre + y −.",
        "Alimentación y terminales" => {
            "Identifica un nodo de alimentación o la referencia de tierra."
        }
        "LED" => "Emite luz cuando circula corriente en sentido directo.",
        "Motores" => "Convierte energía eléctrica en movimiento de rotación.",
        "Servomotores" => "Controla el movimiento del eje mediante una señal de mando.",
        "Displays" => "Representa caracteres o patrones mediante segmentos o puntos.",
        "Interruptores" | "Pulsadores" => {
            "Abre, cierra o conmuta contactos para controlar el paso de corriente."
        }
        "Relevadores" => "Una señal de control conmuta un circuito de contactos.",
        "Diodos" => "Controla la conducción entre ánodo y cátodo según la polarización.",
        "Transistores" => {
            "El terminal de control regula la corriente entre los otros dos terminales."
        }
        "Compuertas lógicas" => "Obtiene una salida binaria a partir de las señales de entrada.",
        "Flip-flops" | "Registros" => {
            "Almacena información binaria y la actualiza con señales de control."
        }
        "Temporizador 555" => "Genera pulsos o intervalos de tiempo.",
        "Amplificadores" => "Amplifica una señal eléctrica usando alimentación externa.",
        "Buffers" => "Transmite una señal digital a la siguiente etapa.",
        s if s.contains("Resistencias") => "Limita la corriente y produce una caída de tensión.",
        s if s.contains("Capacitores") || s == "Otros" => "Almacena carga y energía eléctrica.",
        "Instrumentos de medición" => "Mide una magnitud eléctrica en el circuito.",
        "Componentes y equipo magnético" => "Transfiere energía entre devanados por inducción.",
        _ => "Genera una señal eléctrica para excitar el circuito.",
    }
}
pub fn symbol(
    p: &egui::Painter,
    c: &Component,
    center: Pos2,
    step: f32,
    color: Color32,
    bg: Color32,
    active: bool,
) {
    let at = |x: f32, y: f32| {
        let (x, y) = match c.rotation % 360 {
            90 => (-y, x),
            180 => (-x, -y),
            270 => (y, -x),
            _ => (x, y),
        };
        center + vec2(x, y) * step
    };
    let line = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([at(a.0, a.1), at(b.0, b.1)], Stroke::new(2.0_f32, color));
    };
    let k = c.kind.to_lowercase();
    let circle = |x, y, r| {
        p.circle_stroke(at(x, y), step * r, Stroke::new(1.7_f32, color));
    };
    let text = |x, y, label: &str| {
        p.text(
            at(x, y),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::monospace((step * 0.48).clamp(7., 20.)),
            color,
        );
    };
    let path = |points: &[(f32, f32)]| {
        for pair in points.windows(2) {
            line(pair[0], pair[1]);
        }
    };
    let body = |mark: &str| {
        let bounds = egui::Rect::from_two_pos(at(-0.65, -0.52), at(0.65, 0.52));
        p.rect_stroke(
            bounds,
            0.,
            Stroke::new(1.7_f32, color),
            egui::StrokeKind::Inside,
        );
        for pin in c.terminals() {
            let tip = center + vec2((pin.x - c.pos.x) as f32, (pin.y - c.pos.y) as f32) * step;
            p.line_segment([tip, bounds.clamp(tip)], Stroke::new(1.7_f32, color));
        }
        text(0., 0., mark);
    };
    let arrow = |start: (f32, f32), end: (f32, f32)| {
        let origin = at(start.0, start.1);
        p.arrow(
            origin,
            at(end.0, end.1) - origin,
            Stroke::new(1.5_f32, color),
        );
    };
    if let Some(chip) = &c.chip {
        let h = c.chip_height();
        let bounds = egui::Rect::from_two_pos(at(-1.35, -h), at(1.35, h));
        p.rect_stroke(
            bounds,
            2.,
            Stroke::new(1.8_f32, color),
            egui::StrokeKind::Inside,
        );
        for i in 0..chip.inputs.len() {
            let y = (i as i32 - chip.inputs.len() as i32 / 2) as f32;
            line((-2., y), (-1.35, y.clamp(-h, h)));
        }
        line((1.35, 0.), (2., 0.));
        text(0., 0., "IC");
    } else if let Some(g) = crate::logic::gate_name(&c.kind) {
        let ys: &[f32] = if g == "NOT" { &[0.] } else { &[-0.55, 0.55] };
        crate::gate_symbol::draw(p, g, |x, y| at(0.83 * x, 0.65 * y), ys, color, 1.8);
        let left = -0.83;
        if g == "NOT" {
            line((-1., 0.), (left, 0.));
        } else if c.schematic_pins {
            for s in [-1., 1.] {
                path(&[
                    (-1., s),
                    (-0.92, s),
                    (-0.92, s * 0.3575),
                    (left, s * 0.3575),
                ]);
            }
        } else {
            path(&[(-1., 0.), (-0.94, 0.), (-0.94, -0.3575), (left, -0.3575)]);
            path(&[(0., 1.), (-0.92, 1.), (-0.92, 0.3575), (left, 0.3575)]);
        }
        line((0.83, 0.), (1., 0.));
    } else if k.starts_with("relevador") && c.schematic_pins {
        let ssr = k.contains("estado sólido");
        path(&[(-1., -1.), (-0.60, -1.), (-0.60, -0.52)]);
        path(&[(-1., 1.), (-0.60, 1.), (-0.60, 0.52)]);
        if ssr {
            path(&[
                (-0.82, -0.52),
                (-0.38, -0.52),
                (-0.38, 0.52),
                (-0.82, 0.52),
                (-0.82, -0.52),
            ]);
            arrow((-0.76, -0.1), (-0.52, 0.08));
            arrow((-0.65, 0.13), (-0.41, 0.31));
            path(&[(1., -1.), (0.56, -1.), (0.56, -0.34)]);
            path(&[(1., 1.), (0.56, 1.), (0.56, 0.34)]);
            path(&[
                (0.30, -0.34),
                (0.82, -0.34),
                (0.82, 0.34),
                (0.30, 0.34),
                (0.30, -0.34),
            ]);
            if active {
                line((0.56, -0.34), (0.56, 0.34));
            }
            return;
        } else {
            let coil = (0..=48)
                .map(|i| {
                    let angle = i as f32 * std::f32::consts::PI / 12.;
                    at(
                        -0.60 + 0.23 * angle.sin().abs(),
                        -0.52 + 1.04 * i as f32 / 48.,
                    )
                })
                .collect();
            p.add(egui::Shape::line(coil, Stroke::new(1.8_f32, color)));
        }
        let y = if active { -0.42 } else { 0.42 };
        path(&[(0., 1.), (0., 0.64), (0.12, 0.12)]);
        line((0.12, 0.12), (0.66, y));
        for s in [-1., 1.] {
            path(&[(0.66, s * 0.42), (0.86, s * 0.42), (0.86, s), (1., s)]);
            circle(0.66, s * 0.42, 0.055);
        }
        if k.contains("reed") {
            p.rect_stroke(
                egui::Rect::from_two_pos(at(-0.05, -0.56), at(0.80, 0.56)),
                step * 0.12,
                Stroke::new(1_f32, color),
                egui::StrokeKind::Inside,
            );
        }
    } else if k.contains("batería") {
        line((-1., 0.), (-0.2, 0.));
        line((-0.2, -0.53), (-0.2, 0.53));
        line((0.2, -0.26), (0.2, 0.26));
        line((0.2, 0.), (1., 0.));
    } else if k.starts_with("bjt")
        || k == "fototransistor"
        || k == "par darlington"
        || k.contains("fet")
        || k == "igbt"
    {
        // The upper and lower branches meet the same two leads in every variant.
        let optical = k == "fototransistor";
        let top = (0., -0.62);
        let bottom = (0., 0.62);
        if c.schematic_pins {
            line(top, (0., -1.));
            line(bottom, (0., 1.));
        } else if optical {
            path(&[top, (-1., -0.62), (-1., 0.)]);
            path(&[bottom, (1., 0.62), (1., 0.)]);
        } else {
            path(&[top, (0.75, -0.62), (0.75, 0.), (1., 0.)]);
            line(bottom, (0., 1.));
        }
        if !optical {
            line((-1., 0.), (-0.43, 0.));
        }
        let tip = |from: (f32, f32), to: (f32, f32)| {
            let end = at(to.0, to.1);
            let dir = (end - at(from.0, from.1)).normalized();
            let base = end - dir * step * 0.22;
            let side = vec2(-dir.y, dir.x) * step * 0.10;
            p.add(egui::Shape::convex_polygon(
                vec![end, base + side, base - side],
                color,
                Stroke::NONE,
            ));
        };
        if k.contains("fet") {
            let jfet = k.contains("jfet");
            if jfet {
                circle(-0.10, 0., 0.64);
            }
            path(&[top, (0., -0.36), (-0.15, -0.36)]);
            path(&[bottom, (0., 0.36), (-0.15, 0.36)]);
            if jfet || k.contains("agotamiento") {
                line((-0.15, -0.44), (-0.15, 0.44));
            } else {
                for y in [-0.36, 0., 0.36] {
                    line((-0.15, y - 0.09), (-0.15, y + 0.09));
                }
            }
            if jfet {
                line((-0.43, 0.), (-0.15, 0.));
                if k.contains("canal p") {
                    tip((-0.15, 0.), (-0.41, 0.));
                } else {
                    tip((-0.43, 0.), (-0.15, 0.));
                }
            } else {
                line((-0.43, -0.41), (-0.43, 0.41));
                path(&[(-0.15, 0.), (0.21, 0.), (0.21, 0.50), (0., 0.50)]);
                if k.contains("canal p") {
                    tip((-0.15, 0.), (0.16, 0.));
                } else if k.contains("canal n") {
                    tip((0.16, 0.), (-0.14, 0.));
                }
            }
        } else if k == "par darlington" {
            line((-0.43, -0.32), (-0.43, 0.30));
            path(&[(-0.43, -0.16), (0., -0.53), top]);
            path(&[(-0.43, 0.09), (-0.20, 0.29), (-0.04, 0.29)]);
            tip((-0.43, 0.09), (-0.20, 0.29));
            line((-0.04, 0.04), (-0.04, 0.51));
            path(&[(-0.04, 0.15), (0.34, -0.18), (0.34, -0.53), (0., -0.53)]);
            path(&[(-0.04, 0.40), (0.20, 0.62), bottom]);
            tip((-0.04, 0.40), (0.20, 0.62));
        } else {
            let x = if k == "igbt" { -0.19 } else { -0.43 };
            if k == "igbt" {
                line((-0.43, -0.39), (-0.43, 0.39));
            }
            line((x, -0.44), (x, 0.44));
            line((x, -0.19), top);
            line((x, 0.19), bottom);
            if k.contains("pnp") {
                tip(bottom, (x, 0.19));
            } else {
                tip((x, 0.19), bottom);
            }
            if optical {
                arrow((-0.92, -0.59), (-0.59, -0.32));
                arrow((-0.94, -0.26), (-0.61, 0.01));
            }
        }
    } else if is_resistor(&k) || k.contains("potenciómetro") || k.contains("termistor") {
        line((-1., 0.), (-0.55, 0.));
        path(&[
            (-0.55, -0.20),
            (0.55, -0.20),
            (0.55, 0.20),
            (-0.55, 0.20),
            (-0.55, -0.20),
        ]);
        line((0.55, 0.), (1., 0.));
        if k.contains("potenciómetro") {
            arrow((0., 1.), (0., 0.20));
        }
        if k.contains("reóstato") || k.contains("termistor") {
            line((-0.55, 0.5), (0.55, -0.5));
        }
        if k.contains("foto") {
            arrow((-0.7, -0.8), (-0.35, -0.42));
        }
    } else if k.starts_with("led ") {
        line((-1., 0.), (-0.4, 0.));
        line((0.4, 0.), (1., 0.));
        if k == "led rgb" {
            line((0., 1.), (0., 0.4));
            line((0., -1.), (0., -0.4));
        }
        if active {
            let [r, g, b] = c.led_color;
            p.circle_filled(center, step * 0.4, Color32::from_rgb(r, g, b));
        }
        circle(0., 0., 0.4);
    } else if k.starts_with("diodo") || k == "fotodiodo" {
        line((-1., 0.), (-0.35, 0.));
        line((-0.35, -0.4), (-0.35, 0.4));
        line((-0.35, -0.4), (0.35, 0.));
        line((-0.35, 0.4), (0.35, 0.));
        line((0.35, -0.4), (0.35, 0.4));
        line((0.35, 0.), (1., 0.));
        if k.contains("schottky") {
            path(&[(0.35, -0.4), (0.52, -0.4), (0.52, -0.26)]);
            path(&[(0.35, 0.4), (0.18, 0.4), (0.18, 0.26)]);
        } else if k.contains("zener") || k.contains("tvs") {
            line((0.35, -0.4), (0.5, -0.4));
            line((0.35, 0.4), (0.2, 0.4));
        } else if k.contains("varicap") {
            line((0.5, -0.4), (0.5, 0.4));
        }
        if k == "fotodiodo" {
            arrow((-0.6, -0.8), (-0.3, -0.5));
        }
        if k.contains("láser") {
            arrow((0.15, -0.4), (0.5, -0.72));
        }
    } else if k.starts_with("terminal") {
        line((-1., 0.), (0., 0.));
        if k.contains("tierra") {
            for (i, h) in [0.45, 0.3, 0.15].into_iter().enumerate() {
                let x = i as f32 * 0.17;
                line((x, -h), (x, h));
            }
        } else {
            path(&[(-0.25, -0.25), (0., 0.), (-0.25, 0.25)]);
        }
    } else if k.starts_with("pulsador") {
        let closed = active != k.contains("(nc)");
        let bar = if closed { 0. } else { -0.25 };
        line((-1., 0.), (-0.40, 0.));
        line((0.40, 0.), (1., 0.));
        circle(-0.40, 0., 0.065);
        circle(0.40, 0., 0.065);
        line((-0.42, bar), (0.42, bar));
        line((0., bar), (0., bar - 0.22));
        line((-0.25, bar - 0.22), (0.25, bar - 0.22));
    } else if k.starts_with("interruptor") {
        let closed = active != k.contains("(nc)");
        let changeover = k.contains("spdt") || k.contains("dpdt");
        let contact = |y: f32| {
            line((-1., y), (-0.48, y));
            line((0.5, y), (1., y));
            circle(-0.48, y, 0.065);
            circle(0.5, y, 0.065);
            line((-0.48, y), (0.5, if closed { y } else { y + 0.4 }));
            if changeover {
                circle(0.5, y + 0.4, 0.065);
            }
        };
        if k.contains("dpst") {
            contact(0.);
            line((0., 1.), (-0.48, 0.65));
            line((0., -1.), (0.8, -0.65));
            path(&[(-0.48, 0.65), (0.4, if closed { -0.65 } else { -0.25 })]);
            line((0.4, -0.65), (0.8, -0.65));
        } else {
            contact(0.);
            if changeover {
                path(&[(0.5, 0.4), (0.5, 0.72), (0., 1.)]);
            }
            if k.contains("dpdt") {
                line((0., -1.), (0.15, -0.78));
                line((0.15, -0.78), (0.72, if closed { -0.42 } else { -0.88 }));
                path(&[(0.72, -0.42), (0.84, -0.42), (1., 1.)]);
                line((0.72, -0.88), (1., -1.));
            }
        }
    } else if k.contains("relevador") {
        line((-1., 0.), (-0.48, 0.));
        line((0.48, 0.), (1., 0.));
        path(&[
            (-0.48, -0.17),
            (0.48, -0.17),
            (0.48, 0.17),
            (-0.48, 0.17),
            (-0.48, -0.17),
        ]);
        if k.contains("estado sólido") {
            text(0., 0., "SSR");
        } else {
            line((-0.48, 0.17), (0.48, -0.17));
            if k.contains("reed") {
                p.rect_stroke(
                    egui::Rect::from_two_pos(at(-0.13, 0.28), at(0.79, 0.85)),
                    step * 0.13,
                    Stroke::new(1_f32, color),
                    egui::StrokeKind::Inside,
                );
            }
        }
        line((0., 1.), (0., 0.68));
        line((0., 0.68), (0.65, if active { 0.38 } else { 0.74 }));
        path(&[(0., -1.), (0.65, -0.72), (0.65, 0.38)]);
        line((0.65, 0.74), (1., 1.));
        circle(0.65, 0.38, 0.05);
        circle(0.65, 0.74, 0.05);
    } else if k.contains("corriente alterna") && k.starts_with("generador") {
        circle(0., 0., 0.55);
        line((-1., 0.), (-0.55, 0.));
        line((0.55, 0.), (1., 0.));
        let wave: Vec<_> = (0..=24)
            .map(|i| {
                let t = i as f32 / 24.;
                at((t - 0.5) * 0.68, -0.20 * (t * std::f32::consts::TAU).sin())
            })
            .collect();
        p.add(egui::Shape::line(wave, Stroke::new(2.0_f32, color)));
    } else if k == "osciloscopio" || k == "generador de señales" {
        body("");
        if k == "osciloscopio" {
            path(&[
                (-0.49, -0.34),
                (0.49, -0.34),
                (0.49, 0.34),
                (-0.49, 0.34),
                (-0.49, -0.34),
            ]);
            path(&[
                (-0.42, 0.12),
                (-0.20, 0.12),
                (-0.11, -0.20),
                (0.04, 0.22),
                (0.16, -0.08),
                (0.26, 0.12),
                (0.42, 0.12),
            ]);
        } else {
            circle(-0.32, 0., 0.15);
            path(&[
                (0., 0.15),
                (0., -0.15),
                (0.21, -0.15),
                (0.21, 0.15),
                (0.43, 0.15),
            ]);
        }
    } else if k.starts_with("motor")
        || k.starts_with("servo")
        || matches!(k.as_str(), "voltímetro" | "amperímetro")
    {
        line((-1., 0.), (-0.5, 0.));
        line((0.5, 0.), (1., 0.));
        circle(0., 0., 0.5);
        if k.starts_with("servo") {
            line((0., 0.5), (0., 1.));
        }
        text(
            0.,
            0.,
            if k.starts_with("servo") {
                "S"
            } else if k.starts_with("motor") {
                "M"
            } else if k == "amperímetro" {
                "A"
            } else if k == "voltímetro" {
                "V"
            } else {
                "∿"
            },
        );
    } else if k.contains("capacitor")
        || k.contains("capacitivo")
        || k.starts_with("película (")
        || matches!(
            k.as_str(),
            "cerámico" | "tantalio" | "mica" | "electrolítico de aluminio"
        )
    {
        line((-1., 0.), (-0.12, 0.));
        line((0.12, 0.), (1., 0.));
        for x in [-0.12, 0.12] {
            line((x, -0.45), (x, 0.45));
        }
        if k.contains("ajustable") || k.contains("trimmer") {
            arrow((-0.5, 0.5), (0.5, -0.5));
        }
        if k.contains("electrolítico") || k == "tantalio" {
            text(-0.5, -0.3, "+");
        }
    } else if k.starts_with("transformador") {
        for side in [-1., 1.] {
            let turns =
                if (side < 0. && k.contains("elevador")) || (side > 0. && k.contains("reductor")) {
                    3
                } else {
                    5
                };
            let height = 1.36 / turns as f32;
            let mut winding = Vec::new();
            for turn in 0..turns {
                for sample in 0..=12 {
                    let angle = std::f32::consts::PI * sample as f32 / 12.;
                    winding.push(at(
                        side * (0.55 - 0.27 * angle.sin()),
                        -0.68 + height * (turn as f32 + (1. - angle.cos()) * 0.5),
                    ));
                }
            }
            p.add(egui::Shape::line(winding, Stroke::new(2.0_f32, color)));
            line((side * 0.095, -0.70), (side * 0.095, 0.70));
            if c.schematic_pins {
                for end in [-1., 1.] {
                    path(&[(side * 0.55, end * 0.68), (side * 0.55, end), (side, end)]);
                }
            }
        }
        if !c.schematic_pins {
            path(&[(-1., 0.), (-1., -0.68), (-0.55, -0.68)]);
            path(&[
                (-0.55, 0.68),
                (-0.55, 0.90),
                (0.85, 0.90),
                (0.85, 0.),
                (1., 0.),
            ]);
            path(&[(0., 1.), (0., 0.68), (0.55, 0.68)]);
            path(&[(0., -1.), (0., -0.68), (0.55, -0.68)]);
        }
    } else if k.starts_with("amplificador")
        || k.starts_with("buffer")
        || k == "driver de línea"
        || k.starts_with("not ")
    {
        path(&[(-0.55, -0.55), (0.62, 0.), (-0.55, 0.55), (-0.55, -0.55)]);
        line((-1., 0.), (-0.55, 0.));
        if k.starts_with("not ") {
            circle(0.72, 0., 0.1);
            line((0.82, 0.), (1., 0.));
        } else {
            line((0.62, 0.), (1., 0.));
        }
        if k.contains("operacional") {
            path(&[(0., 1.), (-0.74, 0.7), (-0.74, 0.36), (-0.55, 0.36)]);
            line((0., -1.), (0., -0.29));
            path(&[(1., 1.), (0.25, 0.72), (0.25, 0.18)]);
            text(-0.38, 0.03, "+");
            text(-0.38, 0.34, "−");
        }
    } else if k.contains("segmentos") || k.starts_with("matriz") {
        body("");
        if k.starts_with("matriz") {
            for x in -1..=1 {
                for y in -1..=1 {
                    circle(x as f32 * 0.22, y as f32 * 0.24, 0.05);
                }
            }
        } else {
            for y in [-0.36, 0., 0.36] {
                line((-0.16, y), (0.16, y));
            }
            for x in [-0.21, 0.21] {
                line((x, -0.29), (x, -0.06));
                line((x, 0.06), (x, 0.29));
            }
            if k.contains("alfanumérico") {
                line((-0.16, -0.28), (0.16, 0.28));
            }
        }
    } else {
        let mark = match k.as_str() {
            "and" | "nand" => "&",
            "or" | "nor" => "≥1",
            "xor" | "xnor" => "=1",
            "sr" => "SR",
            "d" => "D",
            "jk" => "JK",
            "t" => "T",
            _ if k.contains("555") => "555",
            _ if k.contains("desplazamiento") => "SRG",
            _ if k.contains("serie y salida serie") => "SISO",
            _ if k.contains("serie y salida paralela") => "SIPO",
            _ if k.contains("paralela y salida serie") => "PISO",
            _ if k.contains("paralela y salida paralela") => "PIPO",
            _ => "IC",
        };
        body(mark);
        if matches!(k.as_str(), "nand" | "nor" | "xnor") {
            p.circle_filled(at(0.76, 0.), step * 0.1, bg);
            circle(0.76, 0., 0.1);
        }
    }
}

#[cfg(test)]
mod pin_tests {
    use super::*;
    use crate::model::Circuit;

    #[test]
    fn corrected_symbols_keep_pin_identity_when_rotated_or_reopened() {
        for kind in [
            "Transformador elevador",
            "BJT PNP",
            "JFET de canal N",
            "Fototransistor",
            "IGBT",
            "Par Darlington",
        ] {
            let mut circuit = Circuit::default();
            circuit.add(kind.into(), Point { x: 4, y: -3 });
            let part = &mut circuit.components[0];
            let mut expected = part.terminals();
            assert_eq!(expected.len(), pins(kind).len());
            for _ in 0..4 {
                for pin in &mut expected {
                    *pin = Point {
                        x: part.pos.x - (pin.y - part.pos.y),
                        y: part.pos.y + (pin.x - part.pos.x),
                    };
                }
                part.rotate_clockwise();
                assert_eq!(part.terminals(), expected);
                assert_eq!(part.pins(), (expected[0], expected[1]));
            }
            let mut json = serde_json::to_value(&*part).unwrap();
            let restored: Component = serde_json::from_value(json.clone()).unwrap();
            assert_eq!(restored.terminals(), expected);
            json.as_object_mut().unwrap().remove("schematic_pins");
            let legacy: Component = serde_json::from_value(json).unwrap();
            assert_eq!(legacy.terminals()[0], Point { x: 3, y: -3 });
            assert_eq!(legacy.terminals()[1], Point { x: 5, y: -3 });
        }
    }
}
