use crate::{
    dc,
    i18n::{Language, Text},
    model::{AC_GENERATOR, Circuit},
    theme::ThemePalette,
};
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, StrokeKind, Vec2};
use std::time::{Duration, Instant};

const SAMPLES: usize = 257;

struct Sweep {
    circuit: Circuit,
    probe: u64,
    span: f64,
    start: f64,
    values: Vec<f64>,
    error: Option<String>,
}

impl Sweep {
    fn acquire(&mut self) {
        let begin = Instant::now();
        while self.values.len() < SAMPLES && self.error.is_none() {
            let t = self.start + self.span * self.values.len() as f64 / (SAMPLES - 1) as f64;
            let value = dc::measure_at(&self.circuit, t).and_then(|r| {
                r.volts.get(&self.probe).copied().ok_or_else(|| {
                    r.meter_errors
                        .get(&self.probe)
                        .cloned()
                        .unwrap_or_else(|| "Sonda sin lectura".into())
                })
            });
            match value {
                Ok(v) => self.values.push(v),
                Err(e) => self.error = Some(e),
            }
            if begin.elapsed() >= Duration::from_millis(5) {
                break;
            }
        }
    }
}

#[derive(Default)]
pub struct Scope {
    probe: Option<u64>,
    live: bool,
    time_scale: f64,
    voltage_scale: f64,
    horizontal: f64,
    vertical: f64,
    volts_div: Option<f64>,
    sweep: Option<Sweep>,
    displayed: Option<Sweep>,
    last_change: f64,
    fixed_center: Option<f64>,
}

fn time_label(seconds: f64) -> String {
    if seconds.abs() >= 1. {
        format!("{seconds:.4} s")
    } else if seconds.abs() >= 0.001 || seconds == 0. {
        format!("{:.3} ms", seconds * 1000.)
    } else {
        format!("{:.3} µs", seconds * 1e6)
    }
}

#[allow(clippy::too_many_arguments)]
fn knob(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut f64,
    range: f64,
    readout: String,
    accent: Color32,
    palette: &ThemePalette,
    lang: Language,
) {
    let readout_width = ui
        .painter()
        .layout_no_wrap(
            readout.clone(),
            egui::TextStyle::Monospace.resolve(ui.style()),
            palette.text_primary,
        )
        .size()
        .x;
    let width = readout_width.ceil().max(72.);
    ui.allocate_ui_with_layout(
        Vec2::new(width, 0.),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.label(label);
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(46., 46.), Sense::click_and_drag());
            if response.dragged() {
                let delta = response.drag_delta();
                *value += f64::from(delta.x - delta.y) * range / 100.;
            }
            if response.hovered() {
                *value += ui.input(|i| f64::from(i.raw_scroll_delta.y)) * range / 400.;
            }
            if response.double_clicked() {
                *value = 0.;
            }
            *value = value.clamp(-range, range);
            let p = ui.painter();
            let center = rect.center();
            let direction =
                |fraction: f32| egui::Vec2::angled(std::f32::consts::PI * (0.75 + fraction * 1.5));
            for i in 0..=10 {
                let axis = direction(i as f32 / 10.);
                p.line_segment(
                    [center + axis * 19., center + axis * 22.],
                    Stroke::new(1.2_f32, palette.text_muted),
                );
            }
            p.circle(
                center,
                16.,
                palette.surface_elevated,
                Stroke::new(1.4_f32, palette.border),
            );
            let axis = direction((0.5 + *value / (2. * range)) as f32);
            p.line_segment(
                [center + axis * 5., center + axis * 14.],
                Stroke::new(2.8_f32, accent),
            );
            let hint = match lang {
                Language::Es => "Arrastra o gira la rueda. Doble clic para centrar.",
                Language::En => "Drag or scroll mouse wheel. Double-click to center.",
            };
            response.on_hover_text(hint);
            ui.monospace(readout);
        },
    );
}

impl Sweep {
    fn sample(&self, time: f64) -> Option<(f64, f64)> {
        let index = (time - self.start) / self.span * (SAMPLES - 1) as f64;
        if !(0.0..=(SAMPLES - 1) as f64 + 1e-8).contains(&index) {
            return None;
        }
        let i = index.round() as usize;
        Some((
            self.start + self.span * i as f64 / (SAMPLES - 1) as f64,
            *self.values.get(i)?,
        ))
    }
}

impl Scope {
    fn hold(&mut self) {
        if let Some(trace) = self.displayed.as_ref().or(self.sweep.as_ref()) {
            self.fixed_center = Some(trace.start + trace.span * (0.5 + self.horizontal / 10.));
        }
        if self.displayed.is_some() {
            self.sweep = None;
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        sim: Option<&Circuit>,
        time: f64,
        open: &mut bool,
        lang: Language,
        palette: &ThemePalette,
    ) {
        let title = lang.tr(Text::Oscilloscope);
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("osciloscopio"),
            egui::ViewportBuilder::default()
                .with_title(title)
                .with_inner_size([760., 490.])
                .with_min_inner_size([520., 340.]),
            |view, class| {
                view.set_visuals(palette.egui_visuals());
                if view.input(|i| i.viewport().close_requested()) {
                    *open = false;
                    return;
                }
                if class == egui::ViewportClass::Embedded {
                    egui::Window::new(title)
                        .default_size([720., 460.])
                        .open(open)
                        .show(view, |ui| self.panel(ui, sim, time, lang, palette));
                } else {
                    egui::CentralPanel::default()
                        .frame(egui::Frame::new().fill(palette.panel_bg).inner_margin(10.0))
                        .show(view, |ui| self.panel(ui, sim, time, lang, palette));
                }
            },
        );
    }
    fn panel(
        &mut self,
        ui: &mut egui::Ui,
        sim: Option<&Circuit>,
        time: f64,
        lang: Language,
        palette: &ThemePalette,
    ) {
        let Some(circuit) = sim else {
            ui.label(match lang {
                Language::Es => "Inicia la simulación con el osciloscopio conectado.",
                Language::En => "Start simulation with the oscilloscope connected.",
            });
            return;
        };
        let probes: Vec<_> = circuit
            .components
            .iter()
            .filter(|p| p.kind == "Osciloscopio")
            .collect();
        let Some(first) = probes.first() else {
            ui.label(match lang {
                Language::Es => {
                    "Coloca un osciloscopio, conecta SIG y REF, y actualiza la simulación."
                }
                Language::En => {
                    "Place an oscilloscope, connect SIG and REF, and update the simulation."
                }
            });
            return;
        };
        let selected = probes
            .iter()
            .copied()
            .find(|p| Some(p.id) == self.probe)
            .unwrap_or(first);
        let previous_probe = self.probe;
        self.probe = Some(selected.id);
        let was_live = self.live;
        ui.horizontal_wrapped(|ui| {
            let probe_lbl = match lang {
                Language::Es => "Sonda",
                Language::En => "Probe",
            };
            egui::ComboBox::from_label(probe_lbl)
                .selected_text(&selected.label)
                .show_ui(ui, |ui| {
                    for p in probes {
                        ui.selectable_value(&mut self.probe, Some(p.id), &p.label);
                    }
                });
            ui.separator();
            ui.selectable_value(
                &mut self.live,
                false,
                match lang {
                    Language::Es => "Fijar señal",
                    Language::En => "Hold Signal",
                },
            );
            ui.selectable_value(
                &mut self.live,
                true,
                match lang {
                    Language::Es => "En vivo",
                    Language::En => "Live",
                },
            );
            if ui
                .button(match lang {
                    Language::Es => "Centrar y autoescalar",
                    Language::En => "Center & Autoscale",
                })
                .clicked()
            {
                self.horizontal = 0.;
                self.vertical = 0.;
                self.time_scale = 0.;
                self.voltage_scale = 0.;
                self.volts_div = None;
            }
        });
        let probe = self.probe.unwrap();
        let hz = circuit
            .components
            .iter()
            .find(|c| c.kind == AC_GENERATOR)
            .map_or(50., |c| c.ac.unwrap_or_default().hz);
        if !hz.is_finite() || hz <= 0. {
            ui.label(match lang {
                Language::Es => "La frecuencia debe ser positiva.",
                Language::En => "Frequency must be positive.",
            });
            return;
        }
        if previous_probe != self.probe {
            self.sweep = None;
            self.displayed = None;
            self.volts_div = None;
            self.last_change = 0.;
            self.fixed_center = None;
        }
        if was_live && !self.live {
            self.hold();
        }
        let default_span = 2. / hz;
        let horizontal_color = palette.accent;
        let vertical_color = palette.success;
        let time_div = default_span * 2f64.powf(self.time_scale) / 10.;
        let volts_div = self.volts_div.unwrap_or(1.) * 2f64.powf(self.voltage_scale);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            knob(
                ui,
                match lang {
                    Language::Es => "Tiempo/div",
                    Language::En => "Time/div",
                },
                &mut self.time_scale,
                6.,
                time_label(time_div),
                horizontal_color,
                palette,
                lang,
            );
            let x_label = time_label(self.horizontal * time_div);
            knob(
                ui,
                match lang {
                    Language::Es => "Posición H",
                    Language::En => "H Position",
                },
                &mut self.horizontal,
                10.,
                x_label,
                horizontal_color,
                palette,
                lang,
            );
            knob(
                ui,
                match lang {
                    Language::Es => "Voltios/div",
                    Language::En => "Volts/div",
                },
                &mut self.voltage_scale,
                6.,
                format!("{volts_div:.3} V"),
                vertical_color,
                palette,
                lang,
            );
            let y_label = format!("{:.3} V", self.vertical * volts_div);
            knob(
                ui,
                match lang {
                    Language::Es => "Posición V",
                    Language::En => "V Position",
                },
                &mut self.vertical,
                8.,
                y_label,
                vertical_color,
                palette,
                lang,
            );
        });
        let span = default_span * 2f64.powf(self.time_scale);
        if !span.is_finite() || span <= 0. {
            ui.label(match lang {
                Language::Es => "Base de tiempo fuera de rango.",
                Language::En => "Timebase out of range.",
            });
            return;
        }
        let last = self.sweep.as_ref().or(self.displayed.as_ref());
        let changed = last.is_some_and(|s| s.circuit != *circuit);
        if self.live && changed {
            self.sweep = None;
            self.displayed = None;
            self.last_change = time;
        }
        // In live mode the right edge cannot advance beyond the simulation clock.
        if self.live {
            self.horizontal = self.horizontal.max(0.);
        }
        let center = *self.fixed_center.get_or_insert(default_span * 0.5);
        let (start, width) = if self.live {
            let end = (time - span * self.horizontal / 10.).max(self.last_change);
            let start = (end - span).max(self.last_change);
            (start, (end - start).max(f64::EPSILON))
        } else {
            (center - span * (0.5 + self.horizontal / 10.), span)
        };
        let last = self.sweep.as_ref().or(self.displayed.as_ref());
        let needs_sweep = last.is_none_or(|s| {
            if self.live {
                self.sweep.is_none()
                    && (start - s.start >= 0.032
                        || (s.span - width).abs() > 1e-12
                        || !was_live
                        || start < s.start)
            } else {
                (s.start - start).abs() > span * 1e-10 || (s.span - width).abs() > span * 1e-10
            }
        });
        if needs_sweep {
            // A held trace uses the captured circuit even when its time window changes.
            let source = if self.live {
                circuit
            } else {
                last.map_or(circuit, |s| &s.circuit)
            };
            self.sweep = Some(Sweep {
                circuit: source.clone(),
                probe,
                start,
                span: width,
                values: Vec::with_capacity(SAMPLES),
                error: None,
            });
        }
        if let Some(sweep) = self.sweep.as_mut() {
            sweep.acquire();
            if sweep.values.len() == SAMPLES || sweep.error.is_some() {
                self.displayed = self.sweep.take();
            }
        }
        if self.live || self.sweep.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        let Some(trace) = self.displayed.as_ref() else {
            ui.label(match lang {
                Language::Es => "Capturando señal…",
                Language::En => "Capturing signal…",
            });
            return;
        };
        if let Some(e) = &trace.error {
            ui.label(e);
            return;
        }
        if trace.values.is_empty() {
            return;
        }
        let min = trace.values.iter().copied().fold(f64::INFINITY, f64::min);
        let max = trace
            .values
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max);
        let auto = (max.abs().max(min.abs()) / 3.5).max(0.001);
        if self.volts_div.is_none() && trace.values.len() == SAMPLES {
            self.volts_div = Some(auto);
        }
        let volts_div = self.volts_div.unwrap_or(auto) * 2f64.powf(self.voltage_scale);
        let left = trace.start;
        let span = trace.span;
        ui.label(match lang {
            Language::Es => format!("Mín {min:.4} V    Máx {max:.4} V"),
            Language::En => format!("Min {min:.4} V    Max {max:.4} V"),
        });
        let (response, p) = ui.allocate_painter(
            Vec2::new(ui.available_width(), ui.available_height().max(80.)),
            Sense::hover(),
        );
        let r = response.rect.shrink(5.);
        let p = p.with_clip_rect(r);
        p.rect_filled(r, 3., palette.canvas_bg);
        p.rect_stroke(
            r,
            3.,
            Stroke::new(1.0_f32, palette.border),
            StrokeKind::Inside,
        );
        let y_at = |v: f64| {
            r.center().y
                - r.height() * ((v / volts_div + self.vertical) / 8.).clamp(-100., 100.) as f32
        };
        let x_at = |t: f64| r.left() + r.width() * ((t - left) / span) as f32;
        for i in 0..=10 {
            let x = r.left() + r.width() * i as f32 / 10.;
            p.line_segment(
                [Pos2::new(x, r.top()), Pos2::new(x, r.bottom())],
                Stroke::new(1.0_f32, palette.grid),
            );
        }
        for i in 0..=8 {
            let y = r.top() + r.height() * i as f32 / 8.;
            p.line_segment(
                [Pos2::new(r.left(), y), Pos2::new(r.right(), y)],
                Stroke::new(1.0_f32, palette.grid),
            );
        }
        let zero = y_at(0.);
        p.line_segment(
            [Pos2::new(r.left(), zero), Pos2::new(r.right(), zero)],
            Stroke::new(1.0_f32, palette.text_muted),
        );
        let points = trace
            .values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                Pos2::new(
                    x_at(trace.start + trace.span * i as f64 / (SAMPLES - 1) as f64),
                    y_at(*v),
                )
            })
            .collect();
        p.add(egui::Shape::line(
            points,
            Stroke::new(2.0_f32, vertical_color),
        ));
        if let Some(pos) = response.hover_pos().filter(|pos| r.contains(*pos)) {
            let t = left + span * f64::from((pos.x - r.left()) / r.width());
            if let Some((t, v)) = trace.sample(t) {
                let pt = Pos2::new(x_at(t), y_at(v));
                let stroke = Stroke::new(1.0_f32, palette.text_secondary);
                p.line_segment(
                    [Pos2::new(pt.x, r.top()), Pos2::new(pt.x, r.bottom())],
                    stroke,
                );
                p.line_segment(
                    [Pos2::new(r.left(), pt.y), Pos2::new(r.right(), pt.y)],
                    stroke,
                );
                p.circle_filled(pt, 3.5, palette.text_primary);
                let label = format!("t = {}    V = {v:.5} V", time_label(t));
                let galley =
                    p.layout_no_wrap(label, egui::FontId::monospace(13.), palette.text_primary);
                let x = if pos.x < r.center().x {
                    r.right() - galley.size().x - 8.
                } else {
                    r.left() + 8.
                };
                let label_pos = Pos2::new(x, r.top() + 6.);
                let box_rect = egui::Rect::from_min_size(label_pos, galley.size()).expand(3.);
                p.rect_filled(box_rect, 2., palette.surface_elevated);
                p.rect_stroke(
                    box_rect,
                    2.,
                    Stroke::new(1.0_f32, palette.border),
                    StrokeKind::Inside,
                );
                p.galley(label_pos, galley, palette.text_primary);
            }
        }
    }
}

pub fn divider_example() -> Circuit {
    use crate::model::{Point, Wire};
    let p = |x, y| Point { x, y };
    let mut circuit = Circuit::default();
    for (kind, pos, label) in [
        (AC_GENERATOR, p(0, 3), "CA"),
        ("Película metálica", p(-3, 0), "R1"),
        ("Película metálica", p(3, 0), "R2"),
        ("Osciloscopio", p(3, -3), "CH1"),
    ] {
        circuit.add(kind.into(), pos);
        circuit.components.last_mut().unwrap().label = label.into();
    }
    for (a, b, corners) in [
        (p(-1, 3), p(-4, 0), vec![p(-6, 3), p(-6, 0)]),
        (p(-2, 0), p(2, 0), vec![p(0, 0)]),
        (p(4, 0), p(1, 3), vec![p(6, 0), p(6, 3)]),
        (p(2, -3), p(0, 0), vec![p(0, -3)]),
        (p(4, -3), p(6, 0), vec![p(6, -3)]),
    ] {
        circuit.wires.push(Wire {
            a,
            b,
            corners,
            color: [46, 111, 216],
        });
    }
    circuit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AcSettings, Waveform};
    #[test]
    fn scope_measures_divider_for_all_waveforms() {
        let mut circuit = divider_example();
        for hz in [50., 125.] {
            for wave in [Waveform::Senoidal, Waveform::Cuadrada, Waveform::Triangular] {
                circuit.components[0].ac = Some(AcSettings { hz, waveform: wave });
                for (phase, expected) in [(0.25, 2.5), (0.75, -2.5), (1.25, 2.5)] {
                    let r = dc::measure_at(&circuit, phase / hz).unwrap();
                    assert!((r.volts[&4] - expected).abs() < 1e-9);
                }
                let expected = match wave {
                    Waveform::Senoidal => 2.5 / std::f64::consts::SQRT_2,
                    Waveform::Triangular => 1.25,
                    Waveform::Cuadrada => 2.5,
                };
                assert!(
                    (dc::measure_at(&circuit, 0.125 / hz).unwrap().volts[&4] - expected).abs()
                        < 1e-9
                );
            }
        }
        let mut sweep = Sweep {
            circuit: circuit.clone(),
            probe: 4,
            span: 0.016,
            start: 0.,
            values: vec![],
            error: None,
        };
        while sweep.values.len() < SAMPLES && sweep.error.is_none() {
            sweep.acquire();
        }
        assert_eq!(sweep.values.len(), SAMPLES);
        circuit.wires.pop();
        assert!(
            dc::measure_at(&circuit, 0.)
                .unwrap()
                .meter_errors
                .contains_key(&4)
        );
    }
    #[test]
    fn panel_advances_live_holds_capture_and_reads_cursor() {
        let ctx = egui::Context::default();
        let circuit = divider_example();
        let mut scope = Scope::default();
        let palette = crate::theme::ThemeId::DarkModern.palette();
        let frame = |scope: &mut Scope, time: f64| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(760., 490.))),
                    events: vec![egui::Event::PointerMoved(Pos2::new(380., 335.))],
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        scope.panel(ui, Some(&circuit), time, Language::Es, &palette)
                    });
                },
            )
        };
        let capture = |scope: &mut Scope, time: f64| {
            for _ in 0..100 {
                frame(scope, time);
                if scope.displayed.is_some() && scope.sweep.is_none() {
                    return;
                }
            }
            panic!("barrido incompleto");
        };
        capture(&mut scope, 0.);
        scope.live = true;
        capture(&mut scope, 1.);
        let before = scope.displayed.as_ref().unwrap().start;
        capture(&mut scope, 1.105);
        let trace = scope.displayed.as_ref().unwrap();
        assert!(trace.start > before);
        assert!((trace.start + trace.span - 1.105).abs() < 1e-9);
        let volts = trace.values.clone();
        scope.live = false;
        scope.hold();
        frame(&mut scope, 2.);
        assert_eq!(scope.displayed.as_ref().unwrap().values, volts);

        scope.horizontal = 1.;
        scope.vertical = -1.;
        scope.time_scale = -1.;
        capture(&mut scope, 3.);
        let output = frame(&mut scope, 3.);
        let centers: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|item| match &item.shape {
                egui::Shape::Circle(circle) if circle.radius == 16. => Some(circle.center),
                _ => None,
            })
            .collect();
        assert_eq!(centers.len(), 4);
        for pair in centers.windows(2) {
            assert_eq!(pair[0].y, pair[1].y);
            assert!((46.0..=80.0).contains(&(pair[1].x - pair[0].x)));
        }
        assert!(output.shapes.iter().any(
            |item| matches!(&item.shape,egui::Shape::Text(t) if t.galley.text().starts_with("t = "))
        ));
        let held = scope.displayed.as_ref().unwrap();
        assert!((held.span - 1. / 60.).abs() < 1e-10);
        assert!(held.sample(held.start).is_some());
        assert!(held.sample(held.start + held.span).is_some());
        let (t, v) = held.sample(held.start + held.span / 2.).unwrap();
        assert!((v - dc::measure_at(&circuit, t).unwrap().volts[&4]).abs() < 1e-9);
        assert!(held.sample(held.start - held.span).is_none());
        let center = scope.fixed_center.unwrap();
        for horizontal in [-7., 7.] {
            scope.horizontal = horizontal;
            scope.time_scale = 2.;
            capture(&mut scope, 4.);
            let trace = scope.displayed.as_ref().unwrap();
            let span = 8. / 60.;
            let left = center - span * (0.5 + horizontal / 10.);
            assert!((trace.start - left).abs() < 1e-10);
            assert!((trace.span - span).abs() < 1e-10);
            for i in [0, SAMPLES - 1] {
                let t = left + span * i as f64 / (SAMPLES - 1) as f64;
                assert!(
                    (trace.values[i] - dc::measure_at(&circuit, t).unwrap().volts[&4]).abs() < 1e-9
                );
            }
        }
    }
}
