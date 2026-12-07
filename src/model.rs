use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

pub const AC_GENERATOR: &str = "Generador de corriente alterna (CA)";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Waveform {
    #[default]
    Senoidal,
    Cuadrada,
    Triangular,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AcSettings {
    pub hz: f64,
    pub waveform: Waveform,
}
impl Default for AcSettings {
    fn default() -> Self {
        Self {
            hz: 60.,
            waveform: Waveform::Senoidal,
        }
    }
}
impl AcSettings {
    pub fn voltage(self, peak: f64, time: f64) -> Result<f64, String> {
        if !self.hz.is_finite() || self.hz <= 0. || !peak.is_finite() || peak < 0. {
            return Err("Revisa la amplitud y la frecuencia del generador de CA".into());
        }
        let phase = (time * self.hz).rem_euclid(1.);
        let unit = match self.waveform {
            Waveform::Senoidal => (std::f64::consts::TAU * phase).sin(),
            Waveform::Cuadrada => {
                if phase < 0.5 {
                    1.
                } else {
                    -1.
                }
            }
            Waveform::Triangular => 1. - 4. * ((phase + 0.25).fract() - 0.5).abs(),
        };
        let volts = unit * peak;
        if volts.is_finite() {
            Ok(volts)
        } else {
            Err("Señal de CA fuera de rango".into())
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub id: u64,
    pub kind: String,
    pub label: String,
    pub pos: Point,
    #[serde(default)]
    pub rotation: u16,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub schematic_pins: bool,
    pub value: f64,
    pub enabled: bool,
    #[serde(default = "default_led_color")]
    pub led_color: [u8; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ac: Option<AcSettings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chip: Option<crate::logic::ChipPart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control_ohms: Option<f64>,
}

fn default_led_color() -> [u8; 3] {
    [255, 80, 48]
}

impl Component {
    pub fn pins(&self) -> (Point, Point) {
        if let Some(chip) = &self.chip {
            let out = self.grid_pin((2, 0));
            let input = if chip.inputs.is_empty() {
                out
            } else {
                self.grid_pin((-2, -(chip.inputs.len() as i32 / 2)))
            };
            return (input, out);
        }
        let layout = self
            .schematic_pins
            .then(|| crate::parts::symbol_pin_layout(&self.kind))
            .flatten();
        let (a, b) = layout.map_or(((-1, 0), (1, 0)), |pins| (pins[0], pins[1]));
        (self.grid_pin(a), self.grid_pin(b))
    }

    pub fn grid_pin(&self, (x, y): (i32, i32)) -> Point {
        let (x, y) = match self.rotation % 360 {
            90 => (-y, x),
            180 => (-x, -y),
            270 => (y, -x),
            _ => (x, y),
        };
        Point {
            x: self.pos.x + x,
            y: self.pos.y + y,
        }
    }

    pub fn rotate_clockwise(&mut self) {
        self.rotation = (self.rotation + 90) % 360;
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wire {
    pub a: Point,
    pub b: Point,
    #[serde(default)]
    pub corners: Vec<Point>,
    pub color: [u8; 3],
}

impl Wire {
    pub fn path(&self) -> Vec<Point> {
        let mut path = Vec::with_capacity(self.corners.len() + 2);
        path.push(self.a);
        path.extend(self.corners.iter().copied());
        path.push(self.b);
        path
    }

    /// Store a tap as a vertex so both circuit solvers, JSON and undo share it.
    fn insert_tap(&mut self, point: Point) -> bool {
        let path = self.path();
        if path.contains(&point) {
            return true;
        }
        if let Some(index) = path.windows(2).position(|s| on_segment(point, s[0], s[1])) {
            self.corners.insert(index, point);
            return true;
        }
        false
    }

    pub fn keep_orthogonal(&mut self) {
        let old_path = self.path();
        let Some(&start) = old_path.first() else {
            return;
        };
        let mut path = vec![start];
        for &point in old_path.iter().skip(1) {
            let last = *path.last().unwrap_or(&start);
            path.extend(orthogonal_corners(last, point));
            if path.last().copied() != Some(point) {
                path.push(point);
            }
        }
        if path.len() == 1 {
            self.a = start;
            self.b = start;
            self.corners.clear();
            return;
        }
        self.a = path[0];
        self.b = *path.last().unwrap_or(&self.a);
        self.corners = path[1..path.len() - 1].to_vec();
    }

    pub fn translate(&mut self, dx: i32, dy: i32) {
        for point in std::iter::once(&mut self.a)
            .chain(self.corners.iter_mut())
            .chain(std::iter::once(&mut self.b))
        {
            point.x += dx;
            point.y += dy;
        }
    }
}

pub fn on_segment(p: Point, a: Point, b: Point) -> bool {
    (a.x == b.x && p.x == a.x && (a.y.min(b.y)..=a.y.max(b.y)).contains(&p.y))
        || (a.y == b.y && p.y == a.y && (a.x.min(b.x)..=a.x.max(b.x)).contains(&p.x))
}

pub fn orthogonal_corners(from: Point, to: Point) -> Vec<Point> {
    if from.x != to.x && from.y != to.y {
        vec![Point { x: to.x, y: from.y }]
    } else {
        Vec::new()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Circuit {
    pub components: Vec<Component>,
    pub wires: Vec<Wire>,
    pub next_id: u64,
}

impl Circuit {
    pub fn tap_wire(&mut self, point: Point, exclude: Option<usize>) {
        // At a plain crossing, target the topmost visible wire.
        for (i, wire) in self.wires.iter_mut().enumerate().rev() {
            if Some(i) != exclude && wire.insert_tap(point) {
                break;
            }
        }
    }

    pub fn place_catalog(
        &mut self,
        kind: String,
        pos: Point,
        chip: Option<&crate::logic::ChipPart>,
    ) {
        self.place(
            if chip.is_some() {
                "Chip lógico".into()
            } else {
                kind
            },
            pos,
        );
        if let Some(chip) = chip {
            let part = self.components.last_mut().unwrap();
            part.label = format!("{} {}", chip.name, part.id);
            part.chip = Some(chip.clone());
        }
    }

    pub fn place(&mut self, kind: String, pos: Point) {
        let ammeter = kind == "Amperímetro";
        self.add(kind, pos);
        if !ammeter {
            return;
        }
        // Never remove an existing terminal or junction beneath the instrument.
        if self.components[..self.components.len() - 1]
            .iter()
            .any(|c| c.terminals().contains(&pos))
            || self.wires.iter().any(|w| w.path().contains(&pos))
        {
            return;
        }
        let mut target = None;
        for (index, wire) in self.wires.iter().enumerate() {
            let path = wire.path();
            for (segment, pair) in path.windows(2).enumerate() {
                if on_segment(pos, pair[0], pair[1]) {
                    if target.is_some() {
                        return;
                    }
                    target = Some((index, segment, pair[0].x == pair[1].x));
                }
            }
        }
        let Some((index, segment, vertical)) = target else {
            return;
        };
        let meter = self.components.last_mut().unwrap();
        if vertical {
            meter.rotate_clockwise();
        }
        let (mut first, mut last) = meter.pins();
        let wire = &self.wires[index];
        let path = wire.path();
        if path[segment].x > path[segment + 1].x || path[segment].y > path[segment + 1].y {
            std::mem::swap(&mut first, &mut last);
        }
        let color = wire.color;
        let mut before = path[..=segment].to_vec();
        if before.last() != Some(&first) {
            before.push(first);
        }
        let mut after = path[segment + 1..].to_vec();
        if after.first() != Some(&last) {
            after.insert(0, last);
        }
        self.wires.remove(index);
        for points in [before, after] {
            if points.len() >= 2 {
                self.wires.push(Wire {
                    a: points[0],
                    b: *points.last().unwrap(),
                    corners: points[1..points.len() - 1].to_vec(),
                    color,
                });
            }
        }
    }

    pub fn add(&mut self, kind: String, pos: Point) {
        self.next_id += 1;
        let ac = (kind == AC_GENERATOR).then(AcSettings::default);
        let value = if ac.is_some() {
            5.
        } else if kind.to_lowercase().contains("batería") {
            9.0
        } else if kind.starts_with("Relevador") {
            5.0
        } else if kind.starts_with("Terminal") && !kind.contains("tierra") {
            5.0
        } else if is_resistor(&kind) {
            1000.0
        } else {
            1.0
        };
        let lower = kind.to_lowercase();
        let enabled = !(lower.contains("interruptor") || lower.contains("pulsador"));
        let label = format!("{} {}", short_name(&kind), self.next_id);
        let schematic_pins = crate::parts::symbol_pin_layout(&kind).is_some();
        self.components.push(Component {
            id: self.next_id,
            kind,
            label,
            pos,
            rotation: 0,
            schematic_pins,
            value,
            enabled,
            chip: None,
            control_ohms: None,
            led_color: default_led_color(),
            ac,
        });
    }
}

pub fn short_name(kind: &str) -> &str {
    let lower = kind.to_lowercase();
    if lower.contains("batería") {
        "BAT"
    } else if is_resistor(kind) {
        "R"
    } else if lower.contains("interruptor") || lower.contains("pulsador") {
        "SW"
    } else if lower.contains("led") {
        "LED"
    } else {
        "CMP"
    }
}

pub fn is_resistor(kind: &str) -> bool {
    let name = kind.to_lowercase();
    name.contains("resistencia")
        || name.contains("resistor")
        || matches!(
            name.as_str(),
            "película de carbón"
                | "película metálica"
                | "bobinada"
                | "montaje superficial (smd)"
                | "reóstato"
        )
}
