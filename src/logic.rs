use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

const GATES: [&str; 8] = [
    "AND",
    "OR",
    "NOT",
    "NAND",
    "NOR",
    "XOR",
    "XNOR",
    "Relevador",
];
const MAX_TABLE_INPUTS: usize = 12;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Signal {
    Input(usize),
    Gate(usize),
    Low,
    High,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChipPart {
    pub name: String,
    pub inputs: Vec<String>,
    pub values: Vec<bool>,
}
impl ChipPart {
    pub fn catalog_name(&self) -> String {
        format!("Chip · {}", self.name)
    }
    pub fn evaluate(&self, pins: impl Iterator<Item = bool>) -> Option<bool> {
        if self.inputs.len() > MAX_TABLE_INPUTS || self.values.len() != 1usize << self.inputs.len()
        {
            return None;
        }
        self.values
            .get(pins.fold(0, |i, v| 2 * i + usize::from(v)))
            .copied()
    }
}

pub fn gate_name(kind: &str) -> Option<&str> {
    let name = kind.strip_suffix(" (inversor)").unwrap_or(kind);
    GATES[..7].contains(&name).then_some(name)
}
pub fn gate_value(kind: &str, mut pins: impl Iterator<Item = bool>) -> bool {
    match kind {
        "NOT" => !pins.next().unwrap_or(false),
        "AND" => pins.all(|v| v),
        "NAND" => !pins.all(|v| v),
        "OR" => pins.any(|v| v),
        "NOR" => !pins.any(|v| v),
        "XOR" | "XNOR" => pins.fold(kind == "XNOR", |a, b| a ^ b),
        "Relevador" => {
            let coil = pins.next().unwrap_or(false);
            let nc = pins.next().unwrap_or(false);
            let no = pins.next().unwrap_or(false);
            if coil { no } else { nc }
        }
        _ => false,
    }
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
enum Part {
    Gate(String),
    Chip(ChipPart),
}
impl Part {
    fn name(&self) -> &str {
        match self {
            Self::Gate(s) => s,
            Self::Chip(c) => &c.name,
        }
    }
    fn arity(&self) -> usize {
        match self {
            Self::Gate(s) if s == "NOT" => 1,
            Self::Gate(s) if s == "Relevador" => 3,
            Self::Gate(_) => 2,
            Self::Chip(c) => c.inputs.len(),
        }
    }
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Route {
    color: [u8; 3],
    bends: Vec<[i32; 2]>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Node {
    #[serde(default)]
    turns: u8,
    #[serde(default)]
    routes: std::collections::BTreeMap<usize, Route>,
    #[serde(default)]
    position: Option<[i32; 2]>,
    part: Part,
    pins: Vec<Signal>,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Network {
    channels: Vec<String>,
    nodes: Vec<Node>,
    output: Signal,
}
impl Default for Network {
    fn default() -> Self {
        Self {
            channels: vec!["A".into(), "B".into(), "C".into()],
            nodes: vec![],
            output: Signal::Low,
        }
    }
}
impl Signal {
    fn value(self, inputs: &[bool], gates: &[bool]) -> bool {
        match self {
            Self::Low => false,
            Self::High => true,
            Self::Input(i) => inputs[i],
            Self::Gate(i) => gates[i],
        }
    }
}
impl Network {
    fn validate(&self) -> Result<(), String> {
        let mut names = std::collections::HashSet::new();
        if self
            .channels
            .iter()
            .any(|n| n.trim().is_empty() || !names.insert(n.trim()))
        {
            return Err("Cada canal necesita un nombre único.".into());
        }
        let valid = |s: Signal, bound: usize| match s {
            Signal::Input(i) => i < self.channels.len(),
            Signal::Gate(i) => i < bound,
            _ => true,
        };
        for (i, n) in self.nodes.iter().enumerate() {
            let valid_part = match &n.part {
                Part::Gate(s) => GATES.contains(&s.as_str()),
                Part::Chip(c) => {
                    c.inputs.len() <= MAX_TABLE_INPUTS && c.values.len() == 1 << c.inputs.len()
                }
            };
            if n.routes.keys().any(|j| *j >= n.pins.len()) {
                return Err("Ruta con pin inválido".into());
            }
            if !valid_part
                || (if matches!(&n.part,Part::Gate(k) if k!="NOT" && k!="Relevador") {
                    n.pins.len() < 2
                } else {
                    n.pins.len() != n.part.arity()
                })
                || !n.pins.iter().all(|s| valid(*s, i))
            {
                return Err("La pieza contiene una conexión inválida.".into());
            }
        }
        if !valid(self.output, self.nodes.len()) {
            return Err("Selecciona una salida válida.".into());
        }
        Ok(())
    }
    fn table(&self) -> Result<Vec<bool>, String> {
        self.validate()?;
        if self.channels.len() > MAX_TABLE_INPUTS {
            return Err("La tabla admite hasta 12 canales (4096 filas).".into());
        }
        Ok((0..1usize << self.channels.len())
            .map(|row| {
                let inputs = (0..self.channels.len())
                    .map(|i| row & (1 << (self.channels.len() - 1 - i)) != 0)
                    .collect::<Vec<_>>();
                let gates = self.evaluate(&inputs);
                self.output.value(&inputs, &gates)
            })
            .collect())
    }
    fn evaluate(&self, inputs: &[bool]) -> Vec<bool> {
        let mut gates = Vec::with_capacity(self.nodes.len());
        for n in &self.nodes {
            let pins = n.pins.iter().map(|s| s.value(inputs, &gates));
            let v = match &n.part {
                Part::Chip(c) => c.evaluate(pins).unwrap_or(false),
                Part::Gate(k) => gate_value(k, pins),
            };
            gates.push(v);
        }
        gates
    }
    fn gate(&mut self, kind: &str, pins: Vec<Signal>) -> Signal {
        self.nodes.push(Node {
            turns: 0,
            routes: Default::default(),
            position: None,
            part: Part::Gate(kind.into()),
            pins,
        });
        Signal::Gate(self.nodes.len() - 1)
    }
    fn alu() -> Self {
        let mut net = Self {
            channels: ["A", "B", "Entrada C", "S1", "S0", "Bandera"]
                .map(String::from)
                .to_vec(),
            ..Self::default()
        };
        let [a, b, c, s1, s0, flag] = std::array::from_fn(Signal::Input);
        let mut gate = |x, y, name, pins| {
            let signal = net.gate(name, pins);
            net.nodes.last_mut().unwrap().position = Some([x, y]);
            signal
        };
        let and = gate(10, 0, "AND", vec![a, b]);
        let or = gate(10, 4, "OR", vec![a, b]);
        let xor = gate(10, 8, "XOR", vec![a, b]);
        let not_s0 = gate(10, 12, "NOT", vec![s0]);
        let sum = gate(20, 8, "XOR", vec![xor, c]);
        // A full adder carries on a majority of A,B,C. A subtractor borrows
        // on a majority of !A,B,C. S0 chooses which A feeds that majority.
        let ax = gate(20, 13, "XOR", vec![a, s0]);
        let bc = gate(20, 18, "AND", vec![b, c]);
        let b_or_c = gate(20, 22, "OR", vec![b, c]);
        let partial = gate(30, 17, "AND", vec![ax, b_or_c]);
        let carry = gate(40, 19, "OR", vec![bc, partial]);
        let and_result = gate(30, 0, "AND", vec![and, not_s0]);
        let or_result = gate(30, 4, "AND", vec![or, s0]);
        let logical = gate(40, 2, "OR", vec![and_result, or_result]);
        let not_s1 = gate(40, 6, "NOT", vec![s1]);
        let logic_enabled = gate(50, 3, "AND", vec![logical, not_s1]);
        let arithmetic = gate(50, 9, "AND", vec![sum, s1]);
        let result = gate(60, 6, "OR", vec![logic_enabled, arithmetic]);
        let not_flag = gate(60, 11, "NOT", vec![flag]);
        let normal = gate(70, 7, "AND", vec![result, not_flag]);
        let status = gate(70, 16, "AND", vec![carry, s1, flag]);
        net.output = gate(80, 11, "OR", vec![normal, status]);
        net
    }
    fn synthesize(&mut self, rows: &[bool]) {
        self.nodes.clear();
        self.output = Signal::Low;
        if rows.iter().all(|v| *v) {
            self.output = Signal::High;
            return;
        }
        let mut inverted = vec![None; self.channels.len()];
        for (r, _) in rows.iter().enumerate().filter(|(_, v)| **v) {
            let mut term = None;
            for (i, inv) in inverted.iter_mut().enumerate() {
                let input = Signal::Input(i);
                let literal = if r & (1 << (self.channels.len() - 1 - i)) != 0 {
                    input
                } else {
                    *inv.get_or_insert_with(|| self.gate("NOT", vec![input]))
                };
                term = Some(match term {
                    None => literal,
                    Some(t) => self.gate("AND", vec![t, literal]),
                });
            }
            if let Some(t) = term {
                self.output = match self.output {
                    Signal::Low => t,
                    prev => self.gate("OR", vec![prev, t]),
                };
            }
        }
    }
}
#[derive(Serialize, Deserialize)]
struct ChipDefinition {
    name: String,
    circuit: Network,
}
impl ChipDefinition {
    fn compact(&self) -> Result<ChipPart, String> {
        Ok(ChipPart {
            name: self.name.clone(),
            inputs: self.circuit.channels.clone(),
            values: self.circuit.table()?,
        })
    }
}
#[derive(Default)]
pub struct Editor {
    table_tab: bool,
    selected: std::collections::BTreeSet<usize>,
    clipboard: Vec<Node>,
    history: Vec<Network>,
    editing_drag: bool,
    group_start: Vec<(usize, [i32; 2])>,
    sim: Option<(Network, Vec<bool>)>,
    sim_tab: bool,
    spacing: f32,
    grid: u8,
    color: usize,
    bends: Vec<[i32; 2]>,
    placing: Option<Part>,
    palette: Vec<Part>,
    source: Option<Signal>,
    pan: egui::Vec2,
    hand: bool,
    zoom_steps: f32,
    undoing: bool,
    export_png: Option<PathBuf>,
    capture: Option<(PathBuf, egui::Rect, f32)>,
    net: Network,
    table: Option<Vec<bool>>,
    chips: Vec<ChipPart>,
    chip_name: String,
    loaded: bool,
    message: String,
}
fn catalog() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|v| PathBuf::from(v).join(".local/share")))
        .ok_or("Carpeta de usuario desconocida")?;
    Ok(base.join("circuitlab/chips"))
}
fn signal_label(s: Signal, channels: &[String]) -> String {
    match s {
        Signal::Input(i) => channels[i].clone(),
        Signal::Gate(i) => format!("G{}", i + 1),
        Signal::Low => "0".into(),
        Signal::High => "1".into(),
    }
}
fn choose(ui: &mut egui::Ui, s: &mut Signal, channels: &[String], count: usize) -> bool {
    let old = *s;
    egui::ComboBox::from_id_salt(ui.next_auto_id())
        .selected_text(signal_label(*s, channels))
        .show_ui(ui, |ui| {
            for src in [Signal::Low, Signal::High]
                .into_iter()
                .chain((0..channels.len()).map(Signal::Input))
                .chain((0..count).map(Signal::Gate))
            {
                ui.selectable_value(s, src, signal_label(src, channels));
            }
        });
    old != *s
}
impl Editor {
    pub fn library(&mut self) -> &[ChipPart] {
        if !self.loaded {
            self.loaded = true;
            if let Err(e) = self.load_catalog() {
                self.message = e;
            }
        }
        &self.chips
    }
    pub fn chip(&self, kind: &str) -> Option<&ChipPart> {
        let name = kind.strip_prefix("Chip · ")?;
        self.chips.iter().find(|c| c.name == name)
    }
    fn load_catalog(&mut self) -> Result<(), String> {
        let dir = catalog()?;
        if !dir.exists() {
            return Ok(());
        }
        for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let def: ChipDefinition =
                serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            self.chips.push(def.compact()?);
        }
        Ok(())
    }
    fn create_chip(&mut self) -> Result<(), String> {
        let name = self.chip_name.trim();
        if name.is_empty()
            || !name
                .chars()
                .all(|c| c.is_alphanumeric() || " -_".contains(c))
        {
            return Err(
                "Usa letras, números, espacios, guiones o guiones bajos para el nombre.".into(),
            );
        }
        let def = ChipDefinition {
            name: name.into(),
            circuit: self.net.clone(),
        };
        let chip = def.compact()?;
        let dir = catalog()?;
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let data = serde_json::to_vec_pretty(&def).map_err(|e| e.to_string())?;
        let path = dir.join(format!("{name}.json"));
        if path.exists() {
            return Err("Ya existe un chip con ese nombre.".into());
        }
        fs::write(path, data).map_err(|e| e.to_string())?;
        self.chips.push(chip);
        Ok(())
    }
    fn insert(&mut self, part: Part, pos: [i32; 2]) {
        let pins = (0..part.arity())
            .map(|i| {
                if i < self.net.channels.len() {
                    Signal::Input(i)
                } else {
                    Signal::Low
                }
            })
            .collect();
        self.net.nodes.push(Node {
            part,
            pins,
            turns: 0,
            routes: Default::default(),
            position: Some(pos),
        });
        self.net.output = Signal::Gate(self.net.nodes.len() - 1);
        self.table = None;
    }
    fn edit(&mut self, action: &str) {
        if action == "Deshacer" {
            if let Some(net) = self.history.pop() {
                self.undoing = true;
                self.net = net;
                self.selected.clear();
            }
        } else if action == "Pegar" {
            let base = self.net.nodes.len();
            self.selected.clear();
            for mut node in self.clipboard.clone() {
                for pin in &mut node.pins {
                    match pin {
                        Signal::Gate(i) => *i += base,
                        Signal::Input(i) if *i >= self.net.channels.len() => *pin = Signal::Low,
                        _ => {}
                    }
                }
                self.selected.insert(self.net.nodes.len());
                self.net.nodes.push(node);
            }
        } else {
            let mut indexes = vec![None; self.net.nodes.len()];
            if matches!(action, "Cortar" | "Copiar") {
                self.clipboard.clear();
                for &i in &self.selected {
                    let mut node = self.net.nodes[i].clone();
                    indexes[i] = Some(self.clipboard.len());
                    for pin in &mut node.pins {
                        if let Signal::Gate(g) = *pin {
                            *pin = indexes[g].map_or(Signal::Low, Signal::Gate)
                        }
                    }
                    let [x, y] = layout(i, &node);
                    node.position = Some([x + 2, y + 2]);
                    for route in node.routes.values_mut() {
                        for b in &mut route.bends {
                            b[0] += 2;
                            b[1] += 2
                        }
                    }
                    self.clipboard.push(node);
                }
                if action == "Copiar" {
                    return;
                }
            }
            if matches!(action, "Cortar" | "Eliminar") {
                indexes.fill(None);
                let mut kept = Vec::new();
                for (i, mut node) in self.net.nodes.drain(..).enumerate() {
                    if self.selected.contains(&i) {
                        continue;
                    }
                    indexes[i] = Some(kept.len());
                    for s in &mut node.pins {
                        if let Signal::Gate(g) = *s {
                            *s = indexes[g].map_or(Signal::Low, Signal::Gate)
                        }
                    }
                    kept.push(node);
                }
                self.net.nodes = kept;
                if let Signal::Gate(g) = self.net.output {
                    self.net.output = indexes[g].map_or(Signal::Low, Signal::Gate)
                }
                self.selected.clear();
            } else if action == "Rotar" {
                for &i in &self.selected {
                    self.net.nodes[i].turns = (self.net.nodes[i].turns + 1) % 4
                }
            }
        }
        self.table = None;
        self.source = None;
        self.bends.clear();
    }
    fn canvas(&mut self, ui: &mut egui::Ui) {
        use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, pos2, vec2};
        let (area, background) =
            ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if let Some(path) = self.export_png.take() {
            self.capture = Some((path, area, ui.ctx().pixels_per_point()));
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let p = ui.painter_at(area);
        let base = area.min + vec2(48., 48.);
        let mut scale = 2f32.powf(self.zoom_steps);
        if let Some(pos) = ui
            .ctx()
            .pointer_hover_pos()
            .filter(|pos| area.contains(*pos))
        {
            let scroll = ui.input(|i| i.raw_scroll_delta.y);
            let old = scale;
            self.zoom_steps = (self.zoom_steps + scroll / 480.).clamp(-1., 1.5);
            scale = 2f32.powf(self.zoom_steps);
            self.pan += (pos - base - self.pan) * (1. - scale / old);
        }
        super::pan_canvas(ui, &background, self.hand, &mut self.pan);
        let origin = base + self.pan;
        let step = self.spacing * scale;
        let at = |x: f32, y: f32| origin + vec2(x, y) * step;
        let grid = Stroke::new(0.6_f32, Color32::from_gray(55));
        let mut x = area.left() + (origin.x - area.left()).rem_euclid(step);
        while self.grid != 2 && x < area.right() {
            if self.grid == 1 {
                let mut y = area.top() + (origin.y - area.top()).rem_euclid(step);
                while y < area.bottom() {
                    p.circle_filled(pos2(x, y), 1., grid.color);
                    y += step;
                }
                x += step;
                continue;
            }
            p.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], grid);
            x += step;
        }
        let mut y = area.top() + (origin.y - area.top()).rem_euclid(step);
        while self.grid == 0 && y < area.bottom() {
            p.line_segment([pos2(area.left(), y), pos2(area.right(), y)], grid);
            y += step;
        }
        let layout = |i: usize, n: &Node| {
            n.position
                .unwrap_or([9 + (i % 3) as i32 * 9, 3 + (i / 3) as i32 * 15])
        };
        let positions: Vec<_> = self
            .net
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| layout(i, n))
            .collect();
        let turns: Vec<_> = self.net.nodes.iter().map(|n| n.turns).collect();
        let count = self.net.channels.len();
        let source_pos = |s: Signal| match s {
            Signal::Gate(i) => {
                at(positions[i][0] as f32, positions[i][1] as f32) + rotate(3., 0., turns[i]) * step
            }
            Signal::Input(i) => at(2., i as f32 * 2.),
            Signal::Low => at(2., count as f32 * 2.),
            Signal::High => at(2., (count + 1) as f32 * 2.),
        };
        let wire = |a: egui::Pos2, b: egui::Pos2, color: Color32| {
            let mid = (a.x + b.x) * 0.5;
            p.add(egui::Shape::line(
                vec![a, pos2(mid, a.y), pos2(mid, b.y), b],
                Stroke::new(2. * scale, color),
            ));
        };
        let pin_pos = |i: usize, j: usize, n: usize| {
            at(positions[i][0] as f32, positions[i][1] as f32)
                + rotate(-3., j as f32 - (n as f32 - 1.) * 0.5, turns[i]) * step
        };
        let simulation = self
            .sim
            .as_ref()
            .filter(|_| self.sim_tab)
            .map(|(_, inputs)| (inputs.clone(), self.net.evaluate(inputs)));
        let mut bend_edit = None;
        let mut recolor = None;
        let mut disconnect = None;
        for (i, node) in self.net.nodes.iter().enumerate() {
            for (j, s) in node.pins.iter().enumerate() {
                let mut prev = source_pos(*s);
                let route = node.routes.get(&j);
                let color = if let Some((inputs, gates)) = &simulation {
                    if s.value(inputs, gates) {
                        super::GREEN
                    } else {
                        Color32::GRAY
                    }
                } else {
                    route.map_or(super::BLUE, |r| {
                        Color32::from_rgb(r.color[0], r.color[1], r.color[2])
                    })
                };
                let bends = route.map(|r| r.bends.as_slice()).unwrap_or_default();
                for (k, pos) in bends
                    .iter()
                    .map(|&[x, y]| at(x as f32, y as f32))
                    .chain(std::iter::once(pin_pos(i, j, node.pins.len())))
                    .enumerate()
                {
                    wire(prev, pos, color);
                    if !self.sim_tab && self.source.is_none() {
                        let mid = (prev.x + pos.x) * 0.5;
                        for (leg, pair) in [prev, pos2(mid, prev.y), pos2(mid, pos.y), pos]
                            .windows(2)
                            .enumerate()
                        {
                            if pair[0] == pair[1] {
                                continue;
                            }
                            let r = ui.interact(
                                Rect::from_two_pos(pair[0], pair[1]).expand(3.),
                                ui.id().with(("wire", i, j, k, leg)),
                                Sense::click(),
                            );
                            r.context_menu(|ui| {
                                for (name, c) in [
                                    ("Azul", [46, 111, 216]),
                                    ("Naranja", [242, 107, 29]),
                                    ("Verde", [46, 163, 111]),
                                ] {
                                    if ui.button(name).clicked() {
                                        recolor = Some((i, j, c));
                                        ui.close();
                                    }
                                }
                                if ui.button("Añadir esquina").clicked() {
                                    let pt = pair[0].lerp(pair[1], 0.5);
                                    bend_edit = Some((i, j, k, pt, true));
                                    ui.close();
                                }
                                if ui.button("Restablecer pin a 0").clicked() {
                                    disconnect = Some((i, j));
                                    ui.close();
                                }
                            });
                        }
                        if k < bends.len() {
                            p.circle_filled(pos, 3. * scale, color);
                            let r = ui.interact(
                                Rect::from_center_size(pos, vec2(12., 12.) * scale),
                                ui.id().with(("bend", i, j, k)),
                                Sense::drag(),
                            );
                            if r.dragged() {
                                if let Some(pt) = r.interact_pointer_pos() {
                                    bend_edit = Some((i, j, k, pt, false));
                                }
                            }
                        }
                    }
                    prev = pos;
                }
            }
        }
        if let Some((i, j, k, pt, insert)) = bend_edit {
            let route = self.net.nodes[i].routes.entry(j).or_insert(Route {
                color: [46, 111, 216],
                bends: Vec::new(),
            });
            let cell = [
                ((pt.x - origin.x) / step).round() as i32,
                ((pt.y - origin.y) / step).round() as i32,
            ];
            if insert {
                route.bends.insert(k, cell);
            } else {
                route.bends[k] = cell;
            }
        }
        if let Some((i, j, color)) = recolor {
            self.net.nodes[i]
                .routes
                .entry(j)
                .or_insert(Route {
                    color,
                    bends: Vec::new(),
                })
                .color = color;
        }
        if let Some((i, j)) = disconnect {
            self.net.nodes[i].pins[j] = Signal::Low;
            self.net.nodes[i].routes.remove(&j);
            self.table = None;
        }
        let hit = |pos| Rect::from_center_size(pos, vec2(16., 16.) * scale);
        for (i, s) in (0..count)
            .map(Signal::Input)
            .chain([Signal::Low, Signal::High])
            .enumerate()
        {
            let pos = source_pos(s);
            p.text(
                pos - vec2(10., 0.),
                Align2::RIGHT_CENTER,
                signal_label(s, &self.net.channels),
                FontId::proportional(14. * scale),
                Color32::WHITE,
            );
            p.circle_filled(pos, 5. * scale, super::GREEN);
            if !self.sim_tab
                && ui
                    .interact(hit(pos), ui.id().with(("channel", i)), Sense::click())
                    .clicked()
            {
                self.bends.clear();
                self.source = Some(s);
                self.placing = None;
            }
        }
        let mut movement = None;
        let mut action = None;
        for (i, node) in self.net.nodes.iter_mut().enumerate() {
            let [x, y] = positions[i];
            let center = at(x as f32, y as f32);
            let rect = Rect::from_center_size(
                center,
                rotate(6., (node.pins.len() as f32 + 0.5).max(2.), node.turns).abs() * step,
            );
            let color = if simulation.as_ref().is_some_and(|(_, g)| g[i]) {
                super::GREEN
            } else {
                Color32::LIGHT_GRAY
            };
            match &node.part {
                Part::Gate(g) if g == "Relevador" => {
                    let pt = |x, y| center + rotate(x, y, node.turns) * step;
                    let line = |a: (f32, f32), b: (f32, f32)| {
                        p.line_segment(
                            [pt(a.0, a.1), pt(b.0, b.1)],
                            Stroke::new(2. * scale, color),
                        );
                    };
                    line((-3., -1.), (-1.5, -1.));
                    p.rect_stroke(
                        Rect::from_two_pos(pt(-1.5, -1.3), pt(-0.75, -0.7)),
                        1.,
                        Stroke::new(1.5 * scale, color),
                        egui::StrokeKind::Inside,
                    );
                    for y in [0., 1.] {
                        line((-3., y), (-0.2, y));
                    }
                    let active = simulation
                        .as_ref()
                        .is_some_and(|(inputs, gates)| node.pins[0].value(inputs, gates));
                    line((-0.2, if active { 1. } else { 0. }), (1., 0.));
                    line((1., 0.), (3., 0.));
                }
                Part::Gate(g) => {
                    let h = (node.pins.len() as f32 * 0.5).max(1.);
                    let ys = (0..node.pins.len())
                        .map(|j| (j as f32 - (node.pins.len() as f32 - 1.) * 0.5) / h)
                        .collect::<Vec<_>>();
                    crate::gate_symbol::draw(
                        &p,
                        g,
                        |x, y| center + rotate(x * 3., y * h, node.turns) * step,
                        &ys,
                        color,
                        2. * scale,
                    );
                }
                Part::Chip(_) => {
                    p.rect_filled(rect, 4., super::DARK);
                    p.rect_stroke(
                        rect,
                        4.,
                        Stroke::new(2. * scale, color),
                        egui::StrokeKind::Inside,
                    );
                }
            }
            if !self.sim_tab && self.selected.contains(&i) {
                p.rect_stroke(
                    rect,
                    5.,
                    Stroke::new(2.0_f32, super::ORANGE),
                    egui::StrokeKind::Outside,
                );
            }
            p.text(
                rect.center_top() - vec2(0., 2. * scale),
                Align2::CENTER_BOTTOM,
                format!("G{}  {}", i + 1, node.part.name()),
                FontId::proportional(14. * scale),
                Color32::WHITE,
            );
            if let Part::Gate(g) = &node.part
                && g == "Relevador"
            {
                for (j, label) in ["CTRL", "NC", "NO"].into_iter().enumerate() {
                    p.text(
                        pin_pos(i, j, 3) + vec2(4., -2.) * scale,
                        Align2::LEFT_BOTTOM,
                        label,
                        FontId::proportional(10. * scale),
                        Color32::LIGHT_GRAY,
                    );
                }
            }
            if self.sim_tab {
                continue;
            }
            let r = ui.interact(rect, ui.id().with(("gate", i)), Sense::click_and_drag());
            if r.clicked() || r.drag_started() || r.secondary_clicked() {
                if !self.selected.contains(&i) {
                    self.selected.clear();
                    self.selected.insert(i);
                }
            }
            if r.drag_started() {
                self.group_start = self.selected.iter().map(|&g| (g, positions[g])).collect()
            }
            if r.dragged() {
                movement = ui.input(|v| {
                    v.pointer
                        .interact_pos()
                        .zip(v.pointer.press_origin())
                        .map(|(e, s)| (e - s) / step)
                });
            }
            r.context_menu(|ui| {
                if matches!(&node.part,Part::Gate(k) if k!="NOT" && k!="Relevador") {
                    ui.horizontal(|ui| {
                        ui.label("Entradas");
                        let mut n = node.pins.len();
                        if ui
                            .add(egui::DragValue::new(&mut n).range(2..=1024))
                            .changed()
                        {
                            node.pins.resize(n.min(1024), Signal::Low);
                            node.routes.retain(|j, _| *j < node.pins.len());
                            self.table = None;
                        }
                    });
                }
                for name in ["Rotar", "Copiar", "Cortar", "Eliminar"] {
                    if ui.button(name).clicked() {
                        action = Some(name);
                        ui.close();
                    }
                }
            });
            let n = node.pins.len();
            for (j, pin) in node.pins.iter_mut().enumerate() {
                let pos = pin_pos(i, j, n);
                p.circle_filled(pos, 5. * scale, Color32::WHITE);
                let label = match &node.part {
                    Part::Chip(c) => c.inputs[j].clone(),
                    Part::Gate(g) if g == "Relevador" => ["Control", "NC", "NO"][j].into(),
                    _ => format!("Entrada {}", j + 1),
                };
                if ui
                    .interact(hit(pos), ui.id().with(("in", i, j)), Sense::click())
                    .on_hover_text(label)
                    .clicked()
                {
                    if let Some(src) = self.source {
                        if matches!(src,Signal::Gate(g) if g>=i) {
                            self.message = "Conecta la salida de una compuerta anterior.".into();
                        } else {
                            *pin = src;
                            let colors = [[46, 111, 216], [242, 107, 29], [46, 163, 111]];
                            node.routes.insert(
                                j,
                                Route {
                                    color: colors[self.color],
                                    bends: std::mem::take(&mut self.bends),
                                },
                            );
                            self.table = None;
                            self.message.clear();
                        }
                        self.source = None;
                    }
                }
            }
            let pos = source_pos(Signal::Gate(i));
            p.circle_filled(pos, 5. * scale, super::GREEN);
            if ui
                .interact(hit(pos), ui.id().with(("out", i)), Sense::click())
                .clicked()
            {
                self.bends.clear();
                self.source = Some(Signal::Gate(i));
                self.placing = None;
            }
        }
        if let Some(pos) = ui
            .ctx()
            .pointer_interact_pos()
            .filter(|pos| area.contains(*pos))
        {
            if self.sim_tab || self.hand {
                return;
            }
            if let Some(src) = self.source {
                let mut prev = source_pos(src);
                for &[x, y] in &self.bends {
                    let b = at(x as f32, y as f32);
                    wire(prev, b, super::BLUE);
                    prev = b;
                }
                wire(prev, pos, super::BLUE);
                if background.clicked() {
                    self.bends.push([
                        ((pos.x - origin.x) / step).round() as i32,
                        ((pos.y - origin.y) / step).round() as i32,
                    ]);
                }
            }
            let drop = background
                .dnd_release_payload::<Part>()
                .map(|p| (*p).clone());
            if let Some(part) =
                drop.or_else(|| background.clicked().then(|| self.placing.take()).flatten())
            {
                self.source = None;
                self.placing = None;
                self.insert(
                    part,
                    [
                        ((pos.x - origin.x) / step).round() as i32,
                        ((pos.y - origin.y) / step).round() as i32,
                    ],
                );
            }
        }
        if self.sim_tab || self.hand {
            return;
        }
        if let Some(d) = movement {
            for &(i, [x, y]) in &self.group_start {
                let next = [x + d.x.round() as i32, y + d.y.round() as i32];
                let node = &mut self.net.nodes[i];
                let [px, py] = positions[i];
                for (j, route) in &mut node.routes {
                    if matches!(node.pins[*j], Signal::Gate(g) if self.selected.contains(&g)) {
                        for bend in &mut route.bends {
                            bend[0] += next[0] - px;
                            bend[1] += next[1] - py;
                        }
                    }
                }
                node.position = Some(next);
            }
        }
        if let Some(a) = action {
            self.edit(a);
            if matches!(a, "Copiar" | "Cortar") {
                if let Ok(text) = serde_json::to_string(&self.clipboard) {
                    ui.ctx().copy_text(text);
                }
            }
        }
        if background.clicked() && self.source.is_none() {
            self.selected.clear();
        }
        if (background.dragged_by(egui::PointerButton::Primary)
            || background.drag_stopped_by(egui::PointerButton::Primary))
            && self.source.is_none()
            && self.placing.is_none()
        {
            if let Some((a, b)) =
                ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
            {
                let rect = Rect::from_two_pos(a, b);
                p.rect_stroke(
                    rect,
                    0.,
                    Stroke::new(1.0_f32, super::ORANGE),
                    egui::StrokeKind::Inside,
                );
                self.selected = (0..positions.len())
                    .filter(|&i| rect.contains(at(positions[i][0] as f32, positions[i][1] as f32)))
                    .collect();
            }
        }
        if background.secondary_clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.source = None;
            self.placing = None;
        }
    }
    pub fn show(&mut self, ctx: &egui::Context) -> bool {
        if self.spacing == 0. {
            self.spacing = 20.;
        }
        if let Some(image) = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            if let Some((path, rect, scale)) = self.capture.take() {
                let bounds = egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(image.size[0] as f32, image.size[1] as f32) / scale,
                );
                let rect = rect.intersect(bounds);
                if rect.is_positive() {
                    let crop = image.region(&rect, Some(scale));
                    let pixels: Vec<_> = crop.pixels.iter().flat_map(|c| c.to_array()).collect();
                    self.message = image::save_buffer_with_format(
                        path,
                        &pixels,
                        crop.width() as u32,
                        crop.height() as u32,
                        image::ColorType::Rgba8,
                        image::ImageFormat::Png,
                    )
                    .map(|_| "Esquemático exportado".to_owned())
                    .unwrap_or_else(|e| e.to_string());
                }
            }
        }
        let before = self.net.clone();
        let home = self.show_inner(ctx);
        let down = ctx.input(|i| i.pointer.primary_down());
        if self.net != before && !self.undoing && !self.editing_drag {
            if self.history.len() == 100 {
                self.history.remove(0);
            }
            self.history.push(before);
            self.editing_drag = down;
        }
        if !down {
            self.editing_drag = false;
        }
        self.undoing = false;
        home
    }
    fn show_inner(&mut self, ctx: &egui::Context) -> bool {
        let mut home = false;
        self.library();
        egui::TopBottomPanel::top("logic_menu").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Menú principal").clicked() {
                    home = true
                }
                if !self.table_tab || self.sim_tab {ui.toggle_value(&mut self.hand,"Mover vista").on_hover_text("Arrastra la cuadrícula con el botón izquierdo");}
                ui.menu_button("Circuitos de ejemplo",|ui|{
                    if ui.button("ALU de 1 bit").clicked(){
                        self.net=Network::alu(); self.table=None;self.table_tab=false;self.sim=None;self.sim_tab=false;
                        self.selected.clear();self.source=None;self.bends.clear();self.placing=None;self.pan=egui::Vec2::ZERO;self.zoom_steps=0.;
                        self.message="ALU · S1 S0: 00 AND, 01 OR, 10 suma, 11 resta. Activa Bandera para ver el acarreo o préstamo.".into();
                        ui.close();
                    }
                });
                ui.heading("Circuitos lógicos");
                if ui
                    .selectable_label(!self.sim_tab && !self.table_tab, "Esquemático")
                    .clicked()
                {
                    self.sim_tab = false;
                    self.table_tab = false;
                }
                if ui
                    .selectable_label(!self.sim_tab && self.table_tab, "Tablas de verdad")
                    .clicked()
                {
                    self.sim_tab = false;
                    self.table_tab = true;
                }
                if self.sim.is_some() && ui.selectable_label(self.sim_tab, "Simulación").clicked()
                {
                    self.sim_tab = true;
                }
                if ui
                    .button(if self.sim.is_none() {
                        "Iniciar simulación"
                    } else {
                        "Actualizar simulación"
                    })
                    .clicked()
                {
                    match self.net.validate() {
                        Ok(()) => {
                            self.sim =
                                Some((self.net.clone(), vec![false; self.net.channels.len()]));
                            self.sim_tab = true;
                            self.source = None;
                            self.placing = None;
                        }
                        Err(e) => self.message = e,
                    }
                }
                if !self.table_tab && !self.sim_tab && ui.button("Exportar vista PNG").clicked() {
                    self.export_png = rfd::FileDialog::new()
                        .set_file_name("esquematico-logico.png")
                        .save_file();
                }
                if ui.button("Guardar circuito…").clicked() {
                    match self.net.validate().and_then(|_| {
                        serde_json::to_vec_pretty(&self.net).map_err(|e| e.to_string())
                    }) {
                        Ok(data) => {
                            if let Some(p) = rfd::FileDialog::new()
                                .set_file_name("circuito.logico.json")
                                .save_file()
                            {
                                self.message = fs::write(p, data)
                                    .map(|_| "Circuito guardado".into())
                                    .unwrap_or_else(|e| e.to_string())
                            }
                        }
                        Err(e) => self.message = e,
                    }
                }
                if ui.button("Abrir circuito…").clicked() {
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter("Circuito lógico", &["json"])
                        .pick_file()
                    {
                        let result = fs::read(p)
                            .map_err(|e| e.to_string())
                            .and_then(|data| {
                                serde_json::from_slice::<Network>(&data).map_err(|e| e.to_string())
                            })
                            .and_then(|net| {
                                net.validate()?;
                                Ok(net)
                            });
                        match result {
                            Ok(net) => {
                                self.sim_tab = false;
                                self.sim = None;
                                self.selected.clear();
                                self.net = net;
                                self.source = None;
                                self.placing = None;
                                self.pan = egui::Vec2::ZERO;
                                self.table_tab = false;
                                self.table = None;
                                self.message = "Circuito abierto".into()
                            }
                            Err(e) => self.message = e,
                        }
                    }
                }
            });
        });
        if self.sim_tab {
            if let Some((net, inputs)) = &mut self.sim {
                egui::SidePanel::left("logic_signals").show(ctx, |ui| {
                    ui.heading("Señales");
                    for (name, value) in net.channels.iter().zip(inputs.iter_mut()) {
                        ui.checkbox(value, name);
                    }
                    let gates = net.evaluate(inputs);
                    ui.heading(format!(
                        "Salida  {}",
                        u8::from(net.output.value(inputs, &gates))
                    ));
                    ui.label("Las piezas y conexiones activas aparecen en verde.");
                });
                std::mem::swap(&mut self.net, net);
            }
            egui::CentralPanel::default().show(ctx, |ui| self.canvas(ui));
            std::mem::swap(&mut self.net, &mut self.sim.as_mut().unwrap().0);
            return home;
        }
        if !self.table_tab {
            let mut action = None;
            egui::TopBottomPanel::top("logic_tools").show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.menu_button("Editar", |ui| {
                        for name in ["Deshacer", "Copiar", "Cortar", "Pegar", "Rotar", "Eliminar"] {
                            let enabled = match name {
                                "Deshacer" => !self.history.is_empty(),
                                "Pegar" => !self.clipboard.is_empty(),
                                _ => !self.selected.is_empty(),
                            };
                            if ui.add_enabled(enabled, egui::Button::new(name)).clicked() {
                                action = Some(name);
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button("Cuadrícula", |ui| {
                        for (i, label) in ["Líneas", "Puntos", "Oculta"].iter().enumerate() {
                            ui.radio_value(&mut self.grid, i as u8, *label);
                        }
                        ui.add(egui::Slider::new(&mut self.spacing, 14.0..=36.0).text("Espaciado"));
                    });
                    ui.label("Cable");
                    for (i, label) in ["Azul", "Naranja", "Verde"].iter().enumerate() {
                        ui.selectable_value(&mut self.color, i, *label);
                    }
                });
            });
            let editing = ctx
                .memory(|m| m.focused())
                .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
            if !editing {
                ctx.input(|i| {
                    if i.modifiers.ctrl && i.key_pressed(egui::Key::Z) {
                        action = Some("Deshacer")
                    } else if i.events.contains(&egui::Event::Copy)
                        || i.modifiers.ctrl && i.key_pressed(egui::Key::C)
                    {
                        action = Some("Copiar")
                    } else if i.events.contains(&egui::Event::Cut)
                        || i.modifiers.ctrl && i.key_pressed(egui::Key::X)
                    {
                        action = Some("Cortar")
                    } else if i.events.iter().any(|e| matches!(e, egui::Event::Paste(_)))
                        || i.modifiers.ctrl && i.key_pressed(egui::Key::V)
                    {
                        action = Some("Pegar")
                    } else if i.key_pressed(egui::Key::Backspace)
                        || i.key_pressed(egui::Key::Delete)
                    {
                        action = Some("Eliminar")
                    }
                });
            }
            if let Some(a) = action {
                if !self.selected.is_empty() || matches!(a, "Deshacer" | "Pegar") {
                    self.edit(a);
                    if matches!(a, "Copiar" | "Cortar") {
                        if let Ok(text) = serde_json::to_string(&self.clipboard) {
                            ctx.copy_text(text);
                        }
                    }
                }
            }
        }
        if !self.table_tab {
            egui::SidePanel::left("logic_parts").show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading("Componentes");
                    for part in GATES
                        .iter()
                        .map(|g| Part::Gate(g.to_string()))
                        .chain(self.chips.iter().cloned().map(Part::Chip))
                    {
                        let r = ui.add(
                            egui::Button::new(part.name()).sense(egui::Sense::click_and_drag()),
                        );
                        r.dnd_set_drag_payload(part.clone());
                        if (r.clicked() || r.drag_started())
                            && !self.palette.iter().any(|p| {
                                std::mem::discriminant(p) == std::mem::discriminant(&part)
                                    && p.name() == part.name()
                            })
                        {
                            self.palette.push(part.clone());
                        }
                        if r.clicked() {
                            self.source = None;
                            self.placing = Some(part);
                        }
                    }
                    ui.separator();
                    ui.heading("Canales de entrada");
                    for name in &mut self.net.channels {
                        ui.add(egui::TextEdit::singleline(name).desired_width(100.0));
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Añadir canal").clicked() {
                            let i = self.net.channels.len() + 1;
                            self.net.channels.push(format!("Entrada {i}"));
                            self.table = None
                        }
                        if ui
                            .add_enabled(
                                !self.net.channels.is_empty(),
                                egui::Button::new("Quitar último canal"),
                            )
                            .clicked()
                        {
                            self.source = None;
                            self.net.channels.pop();
                            let removed = Signal::Input(self.net.channels.len());
                            for s in self
                                .net
                                .nodes
                                .iter_mut()
                                .flat_map(|n| &mut n.pins)
                                .chain(std::iter::once(&mut self.net.output))
                            {
                                if *s == removed {
                                    *s = Signal::Low
                                }
                            }
                            self.table = None;
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label("Salida");
                        if choose(
                            ui,
                            &mut self.net.output,
                            &self.net.channels,
                            self.net.nodes.len(),
                        ) {
                            self.table = None
                        }
                    });
                    if ui
                        .add_enabled(
                            !self.net.nodes.is_empty(),
                            egui::Button::new("Quitar última pieza"),
                        )
                        .clicked()
                    {
                        self.selected.clear();
                        self.net.nodes.pop();
                        self.source = None;
                        if self.net.output == Signal::Gate(self.net.nodes.len()) {
                            self.net.output = Signal::Low
                        }
                        self.table = None;
                    }
                    ui.separator();
                    ui.label("Nombre del chip");
                    ui.text_edit_singleline(&mut self.chip_name);
                    if ui.button("Crear chip del circuito").clicked() {
                        self.message = self
                            .create_chip()
                            .map(|_| "Chip disponible en Mis chips de ambos editores".into())
                            .unwrap_or_else(|e| e)
                    }
                });
            });
        }
        if !self.table_tab {
            egui::SidePanel::right("logic_selection")
                .default_width(155.)
                .show(ctx, |ui| {
                    ui.heading("Seleccionados");
                    let mut remove = None;
                    for (i, part) in self.palette.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let r = ui.add(
                                egui::Button::new(part.name()).sense(egui::Sense::click_and_drag()),
                            );
                            r.dnd_set_drag_payload(part.clone());
                            if r.clicked() {
                                self.source = None;
                                self.placing = Some(part.clone());
                            }
                            if ui.small_button("×").clicked() {
                                remove = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove {
                        self.palette.remove(i);
                        self.placing = None;
                    }
                });
        }
        egui::TopBottomPanel::bottom("logic_status").show(ctx, |ui| {
            if let Some(part) = &self.placing {
                ui.label(format!("Colocar {} en la cuadrícula", part.name()));
            } else if self.source.is_some() {
                ui.label("Selecciona un pin de entrada");
            } else {
                ui.label(&self.message);
            }
        });
        if !self.table_tab {
            egui::CentralPanel::default().show(ctx, |ui| self.canvas(ui));
            return home;
        }
        egui::CentralPanel::default().show(ctx,|ui|{egui::ScrollArea::horizontal().show(ui,|ui|{
            if ui.button("Nueva tabla editable").clicked() {
                if self.net.channels.len() <= MAX_TABLE_INPUTS {
                    self.table = Some(vec![false; 1 << self.net.channels.len()]);
                } else { self.message = "La tabla admite hasta 12 canales.".into(); }
            }
            if ui.button("Generar tabla del circuito").clicked(){match self.net.table(){Ok(rows)=>self.table=Some(rows),Err(e)=>self.message=e}}
            if let Some(rows)=&mut self.table{
                if ui.button("Reemplazar circuito con esta tabla").clicked(){self.selected.clear();self.net.synthesize(rows);self.source=None;self.placing=None;self.pan=egui::Vec2::ZERO;self.table_tab=false;self.message="Circuito generado a partir de la tabla".into()}
                if ui.button("Exportar tabla SVG…").clicked(){
                    if let Some(p)=rfd::FileDialog::new().set_file_name("tabla.svg").save_file(){
                        let mut lines=vec![self.net.channels.join("   ")+"   Salida"];
                        for (r,v) in rows.iter().enumerate(){lines.push(format!("{}   {}",bits(r,self.net.channels.len()),u8::from(*v)))}
                        let width=lines.iter().map(|l|l.chars().count()).max().unwrap_or(1)*12+30;
                        let mut svg=format!("<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{}'><rect width='100%' height='100%' fill='white'/>",lines.len()*22+10);
                        for (i,l) in lines.iter().enumerate(){svg.push_str(&format!("<text x='10' y='{}' font-family='monospace'>{}</text>",20+i*22,super::xml_escape(l)))}
                        svg.push_str("</svg>");self.message=fs::write(p,svg).map(|_|"Tabla exportada".into()).unwrap_or_else(|e|e.to_string())
                    }
                }
                truth_sheet(ui,&self.net.channels,rows);
            }
        });});
        home
    }
}
fn truth_sheet(ui: &mut egui::Ui, channels: &[String], rows: &mut [bool]) {
    use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, vec2};
    let mut widths = vec![48.];
    widths.extend(channels.iter().map(|n| {
        ui.painter()
            .layout_no_wrap(n.clone(), FontId::proportional(14.), Color32::WHITE)
            .size()
            .x
            .max(46.)
            + 16.
    }));
    widths.push(76.);
    ui.spacing_mut().item_spacing.y = 0.;
    egui::ScrollArea::vertical()
        .id_salt("truth_rows")
        .show_rows(ui, 24., rows.len() + 1, |ui, range| {
            for r in range {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(widths.iter().sum(), 24.), Sense::hover());
                let mut x = rect.left();
                for (col, &w) in widths.iter().enumerate() {
                    let cell = Rect::from_min_size(egui::pos2(x, rect.top()), vec2(w, 24.));
                    x += w;
                    let output = col == widths.len() - 1;
                    let label = if r == 0 {
                        if col == 0 {
                            "#".into()
                        } else if output {
                            "Salida".into()
                        } else {
                            channels[col - 1].clone()
                        }
                    } else if col == 0 {
                        r.to_string()
                    } else if output {
                        if ui
                            .interact(cell, ui.id().with(("bit", r)), Sense::click())
                            .on_hover_text("Cambiar entre 0 y 1")
                            .clicked()
                        {
                            rows[r - 1] = !rows[r - 1];
                        }
                        u8::from(rows[r - 1]).to_string()
                    } else {
                        (((r - 1) >> (channels.len() - col)) & 1).to_string()
                    };
                    let bg = if r == 0 || col == 0 {
                        super::DARK
                    } else if output {
                        Color32::from_rgb(28, 62, 50)
                    } else if r % 2 == 0 {
                        Color32::from_gray(36)
                    } else {
                        Color32::from_gray(30)
                    };
                    ui.painter().rect_filled(cell, 0., bg);
                    ui.painter().rect_stroke(
                        cell,
                        0.,
                        Stroke::new(1.0_f32, Color32::from_gray(64)),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        cell.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(14.),
                        Color32::WHITE,
                    );
                }
            }
        });
}
fn layout(i: usize, n: &Node) -> [i32; 2] {
    n.position
        .unwrap_or([9 + (i % 3) as i32 * 9, 3 + (i / 3) as i32 * 15])
}
fn rotate(x: f32, y: f32, r: u8) -> egui::Vec2 {
    match r % 4 {
        1 => egui::vec2(-y, x),
        2 => egui::vec2(-x, -y),
        3 => egui::vec2(y, -x),
        _ => egui::vec2(x, y),
    }
}
fn bits(row: usize, count: usize) -> String {
    (0..count)
        .rev()
        .map(|i| if row & (1 << i) == 0 { "0" } else { "1" })
        .collect::<Vec<_>>()
        .join("   ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alu_matches_arithmetic_and_logic_for_every_input() {
        let net = Network::alu();
        let rows = net.table().unwrap();
        for (r, actual) in rows.into_iter().enumerate() {
            let a = (r >> 5) & 1;
            let b = (r >> 4) & 1;
            let c = (r >> 3) & 1;
            let op = (r >> 1) & 3;
            let flag = r & 1 != 0;
            let expected = match (op, flag) {
                (0, false) => a & b != 0,
                (1, false) => a | b != 0,
                (2, false) | (3, false) => (a ^ b ^ c) != 0,
                (2, true) => a + b + c >= 2,
                (3, true) => a < b + c,
                _ => false,
            };
            assert_eq!(actual, expected, "fila {r}");
        }
    }

    #[test]
    fn three_input_gates_match_their_truth_tables() {
        for kind in ["AND", "OR", "NAND", "NOR", "XOR", "XNOR"] {
            let mut net = Network::default();
            net.output = net.gate(kind, (0..3).map(Signal::Input).collect());
            let table = net.table().unwrap();
            for (row, actual) in table.into_iter().enumerate() {
                let ones = row.count_ones();
                let expected = match kind {
                    "AND" => ones == 3,
                    "NAND" => ones != 3,
                    "OR" => ones != 0,
                    "NOR" => ones == 0,
                    "XOR" => ones % 2 == 1,
                    _ => ones % 2 == 0,
                };
                assert_eq!(actual, expected, "{kind} fila {row}");
            }
        }
    }

    #[test]
    fn synthesis_preserves_every_three_input_function() {
        for function in 0..256 {
            let rows: Vec<_> = (0..8).map(|row| function & (1 << row) != 0).collect();
            let mut network = Network::default();
            network.synthesize(&rows);
            assert_eq!(network.table().unwrap(), rows);
        }
    }
    #[test]
    fn exported_chip_drives_schematic_relay_after_json_round_trip() {
        use crate::model::{Circuit, Point, Wire};
        let mut net = Network {
            channels: vec!["Permiso".into(), "Marcha".into()],
            ..Default::default()
        };
        net.output = net.gate("AND", vec![Signal::Input(0), Signal::Input(1)]);
        let def = ChipDefinition {
            name: "Mando".into(),
            circuit: net,
        };
        let saved = serde_json::to_vec(&def).unwrap();
        let chip = serde_json::from_slice::<ChipDefinition>(&saved)
            .unwrap()
            .compact()
            .unwrap();
        let mut c = Circuit::default();
        c.place_catalog(chip.catalog_name(), Point { x: 0, y: 0 }, Some(&chip));
        assert_eq!(c.components[0].pin_labels(), ["Permiso", "Marcha", "Y"]);
        for (i, k) in [
            "Batería",
            "Batería",
            "Relevador electromecánico",
            "NOT (inversor)",
        ]
        .into_iter()
        .enumerate()
        {
            c.add(
                k.into(),
                Point {
                    x: 10,
                    y: 5 * i as i32,
                },
            );
        }
        c.components[3].value = 3.;
        let t: Vec<_> = c.components.iter().map(|p| p.terminals()).collect();
        for (a, b) in [
            (t[1][0], t[0][0]),
            (t[2][0], t[0][1]),
            (t[1][1], t[2][1]),
            (t[0][2], t[3][0]),
            (t[3][1], t[1][1]),
            (t[0][2], t[4][0]),
        ] {
            c.wires.push(Wire {
                a,
                b,
                corners: vec![],
                color: [0; 3],
            });
        }
        let mut c: Circuit = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
        for row in 0..4 {
            c.components[1].value = if row & 2 != 0 { 5. } else { 0. };
            c.components[2].value = if row & 1 != 0 { 5. } else { 0. };
            let r = crate::dc::measure_at(&c, 0.).unwrap();
            assert_eq!(r.volts[&1] >= 2.5, row == 3);
            assert_eq!(r.volts[&5] >= 2.5, row != 3);
            assert_eq!(r.relays.contains(&4), row == 3);
        }
    }

    #[test]
    fn logic_relay_selects_the_rest_or_active_contact() {
        let mut n = Network::default();
        n.output = n.gate(
            "Relevador",
            vec![Signal::Input(0), Signal::Input(1), Signal::Input(2)],
        );
        for (row, v) in n.table().unwrap().into_iter().enumerate() {
            assert_eq!(
                v,
                if row & 4 != 0 {
                    row & 1 != 0
                } else {
                    row & 2 != 0
                }
            );
        }
    }
}
