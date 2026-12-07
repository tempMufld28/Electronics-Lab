// Local coordinates keep the same outline across rotations and editor zoom levels.
use eframe::egui::{Color32, Painter, Pos2, Shape, Stroke};

pub fn draw(
    p: &Painter,
    kind: &str,
    at: impl Fn(f32, f32) -> Pos2,
    input_y: &[f32],
    color: Color32,
    stroke: f32,
) {
    let pen = Stroke::new(stroke, color);
    let line = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([at(a.0, a.1), at(b.0, b.1)], pen);
    };
    let curve = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| {
        let points = (0..=24)
            .map(|i| {
                let t = i as f32 / 24.;
                let u = 1. - t;
                at(
                    u * u * a.0 + 2. * u * t * b.0 + t * t * c.0,
                    u * u * a.1 + 2. * u * t * b.1 + t * t * c.1,
                )
            })
            .collect();
        p.add(Shape::line(points, pen));
    };
    let disjunction = matches!(kind, "OR" | "NOR" | "XOR" | "XNOR");
    for &y in input_y {
        let end = if disjunction {
            -0.64 + 0.27 * (1. - y * y)
        } else {
            -0.64
        };
        line((-1., y), (end, y));
    }
    if disjunction {
        curve((-0.64, -1.), (-0.10, 0.), (-0.64, 1.));
        curve((-0.64, -1.), (0.25, -1.), (0.60, 0.));
        curve((-0.64, 1.), (0.25, 1.), (0.60, 0.));
        if matches!(kind, "XOR" | "XNOR") {
            curve((-0.80, -1.), (-0.26, 0.), (-0.80, 1.));
        }
    } else {
        line((-0.64, -1.), (-0.64, 1.));
        if kind == "NOT" {
            line((-0.64, -1.), (0.60, 0.));
            line((-0.64, 1.), (0.60, 0.));
        } else {
            line((-0.64, -1.), (0., -1.));
            line((-0.64, 1.), (0., 1.));
            let points = (0..=32)
                .map(|i| {
                    let a = std::f32::consts::PI * (i as f32 / 32. - 0.5);
                    at(0.6 * a.cos(), a.sin())
                })
                .collect();
            p.add(Shape::line(points, pen));
        }
    }
    if matches!(kind, "NOT" | "NOR" | "NAND" | "XNOR") {
        let radius = at(0.70, 0.).distance(at(0.60, 0.));
        p.circle_stroke(at(0.70, 0.), radius, pen);
        line((0.80, 0.), (1., 0.));
    } else {
        line((0.6, 0.), (1., 0.));
    }
}
