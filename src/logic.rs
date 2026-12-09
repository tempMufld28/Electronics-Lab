use crate::i18n::{Language, Text};
use crate::shortcuts::{ShortcutAction, shortcut_hint};
use crate::storage::{
    MAX_CHIP_FILE_BYTES, MAX_CIRCUIT_FILE_BYTES, atomic_write_bytes, chip_file_path, chips_dir,
    escape_xml, read_bounded_bytes, sanitize_chip_name,
};
use crate::theme::ThemePalette;
use crate::updater::TRACKED_BRANCH;
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Layout, Margin, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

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
const MAX_CHANNELS: usize = 64;
const MAX_NODES: usize = 4096;
const MAX_NODE_PINS: usize = 1024;
const MAX_ROUTE_BENDS: usize = 256;
const MAX_CATALOG_CHIPS: usize = 512;

const WIRE_COLORS: [[u8; 3]; 3] = [[46, 111, 216], [242, 107, 29], [46, 163, 111]];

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
    fn display_name(&self, lang: Language) -> &str {
        match self {
            Self::Gate(s) if s == "Relevador" && lang == Language::En => "Relay",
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
        if self.channels.len() > MAX_CHANNELS {
            return Err(format!("Demasiados canales (máximo {MAX_CHANNELS})."));
        }
        if self.nodes.len() > MAX_NODES {
            return Err(format!("Demasiadas compuertas (máximo {MAX_NODES})."));
        }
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
            if n.pins.len() > MAX_NODE_PINS {
                return Err(format!(
                    "Una compuerta supera el límite de {MAX_NODE_PINS} pines."
                ));
            }
            if n.routes.len() > MAX_NODE_PINS {
                return Err("Demasiadas rutas en una compuerta.".into());
            }
            if n.routes.values().any(|r| r.bends.len() > MAX_ROUTE_BENDS) {
                return Err(format!(
                    "Una ruta supera el límite de {MAX_ROUTE_BENDS} esquinas."
                ));
            }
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
                || (if matches!(&n.part, Part::Gate(k) if k != "NOT" && k != "Relevador") {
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

/// Shared host context passed from `SimulatorApp` so Logic and Schematic render identical chrome.
pub struct LogicUiContext<'a> {
    pub lang: Language,
    pub palette: &'a ThemePalette,
    pub working_dir: Option<&'a Path>,
    pub update_available: bool,
    pub shortcuts: &'a [ShortcutAction],
}

/// Host-level actions emitted by the Logic editor back to `SimulatorApp`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicHostAction {
    None,
    ChipsUpdated,
}

#[derive(Default)]
pub struct Editor {
    table_tab: bool,
    selected: std::collections::BTreeSet<usize>,
    clipboard: Vec<Node>,
    history: Vec<Network>,
    redo_history: Vec<Network>,
    editing_drag: bool,
    group_start: Vec<(usize, [i32; 2])>,
    sim: Option<(Network, Vec<bool>)>,
    sim_tab: bool,
    spacing: f32,
    grid: u8,
    color: usize,
    bends: Vec<[i32; 2]>,
    placing: Option<Part>,
    preview: Option<Part>,
    palette: Vec<Part>,
    search: String,
    source: Option<Signal>,
    pan: Vec2,
    hand: bool,
    zoom_steps: f32,
    undoing: bool,
    export_png: Option<PathBuf>,
    capture: Option<(PathBuf, Rect, f32)>,
    net: Network,
    saved_net: Network,
    file_path: Option<PathBuf>,
    table: Option<Vec<bool>>,
    chips: Vec<ChipPart>,
    chip_name: String,
    loaded: bool,
    message: String,
}

fn signal_label(s: Signal, channels: &[String]) -> String {
    match s {
        Signal::Input(i) => channels.get(i).cloned().unwrap_or_else(|| format!("I{i}")),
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
    pub fn is_dirty(&self) -> bool {
        self.net != self.saved_net
    }

    pub fn document_name(&self, lang: Language) -> String {
        self.file_path
            .as_deref()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| lang.tr(Text::UntitledCircuit).to_string())
    }

    pub fn set_grid_style(&mut self, style: u8) {
        self.grid = style.min(2);
    }

    pub fn spacing_mut(&mut self) -> &mut f32 {
        if self.spacing == 0.0 {
            self.spacing = 20.0;
        }
        &mut self.spacing
    }

    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_history.is_empty()
    }

    pub fn has_selection(&self) -> bool {
        !self.selected.is_empty()
    }

    pub fn has_clipboard(&self) -> bool {
        !self.clipboard.is_empty()
    }

    pub fn has_nodes(&self) -> bool {
        !self.net.nodes.is_empty()
    }

    pub fn has_table(&self) -> bool {
        self.table.is_some()
    }

    pub fn is_table_tab(&self) -> bool {
        self.table_tab
    }

    pub fn is_sim_tab(&self) -> bool {
        self.sim_tab
    }

    pub fn has_sim(&self) -> bool {
        self.sim.is_some()
    }

    pub fn set_mode_schematic(&mut self) {
        self.sim_tab = false;
        self.table_tab = false;
    }

    pub fn set_mode_table(&mut self) {
        self.sim_tab = false;
        self.table_tab = true;
    }

    pub fn set_mode_sim(&mut self) {
        if self.sim.is_some() {
            self.sim_tab = true;
        }
    }

    pub fn apply_menu_action(&mut self, ctx: &egui::Context, action: &str, lang: Language) {
        if matches!(action, "Deshacer" | "Rehacer") {
            self.edit(action, lang);
            self.undoing = false;
            return;
        }
        let before = self.net.clone();
        self.edit(action, lang);
        if matches!(action, "Copiar" | "Cortar")
            && let Ok(text) = serde_json::to_string(&self.clipboard)
        {
            ctx.copy_text(text);
        }
        if self.net != before {
            self.push_undo_snapshot(before);
        }
    }

    pub fn export_png_dialog(&mut self, working_dir: Option<&Path>) {
        let mut dlg = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .set_file_name("esquematico-logico.png");
        if let Some(dir) = working_dir {
            dlg = dlg.set_directory(dir);
        }
        self.export_png = dlg.save_file();
    }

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
        let dir = chips_dir()?;
        if !dir.exists() {
            return Ok(());
        }
        let entries = fs::read_dir(&dir)
            .map_err(|_| "No se pudo leer la carpeta de chips personalizados.".to_string())?;
        for entry in entries.flatten() {
            if self.chips.len() >= MAX_CATALOG_CHIPS {
                break;
            }
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let Ok(bytes) = read_bounded_bytes(&path, MAX_CHIP_FILE_BYTES) else {
                continue;
            };
            let Ok(mut def) = serde_json::from_slice::<ChipDefinition>(&bytes) else {
                continue;
            };
            let Ok(clean_name) = sanitize_chip_name(&def.name) else {
                continue;
            };
            def.name = clean_name;
            let Ok(chip) = def.compact() else {
                continue;
            };
            if !self.chips.iter().any(|c| c.name == chip.name) {
                self.chips.push(chip);
            }
        }
        Ok(())
    }

    fn create_chip(&mut self, lang: Language) -> Result<(), String> {
        let clean = sanitize_chip_name(&self.chip_name).map_err(|_| match lang {
            Language::Es => {
                "Usa letras, números, espacios, guiones o guiones bajos para el nombre.".to_string()
            }
            Language::En => {
                "Use letters, numbers, spaces, hyphens, or underscores for the chip name."
                    .to_string()
            }
        })?;
        let def = ChipDefinition {
            name: clean.clone(),
            circuit: self.net.clone(),
        };
        let chip = def.compact()?;
        let dir = chips_dir()?;
        let path = chip_file_path(&dir, &clean)?;
        if path.exists() {
            return Err(match lang {
                Language::Es => "Ya existe un chip con ese nombre.".to_string(),
                Language::En => "A chip with that name already exists.".to_string(),
            });
        }
        let data = serde_json::to_vec_pretty(&def)
            .map_err(|_| "No se pudo serializar el chip.".to_string())?;
        atomic_write_bytes(&path, &data, false)?;
        self.chips.push(chip);
        self.chip_name.clear();
        Ok(())
    }

    pub fn new_circuit(&mut self, lang: Language) {
        self.net = Network::default();
        self.saved_net = self.net.clone();
        self.file_path = None;
        self.history.clear();
        self.redo_history.clear();
        self.selected.clear();
        self.sim = None;
        self.sim_tab = false;
        self.table = None;
        self.table_tab = false;
        self.source = None;
        self.bends.clear();
        self.placing = None;
        self.pan = Vec2::ZERO;
        self.zoom_steps = 0.0;
        self.message = lang.tr(Text::StatusNewCircuit).to_string();
    }

    pub fn load_alu_example(&mut self, lang: Language) {
        self.net = Network::alu();
        self.saved_net = self.net.clone();
        self.file_path = None;
        self.history.clear();
        self.redo_history.clear();
        self.table = None;
        self.table_tab = false;
        self.sim = None;
        self.sim_tab = false;
        self.selected.clear();
        self.source = None;
        self.bends.clear();
        self.placing = None;
        self.pan = Vec2::ZERO;
        self.zoom_steps = 0.0;
        self.message = match lang {
            Language::Es => {
                "ALU · S1 S0: 00 AND, 01 OR, 10 suma, 11 resta. Activa Bandera para ver el acarreo o préstamo."
                    .into()
            }
            Language::En => {
                "ALU · S1 S0: 00 AND, 01 OR, 10 add, 11 subtract. Enable Flag to view carry/borrow."
                    .into()
            }
        };
    }

    pub fn save_circuit(&mut self, working_dir: Option<&Path>, lang: Language) -> Option<PathBuf> {
        if let Some(path) = self.file_path.clone() {
            match self.net.validate().and_then(|_| {
                serde_json::to_vec_pretty(&self.net)
                    .map_err(|_| lang.tr(Text::StatusSaveFailed).to_string())
            }) {
                Ok(data) => match atomic_write_bytes(&path, &data, false) {
                    Ok(()) => {
                        self.saved_net = self.net.clone();
                        self.message = lang.tr(Text::StatusSaved).to_string();
                        return Some(path);
                    }
                    Err(e) => {
                        self.message = format!("{}: {e}", lang.tr(Text::StatusSaveFailed));
                        return None;
                    }
                },
                Err(e) => {
                    self.message = e;
                    return None;
                }
            }
        }
        self.save_circuit_as(working_dir, lang)
    }

    pub fn save_circuit_as(
        &mut self,
        working_dir: Option<&Path>,
        lang: Language,
    ) -> Option<PathBuf> {
        let data = match self.net.validate().and_then(|_| {
            serde_json::to_vec_pretty(&self.net)
                .map_err(|_| lang.tr(Text::StatusSaveFailed).to_string())
        }) {
            Ok(d) => d,
            Err(e) => {
                self.message = e;
                return None;
            }
        };
        let mut dialog = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name("circuito.logico.json");
        if let Some(dir) = working_dir {
            dialog = dialog.set_directory(dir);
        }
        let p = dialog.save_file()?;
        match atomic_write_bytes(&p, &data, false) {
            Ok(()) => {
                self.file_path = Some(p.clone());
                self.saved_net = self.net.clone();
                self.message = lang.tr(Text::StatusSaved).to_string();
                Some(p)
            }
            Err(e) => {
                self.message = format!("{}: {e}", lang.tr(Text::StatusSaveFailed));
                None
            }
        }
    }

    pub fn open_circuit(&mut self, lang: Language, working_dir: Option<&Path>) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
        if let Some(dir) = working_dir {
            dialog = dialog.set_directory(dir);
        }
        let p = dialog.pick_file()?;
        self.open_path(&p, lang).then_some(p)
    }

    pub fn open_path(&mut self, path: &Path, lang: Language) -> bool {
        let result = read_bounded_bytes(path, MAX_CIRCUIT_FILE_BYTES)
            .and_then(|data| {
                serde_json::from_slice::<Network>(&data)
                    .map_err(|_| lang.tr(Text::StatusOpenFailed).to_string())
            })
            .and_then(|net| {
                net.validate()?;
                Ok(net)
            });
        match result {
            Ok(net) => {
                self.file_path = Some(path.to_path_buf());
                self.sim_tab = false;
                self.sim = None;
                self.selected.clear();
                self.history.clear();
                self.redo_history.clear();
                self.net = net;
                self.saved_net = self.net.clone();
                self.source = None;
                self.bends.clear();
                self.placing = None;
                self.pan = Vec2::ZERO;
                self.zoom_steps = 0.0;
                self.table_tab = false;
                self.table = None;
                self.message = lang.tr(Text::StatusOpened).to_string();
                true
            }
            Err(e) => {
                self.message = e;
                false
            }
        }
    }

    fn start_or_update_simulation(&mut self, lang: Language) {
        match self.net.validate() {
            Ok(()) => {
                self.sim = Some((self.net.clone(), vec![false; self.net.channels.len()]));
                self.sim_tab = true;
                self.source = None;
                self.placing = None;
                self.message = lang.tr(Text::StatusSimStarted).to_string();
            }
            Err(e) => self.message = e,
        }
    }

    pub fn zoom_in(&mut self) {
        self.zoom_steps = (self.zoom_steps + 0.25).clamp(-1.0, 1.5);
    }

    pub fn zoom_out(&mut self) {
        self.zoom_steps = (self.zoom_steps - 0.25).clamp(-1.0, 1.5);
    }

    pub fn reset_view(&mut self) {
        self.zoom_steps = 0.0;
        self.pan = Vec2::ZERO;
    }

    fn zoom_percent(&self) -> i32 {
        (2f32.powf(self.zoom_steps) * 100.0).round() as i32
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

    fn push_undo_snapshot(&mut self, snapshot: Network) {
        if self.history.len() >= 100 {
            self.history.remove(0);
        }
        self.history.push(snapshot);
        self.redo_history.clear();
    }

    fn undo(&mut self, lang: Language) {
        if let Some(prev) = self.history.pop() {
            if self.redo_history.len() >= 100 {
                self.redo_history.remove(0);
            }
            self.redo_history.push(self.net.clone());
            self.undoing = true;
            self.net = prev;
            self.selected.clear();
            self.table = None;
            self.source = None;
            self.bends.clear();
            self.message = lang.tr(Text::StatusUndone).to_string();
        } else {
            self.message = lang.tr(Text::StatusNothingToUndo).to_string();
        }
    }

    fn redo(&mut self, lang: Language) {
        if let Some(next) = self.redo_history.pop() {
            if self.history.len() >= 100 {
                self.history.remove(0);
            }
            self.history.push(self.net.clone());
            self.undoing = true;
            self.net = next;
            self.selected.clear();
            self.table = None;
            self.source = None;
            self.bends.clear();
            self.message = lang.tr(Text::StatusRedone).to_string();
        } else {
            self.message = lang.tr(Text::StatusNothingToRedo).to_string();
        }
    }

    fn edit(&mut self, action: &str, lang: Language) {
        if action == "Deshacer" {
            self.undo(lang);
            return;
        }
        if action == "Rehacer" {
            self.redo(lang);
            return;
        }
        if action == "SeleccionarTodo" {
            self.selected = (0..self.net.nodes.len()).collect();
            return;
        }
        if action == "Duplicar" {
            if !self.selected.is_empty() {
                let prev_clip = self.clipboard.clone();
                self.edit("Copiar", lang);
                self.edit("Pegar", lang);
                self.clipboard = prev_clip;
            }
            return;
        }
        if action == "Pegar" {
            if self.clipboard.is_empty() {
                self.message = lang.tr(Text::StatusNothingCopied).to_string();
                return;
            }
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
            self.message = lang.tr(Text::StatusPasted).to_string();
        } else {
            let mut indexes = vec![None; self.net.nodes.len()];
            if matches!(action, "Cortar" | "Copiar") {
                if self.selected.is_empty() {
                    return;
                }
                self.clipboard.clear();
                for &i in &self.selected {
                    let mut node = self.net.nodes[i].clone();
                    indexes[i] = Some(self.clipboard.len());
                    for pin in &mut node.pins {
                        if let Signal::Gate(g) = *pin {
                            *pin = indexes[g].map_or(Signal::Low, Signal::Gate);
                        }
                    }
                    let [x, y] = layout(i, &node);
                    node.position = Some([x + 2, y + 2]);
                    for route in node.routes.values_mut() {
                        for b in &mut route.bends {
                            b[0] += 2;
                            b[1] += 2;
                        }
                    }
                    self.clipboard.push(node);
                }
                if action == "Copiar" {
                    self.message = lang.tr(Text::StatusCopied).to_string();
                    return;
                }
            }
            if matches!(action, "Cortar" | "Eliminar") {
                if self.selected.is_empty() {
                    return;
                }
                indexes.fill(None);
                let mut kept = Vec::new();
                for (i, mut node) in self.net.nodes.drain(..).enumerate() {
                    if self.selected.contains(&i) {
                        continue;
                    }
                    indexes[i] = Some(kept.len());
                    for s in &mut node.pins {
                        if let Signal::Gate(g) = *s {
                            *s = indexes[g].map_or(Signal::Low, Signal::Gate);
                        }
                    }
                    kept.push(node);
                }
                self.net.nodes = kept;
                if let Signal::Gate(g) = self.net.output {
                    self.net.output = indexes[g].map_or(Signal::Low, Signal::Gate);
                }
                self.selected.clear();
                self.message = if action == "Cortar" {
                    lang.tr(Text::StatusCut).to_string()
                } else {
                    lang.tr(Text::StatusDeleted).to_string()
                };
            } else if action == "Rotar" {
                for &i in &self.selected {
                    self.net.nodes[i].turns = (self.net.nodes[i].turns + 1) % 4;
                }
            }
        }
        self.table = None;
        self.source = None;
        self.bends.clear();
    }

    pub fn export_truth_table_svg(&mut self, lang: Language, working_dir: Option<&Path>) {
        let Some(rows) = self.table.as_ref() else {
            return;
        };
        let mut dialog = rfd::FileDialog::new()
            .add_filter("SVG", &["svg"])
            .set_file_name("tabla.svg");
        if let Some(dir) = working_dir {
            dialog = dialog.set_directory(dir);
        }
        let Some(p) = dialog.save_file() else {
            return;
        };
        let out_header = lang.tr(Text::Output);
        let mut lines = vec![format!("{}   {out_header}", self.net.channels.join("   "))];
        for (r, v) in rows.iter().enumerate() {
            lines.push(format!(
                "{}   {}",
                bits(r, self.net.channels.len()),
                u8::from(*v)
            ));
        }
        let width = lines.iter().map(|l| l.chars().count()).max().unwrap_or(1) * 12 + 30;
        let mut svg = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' width='{width}' height='{}'><rect width='100%' height='100%' fill='white'/>",
            lines.len() * 22 + 10
        );
        for (i, l) in lines.iter().enumerate() {
            svg.push_str(&format!(
                "<text x='10' y='{}' font-family='monospace'>{}</text>",
                20 + i * 22,
                escape_xml(l)
            ));
        }
        svg.push_str("</svg>");
        self.message = match atomic_write_bytes(&p, svg.as_bytes(), false) {
            Ok(()) => lang.tr(Text::StatusExportedSvg).to_string(),
            Err(e) => format!("{}: {e}", lang.tr(Text::StatusExportFailed)),
        };
    }

    fn canvas(&mut self, ui: &mut egui::Ui, lang: Language, palette: &ThemePalette) {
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
            if scroll != 0.0 {
                let old = scale;
                self.zoom_steps = (self.zoom_steps + scroll / 480.).clamp(-1., 1.5);
                scale = 2f32.powf(self.zoom_steps);
                self.pan += (pos - base - self.pan) * (1. - scale / old);
            }
        }
        let space_pan =
            ui.input(|i| i.key_down(egui::Key::Space)) && !ui.ctx().wants_keyboard_input();
        super::pan_canvas(ui, &background, self.hand || space_pan, &mut self.pan);
        let origin = base + self.pan;
        let step = self.spacing * scale;
        let at = |x: f32, y: f32| origin + vec2(x, y) * step;
        let grid_stroke = Stroke::new(0.6_f32, palette.grid);
        let mut x = area.left() + (origin.x - area.left()).rem_euclid(step);
        while self.grid != 2 && x < area.right() {
            if self.grid == 1 {
                let mut y = area.top() + (origin.y - area.top()).rem_euclid(step);
                while y < area.bottom() {
                    p.circle_filled(pos2(x, y), 1.25, palette.grid);
                    y += step;
                }
                x += step;
                continue;
            }
            p.line_segment([pos2(x, area.top()), pos2(x, area.bottom())], grid_stroke);
            x += step;
        }
        let mut y = area.top() + (origin.y - area.top()).rem_euclid(step);
        while self.grid == 0 && y < area.bottom() {
            p.line_segment([pos2(area.left(), y), pos2(area.right(), y)], grid_stroke);
            y += step;
        }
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
        let wire = |a: Pos2, b: Pos2, color: Color32| {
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
        let default_wire_col =
            Color32::from_rgb(WIRE_COLORS[0][0], WIRE_COLORS[0][1], WIRE_COLORS[0][2]);
        for (i, node) in self.net.nodes.iter().enumerate() {
            for (j, s) in node.pins.iter().enumerate() {
                let mut prev = source_pos(*s);
                let route = node.routes.get(&j);
                let color = if let Some((inputs, gates)) = &simulation {
                    if s.value(inputs, gates) {
                        palette.success
                    } else {
                        palette.pin_idle
                    }
                } else {
                    route.map_or(default_wire_col, |r| {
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
                                ui.label(lang.tr(Text::EditWire));
                                for (name_key, c) in [
                                    (Text::ColorBlue, WIRE_COLORS[0]),
                                    (Text::ColorOrange, WIRE_COLORS[1]),
                                    (Text::ColorGreen, WIRE_COLORS[2]),
                                ] {
                                    if ui.button(lang.tr(name_key)).clicked() {
                                        recolor = Some((i, j, c));
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if ui.button(lang.tr(Text::AddCorner)).clicked() {
                                    let pt = pair[0].lerp(pair[1], 0.5);
                                    bend_edit = Some((i, j, k, pt, true));
                                    ui.close();
                                }
                                if ui.button(lang.tr(Text::ResetPinZero)).clicked() {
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
                            if r.dragged()
                                && let Some(pt) = r.interact_pointer_pos()
                            {
                                bend_edit = Some((i, j, k, pt, false));
                            }
                        }
                    }
                    prev = pos;
                }
            }
        }
        if let Some((i, j, k, pt, insert)) = bend_edit {
            let route = self.net.nodes[i].routes.entry(j).or_insert(Route {
                color: WIRE_COLORS[0],
                bends: Vec::new(),
            });
            let cell = [
                ((pt.x - origin.x) / step).round() as i32,
                ((pt.y - origin.y) / step).round() as i32,
            ];
            if insert {
                if route.bends.len() < MAX_ROUTE_BENDS {
                    route.bends.insert(k, cell);
                }
            } else if k < route.bends.len() {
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
            let is_high = simulation
                .as_ref()
                .is_some_and(|(inputs, gates)| s.value(inputs, gates));
            let dot_col = if simulation.is_some() {
                if is_high {
                    palette.success
                } else {
                    palette.pin_idle
                }
            } else {
                palette.success
            };
            p.text(
                pos - vec2(10., 0.),
                Align2::RIGHT_CENTER,
                signal_label(s, &self.net.channels),
                FontId::proportional((14. * scale).clamp(9., 22.)),
                palette.text_primary,
            );
            p.circle_filled(pos, 5. * scale, dot_col);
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
                palette.success
            } else {
                palette.symbol_stroke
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
                        StrokeKind::Inside,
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
                    p.rect_filled(rect, 4., palette.chip_fill);
                    p.rect_stroke(rect, 4., Stroke::new(2. * scale, color), StrokeKind::Inside);
                }
            }
            if !self.sim_tab && self.selected.contains(&i) {
                p.rect_stroke(
                    rect,
                    5.,
                    Stroke::new(2.0_f32, palette.accent_secondary),
                    StrokeKind::Outside,
                );
            }
            p.text(
                rect.center_top() - vec2(0., 2. * scale),
                Align2::CENTER_BOTTOM,
                format!("G{}  {}", i + 1, node.part.display_name(lang)),
                FontId::proportional((14. * scale).clamp(9., 22.)),
                palette.text_primary,
            );
            if let Part::Gate(g) = &node.part
                && g == "Relevador"
            {
                for (j, label) in ["CTRL", "NC", "NO"].into_iter().enumerate() {
                    p.text(
                        pin_pos(i, j, 3) + vec2(4., -2.) * scale,
                        Align2::LEFT_BOTTOM,
                        label,
                        FontId::proportional((10. * scale).clamp(7., 16.)),
                        palette.text_secondary,
                    );
                }
            }
            if self.sim_tab {
                continue;
            }
            let r = ui.interact(rect, ui.id().with(("gate", i)), Sense::click_and_drag());
            if (r.clicked() || r.drag_started() || r.secondary_clicked())
                && !self.selected.contains(&i)
            {
                self.selected.clear();
                self.selected.insert(i);
            }
            if r.drag_started() {
                self.group_start = self.selected.iter().map(|&g| (g, positions[g])).collect();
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
                if matches!(&node.part, Part::Gate(k) if k != "NOT" && k != "Relevador") {
                    ui.horizontal(|ui| {
                        ui.label(lang.tr(Text::InputsCount));
                        let mut n = node.pins.len();
                        if ui
                            .add(egui::DragValue::new(&mut n).range(2..=MAX_NODE_PINS))
                            .changed()
                        {
                            node.pins.resize(n.min(MAX_NODE_PINS), Signal::Low);
                            node.routes.retain(|j, _| *j < node.pins.len());
                            self.table = None;
                        }
                    });
                    ui.separator();
                }
                for (key, act) in [
                    (Text::Rotate90, "Rotar"),
                    (Text::Copy, "Copiar"),
                    (Text::Cut, "Cortar"),
                    (Text::Duplicate, "Duplicar"),
                    (Text::Delete, "Eliminar"),
                ] {
                    if ui.button(lang.tr(key)).clicked() {
                        action = Some(act);
                        ui.close();
                    }
                }
            });
            let n = node.pins.len();
            for (j, pin) in node.pins.iter_mut().enumerate() {
                let pos = pin_pos(i, j, n);
                p.circle_filled(pos, 5. * scale, palette.pin_idle);
                p.circle_stroke(pos, 5. * scale, Stroke::new(1.0_f32, palette.symbol_stroke));
                let label = match &node.part {
                    Part::Chip(c) => c.inputs[j].clone(),
                    Part::Gate(g) if g == "Relevador" => ["Control", "NC", "NO"][j].into(),
                    _ => match lang {
                        Language::Es => format!("Entrada {}", j + 1),
                        Language::En => format!("Input {}", j + 1),
                    },
                };
                if ui
                    .interact(hit(pos), ui.id().with(("in", i, j)), Sense::click())
                    .on_hover_text(label)
                    .clicked()
                    && let Some(src) = self.source
                {
                    if matches!(src, Signal::Gate(g) if g >= i) {
                        self.message = lang.tr(Text::ConnectEarlierGate).to_string();
                    } else {
                        *pin = src;
                        node.routes.insert(
                            j,
                            Route {
                                color: WIRE_COLORS[self.color.min(WIRE_COLORS.len() - 1)],
                                bends: std::mem::take(&mut self.bends),
                            },
                        );
                        self.table = None;
                        self.message = lang.tr(Text::StatusWireConnected).to_string();
                    }
                    self.source = None;
                }
            }
            let pos = source_pos(Signal::Gate(i));
            p.circle_filled(pos, 5. * scale, palette.success);
            if ui
                .interact(hit(pos), ui.id().with(("out", i)), Sense::click())
                .clicked()
            {
                self.bends.clear();
                self.source = Some(Signal::Gate(i));
                self.placing = None;
            }
        }
        if self.net.nodes.is_empty() {
            p.text(
                area.center(),
                Align2::CENTER_CENTER,
                if self.sim_tab {
                    lang.tr(Text::EmptySimHint)
                } else {
                    lang.tr(Text::EmptyCanvasHint)
                },
                FontId::proportional(16.0),
                palette.text_muted,
            );
        }
        if let Some(pos) = ui
            .ctx()
            .pointer_interact_pos()
            .filter(|pos| area.contains(*pos))
        {
            if self.sim_tab || self.hand || space_pan {
                return;
            }
            if let Some(src) = self.source {
                let wire_col = {
                    let c = WIRE_COLORS[self.color.min(WIRE_COLORS.len() - 1)];
                    Color32::from_rgb(c[0], c[1], c[2])
                };
                let mut prev = source_pos(src);
                for &[x, y] in &self.bends {
                    let b = at(x as f32, y as f32);
                    wire(prev, b, wire_col);
                    prev = b;
                }
                wire(prev, pos, wire_col);
                if background.clicked() && self.bends.len() < MAX_ROUTE_BENDS {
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
        if self.sim_tab || self.hand || space_pan {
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
            self.edit(a, lang);
            if matches!(a, "Copiar" | "Cortar")
                && let Ok(text) = serde_json::to_string(&self.clipboard)
            {
                ui.ctx().copy_text(text);
            }
        }
        if background.clicked() && self.source.is_none() {
            self.selected.clear();
        }
        if (background.dragged_by(egui::PointerButton::Primary)
            || background.drag_stopped_by(egui::PointerButton::Primary))
            && self.source.is_none()
            && self.placing.is_none()
            && let Some((a, b)) =
                ui.input(|i| i.pointer.press_origin().zip(i.pointer.interact_pos()))
        {
            let rect = Rect::from_two_pos(a, b);
            p.rect_filled(rect, 0., palette.selection_fill);
            p.rect_stroke(
                rect,
                0.,
                Stroke::new(1.5_f32, palette.accent_secondary),
                StrokeKind::Inside,
            );
            self.selected = (0..positions.len())
                .filter(|&i| rect.contains(at(positions[i][0] as f32, positions[i][1] as f32)))
                .collect();
        }
        if background.secondary_clicked() {
            self.source = None;
            self.placing = None;
            self.bends.clear();
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, host: &mut LogicUiContext<'_>) -> LogicHostAction {
        if self.spacing == 0. {
            self.spacing = 20.;
        }
        let lang = host.lang;
        if let Some(image) = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let egui::Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) && let Some((path, rect, scale)) = self.capture.take()
        {
            let bounds = Rect::from_min_size(
                Pos2::ZERO,
                vec2(image.size[0] as f32, image.size[1] as f32) / scale,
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
                .map(|_| lang.tr(Text::StatusExportedPng).to_owned())
                .unwrap_or_else(|_| lang.tr(Text::StatusExportFailed).to_owned());
            }
        }
        let before = self.net.clone();
        let host_action = self.show_inner(ctx, host);
        let down = ctx.input(|i| i.pointer.primary_down());
        if self.net != before && !self.undoing && !self.editing_drag {
            self.push_undo_snapshot(before);
            self.editing_drag = down;
        }
        if !down {
            self.editing_drag = false;
        }
        self.undoing = false;
        host_action
    }

    fn show_inner(
        &mut self,
        ctx: &egui::Context,
        host: &mut LogicUiContext<'_>,
    ) -> LogicHostAction {
        let mut host_action = LogicHostAction::None;
        let lang = host.lang;
        let palette = host.palette;
        self.library();

        // Dispatch edit/canvas shortcuts received from SimulatorApp
        // (File shortcuts Ctrl+N/O/S/Shift+S are handled directly by SimulatorApp so recent circuits stay in sync.)
        let mut pending_edit: Option<&'static str> = None;
        for &shortcut in host.shortcuts {
            match shortcut {
                ShortcutAction::Undo if !self.sim_tab && !self.table_tab => {
                    pending_edit = Some("Deshacer");
                }
                ShortcutAction::Redo if !self.sim_tab && !self.table_tab => {
                    pending_edit = Some("Rehacer");
                }
                ShortcutAction::Cut if !self.sim_tab && !self.table_tab => {
                    pending_edit = Some("Cortar");
                }
                ShortcutAction::Copy if !self.sim_tab && !self.table_tab => {
                    pending_edit = Some("Copiar");
                }
                ShortcutAction::Paste if !self.sim_tab && !self.table_tab => {
                    pending_edit = Some("Pegar");
                }
                ShortcutAction::Duplicate if !self.sim_tab && !self.table_tab => {
                    pending_edit = Some("Duplicar");
                }
                ShortcutAction::SelectAll if !self.sim_tab && !self.table_tab => {
                    pending_edit = Some("SeleccionarTodo");
                }
                ShortcutAction::Delete if !self.sim_tab && !self.table_tab => {
                    pending_edit = Some("Eliminar");
                }
                ShortcutAction::Rotate if !self.sim_tab && !self.table_tab => {
                    pending_edit = Some("Rotar");
                }
                ShortcutAction::TogglePan => {
                    self.hand = !self.hand;
                }
                ShortcutAction::Cancel => {
                    self.source = None;
                    self.placing = None;
                    self.bends.clear();
                    self.hand = false;
                }
                ShortcutAction::ZoomIn => self.zoom_in(),
                ShortcutAction::ZoomOut => self.zoom_out(),
                ShortcutAction::ResetZoom => self.reset_view(),
                ShortcutAction::StartOrUpdateSim => self.start_or_update_simulation(lang),
                _ => {}
            }
        }

        // ---- 1. Unified VS Code Toolbar ----
        egui::TopBottomPanel::top("toolbar")
            .frame(
                Frame::NONE
                    .fill(palette.toolbar_bg)
                    .inner_margin(Margin::symmetric(8, 5)),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.left(), rect.bottom() - 0.5),
                        Pos2::new(rect.right(), rect.bottom() - 0.5),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    // Mode pill tabs
                    let modes = [
                        (
                            !self.sim_tab && !self.table_tab,
                            lang.tr(Text::Schematic),
                            0u8,
                        ),
                        (
                            !self.sim_tab && self.table_tab,
                            lang.tr(Text::TruthTables),
                            1u8,
                        ),
                    ];
                    for (active, label, idx) in modes {
                        let fill = if active {
                            palette.accent
                        } else {
                            palette.surface_elevated
                        };
                        let fg = if active {
                            ThemePalette::contrasting_text(palette.accent)
                        } else {
                            palette.text_primary
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(label).color(fg).strong())
                                    .fill(fill)
                                    .corner_radius(CornerRadius::same(4)),
                            )
                            .clicked()
                        {
                            self.sim_tab = false;
                            self.table_tab = idx == 1;
                        }
                    }
                    if self.sim.is_some() {
                        let fill = if self.sim_tab {
                            palette.accent
                        } else {
                            palette.surface_elevated
                        };
                        let fg = if self.sim_tab {
                            ThemePalette::contrasting_text(palette.accent)
                        } else {
                            palette.text_primary
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lang.tr(Text::Simulation)).color(fg).strong(),
                                )
                                .fill(fill)
                                .corner_radius(CornerRadius::same(4)),
                            )
                            .clicked()
                        {
                            self.sim_tab = true;
                        }
                    }

                    ui.separator();

                    // Pan tool toggle
                    if !self.table_tab || self.sim_tab {
                        ui.toggle_value(&mut self.hand, lang.tr(Text::PanView))
                            .on_hover_text(lang.tr(Text::PanViewTooltip));
                    }

                    // Wire color dot swatches (unified with Schematic)
                    if !self.table_tab && !self.sim_tab {
                        ui.separator();
                        ui.label(
                            RichText::new(lang.tr(Text::WireColor))
                                .color(palette.text_secondary)
                                .size(12.0),
                        );
                        for (i, (name_key, c)) in [
                            (Text::ColorBlue, WIRE_COLORS[0]),
                            (Text::ColorOrange, WIRE_COLORS[1]),
                            (Text::ColorGreen, WIRE_COLORS[2]),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            ui.push_id(("logic-wire-color", i), |ui| {
                                if ui
                                    .selectable_label(
                                        self.color == i,
                                        RichText::new("●")
                                            .size(14.0)
                                            .color(Color32::from_rgb(c[0], c[1], c[2])),
                                    )
                                    .on_hover_text(lang.tr(name_key))
                                    .clicked()
                                {
                                    self.color = i;
                                }
                            });
                        }
                    }

                    if !self.table_tab {
                        ui.separator();
                        ui.add_sized(
                            [150.0, 20.0],
                            egui::Slider::new(&mut self.spacing, 14.0..=36.0)
                                .text(lang.tr(Text::MenuGrid)),
                        );

                        ui.separator();
                        if ui
                            .small_button("−")
                            .on_hover_text(lang.tr(Text::ZoomOut))
                            .clicked()
                        {
                            self.zoom_out();
                        }
                        ui.label(
                            RichText::new(format!("{}%", self.zoom_percent()))
                                .monospace()
                                .color(palette.text_secondary)
                                .size(12.0),
                        );
                        if ui
                            .small_button("+")
                            .on_hover_text(lang.tr(Text::ZoomIn))
                            .clicked()
                        {
                            self.zoom_in();
                        }
                        if ui
                            .small_button("1:1")
                            .on_hover_text(lang.tr(Text::ResetView))
                            .clicked()
                        {
                            self.reset_view();
                        }
                    }

                    ui.separator();
                    let sim_label = if self.sim.is_none() {
                        lang.tr(Text::StartSimulation)
                    } else {
                        lang.tr(Text::UpdateSimulation)
                    };
                    let sim_btn = egui::Button::new(
                        RichText::new(sim_label)
                            .color(ThemePalette::contrasting_text(palette.accent))
                            .strong(),
                    )
                    .fill(palette.accent)
                    .stroke(Stroke::new(1.0_f32, palette.accent))
                    .corner_radius(CornerRadius::same(4));
                    if ui
                        .add(sim_btn)
                        .on_hover_text(format!(
                            "{sim_label} ({})",
                            shortcut_hint(ShortcutAction::StartOrUpdateSim)
                        ))
                        .clicked()
                    {
                        self.start_or_update_simulation(lang);
                    }
                });
            });

        // Apply pending edit actions cleanly
        if let Some(a) = pending_edit {
            self.edit(a, lang);
            if matches!(a, "Copiar" | "Cortar")
                && let Ok(text) = serde_json::to_string(&self.clipboard)
            {
                ctx.copy_text(text);
            }
        }

        // ---- 3. Unified VS Code Bottom Status Bar ----
        egui::TopBottomPanel::bottom("status")
            .exact_height(24.0)
            .frame(
                Frame::NONE
                    .fill(palette.status_bar_bg)
                    .inner_margin(Margin::symmetric(10, 3)),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.left(), rect.top() + 0.5),
                        Pos2::new(rect.right(), rect.top() + 0.5),
                    ],
                    Stroke::new(1.0_f32, palette.border),
                );
                let fg = palette.status_bar_fg;
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if !self.sim_tab && !self.table_tab {
                        let sel_text = match self.selected.len() {
                            0 => lang.tr(Text::NoComponentsSelected).to_owned(),
                            1 => lang.tr(Text::OneComponentSelected).to_owned(),
                            n => match lang {
                                Language::Es => format!("{n} compuertas seleccionadas"),
                                Language::En => format!("{n} gates selected"),
                            },
                        };
                        ui.label(RichText::new(sel_text).color(fg).size(11.5));
                        ui.label(RichText::new("|").color(fg).size(11.0));
                    }

                    let status_msg = if let Some(part) = &self.placing {
                        format!(
                            "{}: {}",
                            lang.tr(Text::PlacePartOnGrid),
                            part.display_name(lang)
                        )
                    } else if self.source.is_some() {
                        lang.tr(Text::SelectInputPin).to_owned()
                    } else if self.message.is_empty() {
                        lang.tr(Text::StatusReady).to_owned()
                    } else {
                        self.message.clone()
                    };
                    ui.label(RichText::new(status_msg).color(fg).size(11.5));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let branch_txt = if host.update_available {
                            format!("{TRACKED_BRANCH} · {}", lang.tr(Text::UpdateAvailableShort))
                        } else {
                            TRACKED_BRANCH.to_string()
                        };
                        ui.label(RichText::new(branch_txt).color(fg).monospace().size(11.0));
                        ui.label(RichText::new("|").color(fg).size(11.0));
                        let mode_badge = if self.sim_tab {
                            lang.tr(Text::SimulationMode)
                        } else if self.table_tab {
                            lang.tr(Text::TruthTables)
                        } else {
                            lang.tr(Text::EditMode)
                        };
                        ui.label(RichText::new(mode_badge).color(fg).strong().size(11.0));
                        if !self.table_tab {
                            ui.label(RichText::new("|").color(fg).size(11.0));
                            ui.label(
                                RichText::new(format!("{}%", self.zoom_percent()))
                                    .color(fg)
                                    .monospace()
                                    .size(11.0),
                            );
                        }
                    });
                });
            });

        // ---- 4. Simulation View ----
        if self.sim_tab {
            if let Some((net, inputs)) = &mut self.sim {
                egui::SidePanel::left("logic_signals")
                    .resizable(true)
                    .default_width(275.0)
                    .frame(
                        Frame::NONE
                            .fill(palette.panel_bg)
                            .inner_margin(Margin::same(10)),
                    )
                    .show(ctx, |ui| {
                        ui.heading(
                            RichText::new(lang.tr(Text::Signals))
                                .color(palette.text_primary)
                                .strong(),
                        );
                        ui.add_space(6.0);
                        for (name, value) in net.channels.iter().zip(inputs.iter_mut()) {
                            ui.checkbox(value, name);
                        }
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(8.0);
                        let gates = net.evaluate(inputs);
                        let out_val = net.output.value(inputs, &gates);
                        let out_col = if out_val {
                            palette.success
                        } else {
                            palette.text_secondary
                        };
                        ui.heading(
                            RichText::new(format!(
                                "{}  {}",
                                lang.tr(Text::Output),
                                u8::from(out_val)
                            ))
                            .color(out_col)
                            .strong(),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(lang.tr(Text::ActiveGreenHint))
                                .color(palette.text_secondary)
                                .size(12.0),
                        );
                    });
                std::mem::swap(&mut self.net, net);
            }
            egui::CentralPanel::default()
                .frame(Frame::NONE.fill(palette.canvas_bg))
                .show(ctx, |ui| self.canvas(ui, lang, palette));
            std::mem::swap(&mut self.net, &mut self.sim.as_mut().unwrap().0);
            return host_action;
        }

        // ---- 5. Left & Right Side Panels in Edit Mode ----
        if !self.table_tab {
            egui::SidePanel::left("components")
                .resizable(true)
                .default_width(275.0)
                .frame(
                    Frame::NONE
                        .fill(palette.panel_bg)
                        .inner_margin(Margin::same(10)),
                )
                .show(ctx, |ui| {
                    ui.heading(
                        RichText::new(lang.tr(Text::Components))
                            .color(palette.text_primary)
                            .strong(),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text(lang.tr(Text::SearchCatalog))
                            .desired_width(ui.available_width()),
                    );
                    ui.add_space(6.0);
                    let query = self.search.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt("logic_catalog_scroll")
                        .show(ui, |ui| {
                            egui::CollapsingHeader::new(crate::i18n::translate_catalog_section(
                                lang,
                                "COMPUERTAS LÓGICAS",
                            ))
                            .default_open(true)
                            .show(ui, |ui| {
                                for g in GATES {
                                    let part = Part::Gate(g.to_string());
                                    let disp = part.display_name(lang).to_string();
                                    if !query.is_empty()
                                        && !disp.to_lowercase().contains(&query)
                                        && !g.to_lowercase().contains(&query)
                                    {
                                        continue;
                                    }
                                    let r = ui.add(
                                        egui::Button::new(&disp)
                                            .sense(Sense::click_and_drag())
                                            .min_size(Vec2::new(ui.available_width(), 24.0)),
                                    );
                                    r.dnd_set_drag_payload(part.clone());
                                    if (r.clicked() || r.drag_started())
                                        && !self.palette.iter().any(|p| {
                                            std::mem::discriminant(p)
                                                == std::mem::discriminant(&part)
                                                && p.name() == part.name()
                                        })
                                    {
                                        self.palette.push(part.clone());
                                    }
                                    if r.clicked() {
                                        self.source = None;
                                        self.preview = Some(part.clone());
                                        self.placing = Some(part);
                                    }
                                }
                            });

                            if !self.chips.is_empty() {
                                ui.add_space(4.0);
                                egui::CollapsingHeader::new(
                                    crate::i18n::translate_catalog_section(lang, "MIS CHIPS"),
                                )
                                .default_open(true)
                                .show(ui, |ui| {
                                    for chip in self.chips.clone() {
                                        let part = Part::Chip(chip);
                                        let disp = part.name().to_string();
                                        if !query.is_empty()
                                            && !disp.to_lowercase().contains(&query)
                                        {
                                            continue;
                                        }
                                        let r = ui.add(
                                            egui::Button::new(&disp)
                                                .sense(Sense::click_and_drag())
                                                .min_size(Vec2::new(ui.available_width(), 24.0)),
                                        );
                                        r.dnd_set_drag_payload(part.clone());
                                        if (r.clicked() || r.drag_started())
                                            && !self.palette.iter().any(|p| {
                                                std::mem::discriminant(p)
                                                    == std::mem::discriminant(&part)
                                                    && p.name() == part.name()
                                            })
                                        {
                                            self.palette.push(part.clone());
                                        }
                                        if r.clicked() {
                                            self.source = None;
                                            self.preview = Some(part.clone());
                                            self.placing = Some(part);
                                        }
                                    }
                                });
                            }

                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(lang.tr(Text::InputChannels))
                                    .color(palette.text_primary)
                                    .strong(),
                            );
                            ui.add_space(4.0);
                            for name in &mut self.net.channels {
                                ui.add(
                                    egui::TextEdit::singleline(name)
                                        .desired_width(ui.available_width()),
                                );
                            }
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .add_enabled(
                                        self.net.channels.len() < MAX_CHANNELS,
                                        egui::Button::new(lang.tr(Text::AddChannel)),
                                    )
                                    .clicked()
                                {
                                    let i = self.net.channels.len() + 1;
                                    self.net.channels.push(match lang {
                                        Language::Es => format!("Entrada {i}"),
                                        Language::En => format!("Input {i}"),
                                    });
                                    self.table = None;
                                }
                                if ui
                                    .add_enabled(
                                        !self.net.channels.is_empty(),
                                        egui::Button::new(lang.tr(Text::RemoveLastChannel)),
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
                                            *s = Signal::Low;
                                        }
                                    }
                                    self.table = None;
                                }
                            });

                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(lang.tr(Text::Output));
                                if choose(
                                    ui,
                                    &mut self.net.output,
                                    &self.net.channels,
                                    self.net.nodes.len(),
                                ) {
                                    self.table = None;
                                }
                            });
                            if ui
                                .add_enabled(
                                    !self.net.nodes.is_empty(),
                                    egui::Button::new(lang.tr(Text::RemoveLastGate)),
                                )
                                .clicked()
                            {
                                self.selected.clear();
                                self.net.nodes.pop();
                                self.source = None;
                                if self.net.output == Signal::Gate(self.net.nodes.len()) {
                                    self.net.output = Signal::Low;
                                }
                                self.table = None;
                            }

                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(lang.tr(Text::ChipName))
                                    .color(palette.text_primary)
                                    .strong(),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.chip_name)
                                    .desired_width(ui.available_width()),
                            );
                            ui.add_space(4.0);
                            if ui.button(lang.tr(Text::CreateChip)).clicked() {
                                match self.create_chip(lang) {
                                    Ok(()) => {
                                        self.message = lang.tr(Text::ChipCreatedMsg).to_string();
                                        host_action = LogicHostAction::ChipsUpdated;
                                    }
                                    Err(e) => self.message = e,
                                }
                            }
                        });
                });

            egui::SidePanel::right("selection")
                .resizable(true)
                .default_width(230.0)
                .frame(
                    Frame::NONE
                        .fill(palette.panel_bg)
                        .inner_margin(Margin::same(10)),
                )
                .show(ctx, |ui| {
                    if let Some(part) = self.preview.clone() {
                        ui.heading(
                            RichText::new(part.display_name(lang))
                                .color(palette.text_primary)
                                .strong(),
                        );
                        let (rect, _) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 96.0),
                            Sense::hover(),
                        );
                        let painter = ui.painter();
                        painter.rect_filled(rect, CornerRadius::same(6), palette.canvas_bg);
                        painter.rect_stroke(
                            rect,
                            CornerRadius::same(6),
                            Stroke::new(1.0_f32, palette.border),
                            StrokeKind::Inside,
                        );
                        match &part {
                            Part::Gate(g) if g == "Relevador" => {
                                let c = rect.center();
                                let s = 18.0;
                                let st = Stroke::new(2.0_f32, palette.symbol_stroke);
                                painter.line_segment(
                                    [c + vec2(-2.2, -0.8) * s, c + vec2(-1.1, -0.8) * s],
                                    st,
                                );
                                painter.rect_stroke(
                                    Rect::from_two_pos(
                                        c + vec2(-1.1, -1.1) * s,
                                        c + vec2(-0.4, -0.5) * s,
                                    ),
                                    2.0,
                                    st,
                                    StrokeKind::Inside,
                                );
                                painter.line_segment(
                                    [c + vec2(-2.2, 0.2) * s, c + vec2(-0.2, 0.2) * s],
                                    st,
                                );
                                painter.line_segment(
                                    [c + vec2(-2.2, 1.0) * s, c + vec2(-0.2, 1.0) * s],
                                    st,
                                );
                                painter.line_segment(
                                    [c + vec2(-0.2, 0.2) * s, c + vec2(0.9, 0.2) * s],
                                    st,
                                );
                                painter.line_segment(
                                    [c + vec2(0.9, 0.2) * s, c + vec2(2.2, 0.2) * s],
                                    st,
                                );
                            }
                            Part::Gate(g) => {
                                let ys: &[f32] = if g == "NOT" { &[0.0] } else { &[-0.55, 0.55] };
                                let c = rect.center();
                                crate::gate_symbol::draw(
                                    painter,
                                    g,
                                    |x, y| c + vec2(x * 36.0, y * 24.0),
                                    ys,
                                    palette.symbol_stroke,
                                    2.0,
                                );
                            }
                            Part::Chip(ch) => {
                                let box_r = Rect::from_center_size(rect.center(), vec2(84.0, 52.0));
                                painter.rect_filled(
                                    box_r,
                                    CornerRadius::same(4),
                                    palette.chip_fill,
                                );
                                painter.rect_stroke(
                                    box_r,
                                    CornerRadius::same(4),
                                    Stroke::new(1.8_f32, palette.symbol_stroke),
                                    StrokeKind::Inside,
                                );
                                painter.text(
                                    box_r.center(),
                                    Align2::CENTER_CENTER,
                                    &ch.name,
                                    FontId::monospace(12.0),
                                    palette.text_primary,
                                );
                            }
                        }
                        ui.add_space(6.0);
                        if ui.button(lang.tr(Text::Place)).clicked() {
                            self.source = None;
                            self.placing = Some(part);
                        }
                        ui.separator();
                    }

                    ui.heading(
                        RichText::new(lang.tr(Text::Selected))
                            .color(palette.text_primary)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(lang.tr(Text::ClickOrDragHint))
                            .color(palette.text_secondary)
                            .size(11.5),
                    );
                    ui.add_space(4.0);
                    let mut remove = None;
                    egui::ScrollArea::vertical()
                        .id_salt("logic_selected_scroll")
                        .show(ui, |ui| {
                            for (i, part) in self.palette.iter().enumerate() {
                                ui.push_id(("logic-selected-item", i), |ui| {
                                    ui.horizontal(|ui| {
                                        let r = ui.add(
                                            egui::Button::new(format!(
                                                "⠿  {}",
                                                part.display_name(lang)
                                            ))
                                            .sense(Sense::click_and_drag()),
                                        );
                                        r.dnd_set_drag_payload(part.clone());
                                        if r.clicked() {
                                            self.source = None;
                                            self.preview = Some(part.clone());
                                            self.placing = Some(part.clone());
                                        }
                                        if ui.button(lang.tr(Text::Place)).clicked() {
                                            self.source = None;
                                            self.placing = Some(part.clone());
                                        }
                                        if ui.small_button("×").clicked() {
                                            remove = Some(i);
                                        }
                                    });
                                });
                            }
                        });
                    if let Some(i) = remove {
                        self.palette.remove(i);
                        self.placing = None;
                    }
                });
        }

        // ---- 6. Central Panel: Canvas or Truth Table ----
        if !self.table_tab {
            egui::CentralPanel::default()
                .frame(Frame::NONE.fill(palette.canvas_bg))
                .show(ctx, |ui| self.canvas(ui, lang, palette));
            return host_action;
        }

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(palette.canvas_bg)
                    .inner_margin(Margin::same(14)),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(lang.tr(Text::NewEditableTable)).clicked() {
                        if self.net.channels.len() <= MAX_TABLE_INPUTS {
                            self.table = Some(vec![false; 1 << self.net.channels.len()]);
                        } else {
                            self.message = match lang {
                                Language::Es => "La tabla admite hasta 12 canales.".into(),
                                Language::En => "Truth table supports up to 12 channels.".into(),
                            };
                        }
                    }
                    if ui.button(lang.tr(Text::GenerateTableFromCircuit)).clicked() {
                        match self.net.table() {
                            Ok(rows) => self.table = Some(rows),
                            Err(e) => self.message = e,
                        }
                    }
                    if self.table.is_some() {
                        if ui.button(lang.tr(Text::ReplaceCircuitWithTable)).clicked()
                            && let Some(rows) = self.table.as_ref()
                        {
                            let rows_clone = rows.clone();
                            self.selected.clear();
                            self.net.synthesize(&rows_clone);
                            self.source = None;
                            self.placing = None;
                            self.pan = Vec2::ZERO;
                            self.table_tab = false;
                            self.message = match lang {
                                Language::Es => "Circuito generado a partir de la tabla".into(),
                                Language::En => "Circuit synthesized from truth table".into(),
                            };
                        }
                        if ui.button(lang.tr(Text::ExportTruthTableSvg)).clicked() {
                            self.export_truth_table_svg(lang, host.working_dir);
                        }
                    }
                });
                ui.add_space(6.0);
                if let Some(rows) = &mut self.table {
                    ui.label(
                        RichText::new(lang.tr(Text::ToggleBitHint))
                            .color(palette.text_secondary)
                            .size(12.0),
                    );
                    ui.add_space(6.0);
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        truth_sheet(ui, &self.net.channels, rows, lang, palette);
                    });
                }
            });

        host_action
    }
}

fn truth_sheet(
    ui: &mut egui::Ui,
    channels: &[String],
    rows: &mut [bool],
    lang: Language,
    palette: &ThemePalette,
) {
    let mut widths = vec![48.];
    widths.extend(channels.iter().map(|n| {
        ui.painter()
            .layout_no_wrap(n.clone(), FontId::proportional(14.), palette.text_primary)
            .size()
            .x
            .max(46.)
            + 16.
    }));
    widths.push(82.);
    ui.spacing_mut().item_spacing.y = 0.;
    let out_header = lang.tr(Text::Output);
    let toggle_hint = lang.tr(Text::ToggleBitHint);
    egui::ScrollArea::vertical()
        .id_salt("truth_rows")
        .show_rows(ui, 24., rows.len() + 1, |ui, range| {
            for r in range {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(widths.iter().sum(), 24.), Sense::hover());
                let mut x = rect.left();
                for (col, &w) in widths.iter().enumerate() {
                    let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(w, 24.));
                    x += w;
                    let output = col == widths.len() - 1;
                    let label = if r == 0 {
                        if col == 0 {
                            "#".into()
                        } else if output {
                            out_header.into()
                        } else {
                            channels[col - 1].clone()
                        }
                    } else if col == 0 {
                        r.to_string()
                    } else if output {
                        if ui
                            .interact(cell, ui.id().with(("bit", r)), Sense::click())
                            .on_hover_text(toggle_hint)
                            .clicked()
                        {
                            rows[r - 1] = !rows[r - 1];
                        }
                        u8::from(rows[r - 1]).to_string()
                    } else {
                        (((r - 1) >> (channels.len() - col)) & 1).to_string()
                    };
                    let bg = if r == 0 || col == 0 {
                        palette.table_header_bg
                    } else if output {
                        palette.table_output_bg
                    } else if r % 2 == 0 {
                        palette.table_row_even
                    } else {
                        palette.table_row_odd
                    };
                    ui.painter().rect_filled(cell, 0., bg);
                    ui.painter().rect_stroke(
                        cell,
                        0.,
                        Stroke::new(1.0_f32, palette.border),
                        StrokeKind::Inside,
                    );
                    ui.painter().text(
                        cell.center(),
                        Align2::CENTER_CENTER,
                        label,
                        FontId::proportional(14.),
                        palette.text_primary,
                    );
                }
            }
        });
}

fn layout(i: usize, n: &Node) -> [i32; 2] {
    n.position
        .unwrap_or([9 + (i % 3) as i32 * 9, 3 + (i / 3) as i32 * 15])
}

fn rotate(x: f32, y: f32, r: u8) -> Vec2 {
    match r % 4 {
        1 => vec2(-y, x),
        2 => vec2(-x, -y),
        3 => vec2(y, -x),
        _ => vec2(x, y),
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

    #[test]
    fn logic_undo_redo_and_dirty_tracking_work() {
        let mut editor = Editor::default();
        assert!(!editor.is_dirty());

        let before = editor.net.clone();
        editor.insert(Part::Gate("AND".into()), [10, 4]);
        editor.push_undo_snapshot(before);
        assert!(editor.is_dirty());
        assert_eq!(editor.net.nodes.len(), 1);

        // Undo returns to clean saved state
        editor.undo(Language::En);
        assert!(!editor.is_dirty());
        assert_eq!(editor.net.nodes.len(), 0);

        // Redo restores the gate and marks dirty again
        editor.redo(Language::En);
        assert!(editor.is_dirty());
        assert_eq!(editor.net.nodes.len(), 1);

        // New edit clears redo stack
        let snap2 = editor.net.clone();
        editor.insert(Part::Gate("OR".into()), [18, 4]);
        editor.push_undo_snapshot(snap2);
        assert_eq!(editor.net.nodes.len(), 2);
        assert!(editor.redo_history.is_empty());

        // Resetting circuit clears dirty state
        editor.new_circuit(Language::En);
        assert!(!editor.is_dirty());
        assert!(editor.net.nodes.is_empty());
    }

    #[test]
    fn network_validate_enforces_security_bounds() {
        let too_many_channels = Network {
            channels: (0..=MAX_CHANNELS).map(|i| format!("C{i}")).collect(),
            ..Default::default()
        };
        assert!(too_many_channels.validate().is_err());

        let mut too_many_bends = Network::default();
        too_many_bends.gate("AND", vec![Signal::Input(0), Signal::Input(1)]);
        too_many_bends.nodes[0].routes.insert(
            0,
            Route {
                color: WIRE_COLORS[0],
                bends: vec![[0, 0]; MAX_ROUTE_BENDS + 1],
            },
        );
        assert!(too_many_bends.validate().is_err());
    }
}
