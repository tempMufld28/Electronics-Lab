mod dc;
mod gate_symbol;
mod logic;
mod model;
mod parts;
mod scope;
mod simulation;

use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, Vec2};
use image::{Rgb, RgbImage};
use model::{Circuit, Point};
use std::collections::{HashMap, HashSet};

const CATALOG: &str = include_str!("../lista_componentes_menu.txt");
const BLUE: Color32 = Color32::from_rgb(46, 111, 216);
const ORANGE: Color32 = Color32::from_rgb(242, 107, 29);
const GREEN: Color32 = Color32::from_rgb(46, 163, 111);
const DARK: Color32 = Color32::from_rgb(30, 43, 60);
const BG: Color32 = Color32::from_rgb(237, 235, 231);
const DARK_MODE: bool = true;

#[derive(Clone)]
struct CatalogItem {
    section: String,
    subsection: String,
    name: String,
}

struct ComponentDragOrigin {
    anchor_position: Point,
    pointer_offset: Vec2,
    positions: HashMap<u64, Point>,
    pins: HashSet<Point>,
    wires: Vec<model::Wire>,
    rigid: Vec<bool>,
}

impl ComponentDragOrigin {
    fn new(
        circuit: &Circuit,
        selected: &HashSet<u64>,
        anchor_position: Point,
        pointer_offset: Vec2,
    ) -> Self {
        let mut pins = HashSet::new();
        let mut fixed = HashSet::new();
        let mut positions = HashMap::new();
        for part in &circuit.components {
            if selected.contains(&part.id) {
                positions.insert(part.id, part.pos);
                pins.extend(part.terminals());
            } else {
                fixed.extend(part.terminals());
            }
        }
        // Wires form a net only at stored vertices, including explicit taps.
        let paths: Vec<_> = circuit.wires.iter().map(model::Wire::path).collect();
        let mut neighbors = HashMap::<Point, Vec<usize>>::new();
        for (index, path) in paths.iter().enumerate() {
            for &point in path {
                neighbors.entry(point).or_default().push(index);
            }
        }
        let mut visited = vec![false; paths.len()];
        let mut rigid = vec![false; paths.len()];
        for i in 0..paths.len() {
            if visited[i] {
                continue;
            }
            let mut pending = vec![i];
            let mut net = Vec::new();
            let (mut moving, mut stationary) = (false, false);
            visited[i] = true;
            while let Some(index) = pending.pop() {
                net.push(index);
                for point in &paths[index] {
                    moving |= pins.contains(point);
                    stationary |= fixed.contains(point);
                    for &other in &neighbors[point] {
                        if !visited[other] {
                            visited[other] = true;
                            pending.push(other);
                        }
                    }
                }
            }
            if moving && !stationary {
                for index in net {
                    rigid[index] = true;
                }
            }
        }
        Self {
            anchor_position,
            pointer_offset,
            positions,
            pins,
            wires: circuit.wires.clone(),
            rigid,
        }
    }
    fn apply(&self, circuit: &mut Circuit, dx: i32, dy: i32) {
        for c in &mut circuit.components {
            if let Some(pos) = self.positions.get(&c.id) {
                c.pos = Point {
                    x: pos.x + dx,
                    y: pos.y + dy,
                };
            }
        }
        circuit.wires.clone_from(&self.wires);
        for (wire, &rigid) in circuit.wires.iter_mut().zip(&self.rigid) {
            if rigid {
                wire.translate(dx, dy);
                continue;
            }
            let mut changed = false;
            for pt in std::iter::once(&mut wire.a)
                .chain(wire.corners.iter_mut())
                .chain(std::iter::once(&mut wire.b))
            {
                if self.pins.contains(pt) {
                    pt.x += dx;
                    pt.y += dy;
                    changed = true;
                }
            }
            if changed {
                wire.keep_orthogonal();
            }
        }
    }
}

struct WireDragOrigin {
    index: usize,
    pointer_origin: Pos2,
    original: model::Wire,
    pinned_points: HashSet<Point>,
}

struct WireEndpointDragOrigin {
    index: usize,
    is_a: bool,
    original: model::Wire,
    anchored_to_component: bool,
}

fn read_catalog() -> Vec<CatalogItem> {
    let (mut section, mut subsection) = (String::new(), String::new());
    let mut out = Vec::new();
    for raw in CATALOG.lines() {
        let line = raw.trim();
        if line.starts_with("FIN DEL CATÁLOGO")
            || line.is_empty()
            || line.starts_with('=')
            || line.chars().all(|c| c == '-')
        {
            continue;
        }
        if line.starts_with("SIMULADOR ELECTRÓNICO") {
            continue;
        }
        if line.starts_with("9. HERRAMIENTAS DE EDICIÓN")
            || line.starts_with("10. ELEMENTOS DE NAVEGACIÓN")
        {
            break;
        }
        if let Some((number, title)) = line.split_once(' ') {
            let number = number.trim_end_matches('.');
            if number.chars().all(|c| c.is_ascii_digit()) && number.len() <= 2 {
                section = title.trim().to_string();
                subsection.clear();
                continue;
            }
            if number.contains('.') && number.chars().all(|c| c.is_ascii_digit() || c == '.') {
                subsection = title.trim().to_string();
                continue;
            }
        }
        if let Some(item) = line.strip_prefix("- ") {
            if subsection.is_empty() {
                continue;
            }
            out.push(CatalogItem {
                section: section.clone(),
                subsection: subsection.clone(),
                name: item.trim().to_string(),
            });
        }
    }
    out
}

struct PartEdit {
    id: u64,
    name: String,
    value: String,
    led_color: Option<[u8; 3]>,
    ac: Option<(String, model::Waveform)>,
    control_ohms: Option<String>,
}
struct SimulatorApp {
    main_menu: bool,
    circuit: Circuit,
    catalog: Vec<CatalogItem>,
    search: String,
    preview: Option<String>,
    edit: Option<PartEdit>,
    show_voltage: bool,
    show_current: bool,
    show_direction: bool,
    selected: Vec<String>,
    selected_components: HashSet<u64>,
    clipboard: Option<Circuit>,
    paste_offset: i32,
    dragging: Option<String>,
    placing_kind: Option<String>,
    active_tab: usize,
    wire_mode: bool,
    wire_mode_auto: bool,
    wire_dragging: bool,
    wire_start: Option<Point>,
    wire_points: Vec<Point>,
    selected_wire: Option<usize>,
    wire_drag_origin: Option<WireDragOrigin>,
    wire_endpoint_drag_origin: Option<WireEndpointDragOrigin>,
    wire_color: [u8; 3],
    simulation_circuit: Option<Circuit>,
    undo_history: Vec<Circuit>,
    undo_gesture_open: bool,
    grid_style: u8,
    working_dir: Option<std::path::PathBuf>,
    component_drag_origin: Option<ComponentDragOrigin>,
    selection_box: Option<(Pos2, Pos2)>,
    grid_step: f32,
    zoom: f32,
    view_offset: Vec2,
    hand: bool,
    status: String,
    file_path: Option<std::path::PathBuf>,
    show_scope: bool,
    scope: scope::Scope,
    simulation_start: std::time::Instant,
    show_meter: bool,
    logic_editor: logic::Editor,
    in_logic: bool,
}

impl Default for SimulatorApp {
    fn default() -> Self {
        let mut app = Self {
            main_menu: true,
            circuit: Circuit::default(),
            catalog: read_catalog(),
            search: String::new(),
            preview: None,
            edit: None,
            show_voltage: true,
            show_current: false,
            show_direction: false,
            selected: Vec::new(),
            selected_components: HashSet::new(),
            clipboard: None,
            paste_offset: 2,
            dragging: None,
            placing_kind: None,
            active_tab: 0,
            wire_mode: false,
            wire_mode_auto: false,
            wire_dragging: false,
            wire_start: None,
            wire_points: Vec::new(),
            selected_wire: None,
            wire_drag_origin: None,
            wire_endpoint_drag_origin: None,
            wire_color: [46, 111, 216],
            simulation_circuit: None,
            undo_history: Vec::new(),
            undo_gesture_open: false,
            grid_style: 0,
            working_dir: None,
            component_drag_origin: None,
            selection_box: None,
            grid_step: 28.0,
            zoom: 1.0,
            view_offset: Vec2::ZERO,
            hand: false,
            status: "Elige componentes y arrástralos a la cuadrícula".into(),
            file_path: None,
            show_scope: false,
            scope: Default::default(),
            simulation_start: std::time::Instant::now(),
            show_meter: false,
            logic_editor: Default::default(),
            in_logic: false,
        };
        app.sync_chip_catalog();
        app
    }
}

impl SimulatorApp {
    fn sync_chip_catalog(&mut self) {
        self.catalog.retain(|c| c.section != "MIS CHIPS");
        self.catalog
            .extend(self.logic_editor.library().iter().map(|chip| CatalogItem {
                section: "MIS CHIPS".into(),
                subsection: "Circuitos lógicos".into(),
                name: chip.catalog_name(),
            }));
    }
    fn new_circuit(&mut self) {
        self.edit = None;
        self.circuit = Circuit::default();
        self.simulation_circuit = None;
        self.active_tab = 0;
        self.file_path = None;
        self.wire_mode = false;
        self.wire_mode_auto = false;
        self.wire_start = None;
        self.wire_points.clear();
        self.selected_wire = None;
        self.selected_components.clear();
        self.selection_box = None;
        self.wire_dragging = false;
        self.wire_drag_origin = None;
        self.wire_endpoint_drag_origin = None;
        self.component_drag_origin = None;
        self.status = "Circuito nuevo".into();
        self.placing_kind = None;
        self.dragging = None;
        self.undo_history.clear();
        self.main_menu = false;
    }

    fn show_main_menu(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(DARK).inner_margin(32))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.heading(egui::RichText::new("CircuitLab").size(34.0).strong());
                    ui.label("Menú principal");
                    ui.add_space(20.0);
                    if ui.button("Circuitos lógicos").clicked() {
                        self.in_logic = true;
                        self.main_menu = false;
                    }
                    ui.add_space(12.0);
                    ui.heading("Esquemático");
                    ui.label(
                        self.file_path
                            .as_deref()
                            .and_then(|path| path.file_name())
                            .and_then(|name| name.to_str())
                            .unwrap_or("Circuito sin título"),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add(egui::Button::new("Ir al esquemático").fill(BLUE))
                            .clicked()
                        {
                            self.active_tab = 0;
                            self.main_menu = false;
                        }
                        if ui.button("Nuevo circuito").clicked() {
                            self.new_circuit();
                        }
                        if ui.button("Abrir…").clicked() {
                            self.open();
                        }
                        if ui.button("Guardar").clicked() {
                            self.save();
                        }
                        if ui.button("Guardar como…").clicked() {
                            self.save_as();
                        }
                    });
                    ui.add_space(16.0);
                    ui.heading("Carpeta de trabajo");
                    if let Some(dir) = &self.working_dir {
                        ui.label(dir.display().to_string());
                    }
                    if ui.button("Elegir carpeta…").clicked() {
                        self.choose_working_folder();
                    }
                    ui.add_space(16.0);
                    ui.heading("Cuadrícula");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.grid_style, 0, "Líneas");
                        ui.radio_value(&mut self.grid_style, 1, "Puntos");
                        ui.radio_value(&mut self.grid_style, 2, "Oculta");
                    });
                    ui.add_space(16.0);
                    ui.heading("Circuitos de ejemplo");
                    ui.horizontal(|ui| {
                        if ui.button("CA con osciloscopio").clicked() {
                            self.new_circuit();
                            self.circuit = scope::divider_example();
                            self.view_offset = Vec2::ZERO;
                            self.zoom = 1.;
                            ui.close();
                        }
                        if ui.button("LED básico").clicked() {
                            self.load_example(false);
                        }
                        if ui.button("Dos LED en serie").clicked() {
                            self.load_example(true);
                        }
                    });
                    ui.add_space(16.0);
                    ui.label(&self.status);
                });
            });
    }
    fn save_as(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("Circuito JSON", &["json"])
            .set_file_name("circuito.json");
        if let Some(dir) = &self.working_dir {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.save_file() {
            match serde_json::to_string_pretty(&self.circuit)
                .map_err(|e| e.to_string())
                .and_then(|s| std::fs::write(&path, s).map_err(|e| e.to_string()))
            {
                Ok(()) => {
                    self.working_dir = path.parent().map(std::path::Path::to_path_buf);
                    self.file_path = Some(path);
                    self.status = "Circuito guardado".into();
                }
                Err(e) => self.status = format!("No se pudo guardar: {e}"),
            }
        }
    }
    fn save(&mut self) {
        if let Some(path) = self.file_path.clone() {
            match serde_json::to_string_pretty(&self.circuit)
                .map_err(|e| e.to_string())
                .and_then(|s| std::fs::write(path, s).map_err(|e| e.to_string()))
            {
                Ok(()) => self.status = "Circuito guardado".into(),
                Err(e) => self.status = format!("No se pudo guardar: {e}"),
            }
        } else {
            self.save_as();
        }
    }
    fn undo(&mut self) {
        if let Some(previous) = self.undo_history.pop() {
            self.circuit = previous;
            self.selected_components
                .retain(|id| self.circuit.components.iter().any(|c| c.id == *id));
            self.status = "Último cambio deshecho".into();
            self.undo_gesture_open = false;
        } else {
            self.status = "No hay cambios para deshacer".into();
        }
    }

    fn delete_selected_components(&mut self) {
        if self.selected_components.is_empty() {
            return;
        }
        let selected_pins: HashSet<Point> = self
            .circuit
            .components
            .iter()
            .filter(|component| self.selected_components.contains(&component.id))
            .flat_map(|component| component.terminals())
            .collect();
        self.circuit
            .components
            .retain(|component| !self.selected_components.contains(&component.id));
        self.circuit
            .wires
            .retain(|wire| !selected_pins.contains(&wire.a) && !selected_pins.contains(&wire.b));
        self.selected_components.clear();
        self.selected_wire = None;
        self.status = "Componentes seleccionados eliminados".into();
    }

    fn copy_selected_components(&mut self) {
        if self.selected_components.is_empty() {
            self.status = "Selecciona componentes para copiar".into();
            return;
        }
        let components: Vec<_> = self
            .circuit
            .components
            .iter()
            .filter(|component| self.selected_components.contains(&component.id))
            .cloned()
            .collect();
        let pins: HashSet<Point> = components
            .iter()
            .flat_map(|component| component.terminals())
            .collect();
        let wires = self
            .circuit
            .wires
            .iter()
            .filter(|wire| pins.contains(&wire.a) || pins.contains(&wire.b))
            .cloned()
            .collect();
        self.clipboard = Some(Circuit {
            components,
            wires,
            next_id: 0,
        });
        self.paste_offset = 2;
        self.status = "Selección copiada".into();
    }

    fn paste_components(&mut self) {
        let Some(mut copied) = self.clipboard.clone() else {
            self.status = "No hay componentes copiados".into();
            return;
        };
        let offset = self.paste_offset;
        let mut new_selection = HashSet::new();
        for component in &mut copied.components {
            self.circuit.next_id += 1;
            let auto_label = component.label
                == format!("{} {}", model::short_name(&component.kind), component.id);
            component.id = self.circuit.next_id;
            if auto_label {
                component.label =
                    format!("{} {}", model::short_name(&component.kind), component.id);
            }
            component.pos.x += offset;
            component.pos.y += offset;
            new_selection.insert(component.id);
        }
        for wire in &mut copied.wires {
            wire.translate(offset, offset);
        }
        self.circuit.components.extend(copied.components);
        self.circuit.wires.extend(copied.wires);
        self.selected_components = new_selection;
        self.selected_wire = None;
        self.paste_offset += 2;
        self.status = "Componentes pegados".into();
    }
    fn open(&mut self) {
        let mut dialog = rfd::FileDialog::new().add_filter("Circuito JSON", &["json"]);
        if let Some(dir) = &self.working_dir {
            dialog = dialog.set_directory(dir);
        }
        if let Some(path) = dialog.pick_file() {
            let result = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|s| serde_json::from_str::<Circuit>(&s).map_err(|e| e.to_string()));
            match result {
                Ok(mut c) => {
                    let endpoints: Vec<_> = c.wires.iter().map(|w| [w.a, w.b]).collect();
                    for (index, ends) in endpoints.into_iter().enumerate() {
                        for end in ends {
                            if !c
                                .wires
                                .iter()
                                .enumerate()
                                .any(|(i, w)| i != index && w.path().contains(&end))
                            {
                                c.tap_wire(end, Some(index));
                            }
                        }
                    }
                    self.main_menu = false;
                    self.edit = None;
                    self.circuit = c;
                    self.working_dir = path.parent().map(std::path::Path::to_path_buf);
                    self.file_path = Some(path);
                    self.simulation_circuit = None;
                    self.active_tab = 0;
                    self.wire_start = None;
                    self.wire_points.clear();
                    self.wire_dragging = false;
                    self.wire_drag_origin = None;
                    self.wire_endpoint_drag_origin = None;
                    self.component_drag_origin = None;
                    self.selected_wire = None;
                    self.selected_components.clear();
                    self.selection_box = None;
                    self.status = "Circuito abierto".into();
                }
                Err(e) => self.status = format!("No se pudo abrir: {e}"),
            }
        }
    }
    fn choose_working_folder(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = &self.working_dir {
            dialog = dialog.set_directory(dir);
        }
        if let Some(dir) = dialog.pick_folder() {
            self.working_dir = Some(dir);
            self.status = "Carpeta de trabajo seleccionada".into();
        }
    }
    fn load_example(&mut self, two_leds: bool) {
        self.edit = None;
        self.main_menu = false;
        let mut circuit = Circuit::default();
        circuit.add(
            "Batería de corriente continua".into(),
            Point { x: -4, y: 0 },
        );
        if two_leds {
            circuit.add("LED indicador".into(), Point { x: -3, y: -4 });
            circuit.add("LED indicador".into(), Point { x: 0, y: -4 });
            circuit.add("Resistencia 1 kΩ".into(), Point { x: 4, y: -4 });
            let battery_positive = Point { x: -5, y: 0 };
            let led1_anode = Point { x: -4, y: -4 };
            let led1_cathode = Point { x: -2, y: -4 };
            let led2_anode = Point { x: -1, y: -4 };
            let led2_cathode = Point { x: 1, y: -4 };
            let resistor_left = Point { x: 3, y: -4 };
            let resistor_right = Point { x: 5, y: -4 };
            let battery_negative = Point { x: -3, y: 0 };
            circuit.wires = vec![
                model::Wire {
                    a: battery_positive,
                    b: led1_anode,
                    corners: vec![Point { x: -5, y: -4 }],
                    color: [46, 111, 216],
                },
                model::Wire {
                    a: led1_cathode,
                    b: led2_anode,
                    corners: vec![],
                    color: [46, 111, 216],
                },
                model::Wire {
                    a: led2_cathode,
                    b: resistor_left,
                    corners: vec![],
                    color: [46, 111, 216],
                },
                model::Wire {
                    a: resistor_right,
                    b: battery_negative,
                    corners: vec![Point { x: 5, y: 0 }],
                    color: [46, 111, 216],
                },
            ];
        } else {
            circuit.add("LED indicador".into(), Point { x: -2, y: -4 });
            circuit.add("Resistencia 1 kΩ".into(), Point { x: 2, y: -4 });
            circuit.wires = vec![
                model::Wire {
                    a: Point { x: -5, y: 0 },
                    b: Point { x: -3, y: -4 },
                    corners: vec![Point { x: -5, y: -4 }],
                    color: [46, 111, 216],
                },
                model::Wire {
                    a: Point { x: -1, y: -4 },
                    b: Point { x: 1, y: -4 },
                    corners: vec![],
                    color: [46, 111, 216],
                },
                model::Wire {
                    a: Point { x: 3, y: -4 },
                    b: Point { x: -3, y: 0 },
                    corners: vec![Point { x: 3, y: 0 }],
                    color: [46, 111, 216],
                },
            ];
        }
        self.circuit = circuit;
        self.simulation_circuit = None;
        self.active_tab = 0;
        self.selected.clear();
        self.placing_kind = None;
        self.wire_mode = false;
        self.wire_mode_auto = false;
        self.wire_start = None;
        self.wire_points.clear();
        self.selected_wire = None;
        self.selected_components.clear();
        self.selection_box = None;
        self.wire_dragging = false;
        self.wire_drag_origin = None;
        self.wire_endpoint_drag_origin = None;
        self.component_drag_origin = None;
        self.undo_history.clear();
        self.status = if two_leds {
            "Ejemplo de dos LED cargado"
        } else {
            "Ejemplo LED básico cargado"
        }
        .into();
    }
    fn export_png(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Imagen PNG", &["png"])
            .set_file_name("esquematico.png")
            .save_file()
        {
            let mut img = RgbImage::from_pixel(1200, 800, Rgb([237, 235, 231]));
            let col = Rgb([46, 111, 216]);
            for y in (25..800).step_by(28) {
                for x in (25..1200).step_by(28) {
                    img.put_pixel(x, y, Rgb([210, 211, 210]));
                }
            }
            let map = |p: Point| (600 + p.x * 28, 400 + p.y * 28);
            for w in &self.circuit.wires {
                for segment in w.path().windows(2) {
                    draw_line(&mut img, map(segment[0]), map(segment[1]), Rgb(w.color));
                }
            }
            for c in &self.circuit.components {
                let (left, right) = c.pins();
                let (a, b, center) = (map(left), map(right), map(c.pos));
                draw_line(&mut img, a, b, Rgb([30, 43, 60]));
                let color = col;
                let (half_x, half_y) = if c.rotation % 180 == 0 {
                    (18, 12)
                } else {
                    (12, 18)
                };
                let (body_half_x, body_half_y) = if c.rotation % 180 == 0 {
                    (12, 8)
                } else {
                    (8, 12)
                };
                for y in -half_y..=half_y {
                    for x in -half_x..=half_x {
                        let px = center.0 + x;
                        let py = center.1 + y;
                        if px >= 0
                            && py >= 0
                            && px < 1200
                            && py < 800
                            && (x * x + y * y <= 150
                                || x.abs() <= body_half_x && y.abs() <= body_half_y)
                        {
                            img.put_pixel(px as u32, py as u32, color);
                        }
                    }
                }
            }
            match img.save(&path) {
                Ok(()) => self.status = "Esquemático exportado como PNG".into(),
                Err(e) => self.status = format!("No se pudo exportar: {e}"),
            }
        }
    }

    fn commit_wire(&mut self, start: Point, end: Point, mut corners: Vec<Point>) {
        let last = corners.last().copied().unwrap_or(start);
        corners.extend(model::orthogonal_corners(last, end));
        if start != end {
            self.circuit.tap_wire(start, None);
            self.circuit.tap_wire(end, None);
            self.circuit.wires.push(model::Wire {
                a: start,
                b: end,
                corners,
                color: self.wire_color,
            });
            self.status = "Cable conectado".into();
        }
        self.wire_start = None;
        self.wire_points.clear();
        self.wire_dragging = false;
        if self.wire_mode_auto {
            self.wire_mode = false;
            self.wire_mode_auto = false;
        }
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn draw_line(img: &mut RgbImage, a: (i32, i32), b: (i32, i32), color: Rgb<u8>) {
    let (mut x0, mut y0) = (a.0, a.1);
    let (x1, y1) = b;
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x0 >= 0 && y0 >= 0 && (x0 as u32) < img.width() && (y0 as u32) < img.height() {
            img.put_pixel(x0 as u32, y0 as u32, color);
        }
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e = 2 * err;
        if e >= dy {
            err += dy;
            x0 += sx;
        }
        if e <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

impl eframe::App for SimulatorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals::dark());
        if self.main_menu {
            self.show_main_menu(ctx);
            return;
        }
        if self.in_logic {
            if self.logic_editor.show(ctx) {
                self.sync_chip_catalog();
                self.in_logic = false;
                self.main_menu = true;
            }
            return;
        }
        let undo_pressed = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Z));
        if undo_pressed && self.active_tab != 1 && !ctx.wants_keyboard_input() {
            self.undo();
        }
        let editor_circuit_before = self.circuit.clone();
        let editing_text = ctx
            .memory(|memory| memory.focused())
            .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
        if self.active_tab == 0 && !editing_text {
            let (cut, copy, paste, backspace) = ctx.input(|input| {
                (
                    input
                        .events
                        .iter()
                        .any(|event| matches!(event, egui::Event::Cut))
                        || (input.modifiers.ctrl && input.key_pressed(egui::Key::X)),
                    input
                        .events
                        .iter()
                        .any(|event| matches!(event, egui::Event::Copy))
                        || (input.modifiers.ctrl && input.key_pressed(egui::Key::C)),
                    input
                        .events
                        .iter()
                        .any(|event| matches!(event, egui::Event::Paste(_)))
                        || (input.modifiers.ctrl && input.key_pressed(egui::Key::V)),
                    input.key_pressed(egui::Key::Backspace),
                )
            });
            if (cut || copy) && !self.selected_components.is_empty() {
                self.copy_selected_components();
                // egui-winit only sends Paste when the system clipboard contains text.
                if let Some(fragment) = &self.clipboard {
                    if let Ok(json) = serde_json::to_string(fragment) {
                        ctx.copy_text(json);
                    }
                }
                if cut {
                    self.delete_selected_components();
                    self.status = "Selección cortada".into();
                }
            } else if paste && self.clipboard.is_some() {
                self.paste_components();
            } else if backspace && !self.selected_components.is_empty() {
                self.delete_selected_components();
            }
        }
        if self.component_drag_origin.is_some() {
            self.wire_drag_origin = None;
            self.wire_endpoint_drag_origin = None;
        }

        egui::TopBottomPanel::top("menu")
            .frame(egui::Frame::new().fill(DARK).inner_margin(8.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        egui::RichText::new("CircuitLab")
                            .color(Color32::WHITE)
                            .strong(),
                    );
                    if ui.button("Menú principal").clicked() {
                        self.main_menu = true;
                    }
                    ui.menu_button("Archivo", |ui| {
                        if ui.button("Nuevo circuito").clicked() {
                            self.new_circuit();
                            ui.close();
                        }
                        if ui.button("Guardar").clicked() {
                            self.save();
                            ui.close();
                        }
                        if ui.button("Guardar como…").clicked() {
                            self.save_as();
                            ui.close();
                        }
                        if ui.button("Abrir…").clicked() {
                            self.open();
                            ui.close();
                        }
                        if ui.button("Elegir carpeta de trabajo…").clicked() {
                            self.choose_working_folder();
                            ui.close();
                        }
                        ui.separator();
                        if ui.button("Exportar esquemático PNG").clicked() {
                            self.export_png();
                            ui.close();
                        }
                    });
                    ui.menu_button("Editar", |ui| {
                        if ui
                            .add_enabled(
                                self.active_tab != 1,
                                egui::Button::new("Deshacer  Ctrl+Z"),
                            )
                            .clicked()
                        {
                            self.undo();
                            ui.close();
                        }
                    });
                    ui.menu_button("Cuadrícula", |ui| {
                        ui.radio_value(&mut self.grid_style, 0, "Líneas");
                        ui.radio_value(&mut self.grid_style, 1, "Puntos");
                        ui.radio_value(&mut self.grid_style, 2, "Oculta");
                    });
                    ui.menu_button("Circuitos de ejemplo", |ui| {
                        if ui.button("CA con osciloscopio").clicked() {
                            self.new_circuit();
                            self.circuit = scope::divider_example();
                            self.view_offset = Vec2::ZERO;
                            self.zoom = 1.;
                            ui.close();
                        }
                        if ui.button("LED básico").clicked() {
                            self.load_example(false);
                            ui.close();
                        }
                        if ui.button("Dos LED en serie").clicked() {
                            self.load_example(true);
                            ui.close();
                        }
                    });
                    ui.menu_button("Ver", |ui| {
                        if ui.button("Abrir osciloscopio…").clicked() {
                            self.show_scope = true;
                            ui.close();
                        }
                        if ui.button("Abrir medidores…").clicked() {
                            self.show_meter = true;
                            ui.close();
                        }
                        ui.label("Lecturas en simulación");
                        ui.checkbox(&mut self.show_voltage, "Voltaje");
                        ui.checkbox(&mut self.show_current, "Corriente");
                        ui.checkbox(&mut self.show_direction, "Dirección de corriente");
                        ui.separator();
                        if ui.button("Esquemático").clicked() {
                            self.active_tab = 0;
                            ui.close();
                        }
                        if self.simulation_circuit.is_some() && ui.button("Simulación").clicked() {
                            self.active_tab = 1;
                            ui.close();
                        }
                    });
                });
            });
        egui::TopBottomPanel::top("toolbar")
            .frame(
                egui::Frame::new()
                    .fill(if DARK_MODE {
                        Color32::from_rgb(38, 44, 54)
                    } else {
                        BG
                    })
                    .inner_margin(6.0),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.toggle_value(&mut self.hand,"Mover vista").on_hover_text("Arrastra con el botón izquierdo para recorrer la cuadrícula");
                    let was_wire_mode = self.wire_mode;
                    ui.add_enabled_ui(self.active_tab != 1, |ui| {
                        ui.toggle_value(&mut self.wire_mode, "Conectar terminales");
                    });
                    if was_wire_mode != self.wire_mode {
                        self.wire_mode_auto = false;
                        if !self.wire_mode {
                            self.wire_start = None;
                            self.wire_points.clear();
                            self.wire_dragging = false;
                        }
                    }
                    if self.wire_mode {
                        ui.label("Clic para marcar esquinas; conecta un pin o clic derecho para terminar");
                    }
                    if self.wire_start.is_some()
                        && !self.wire_dragging
                        && !self.wire_points.is_empty()
                        && ui.small_button("Terminar cable").clicked()
                    {
                        let start = self.wire_start.unwrap();
                        let mut points = self.wire_points.clone();
                        let end = points.pop().unwrap();
                        self.commit_wire(start, end, points);
                    }
                    ui.separator();
                    ui.label("Cable");
                    for (name, color) in [
                        ("Azul", [46, 111, 216]),
                        ("Naranja", [242, 107, 29]),
                        ("Verde", [46, 163, 111]),
                    ] {
                        ui.push_id(("wire-color", name), |ui| {
                            if ui
                                .selectable_label(
                                    self.wire_color == color,
                                    egui::RichText::new("●")
                                        .color(Color32::from_rgb(color[0], color[1], color[2])),
                                )
                                .on_hover_text(name)
                                .clicked()
                            {
                                self.wire_color = color;
                            }
                        });
                    }
                    ui.separator();
                    ui.add_sized(
                        [180.0, 22.0],
                        egui::Slider::new(&mut self.grid_step, 18.0..=42.0).text("Cuadrícula"),
                    );
                    if ui
                        .button(if self.simulation_circuit.is_some() {
                            "Actualizar simulación"
                        } else {
                            "Iniciar simulación"
                        })
                        .clicked()
                    {
                        self.simulation_start=std::time::Instant::now();
                        self.scope=Default::default();
                        self.show_scope=self.circuit.components.iter().any(|c|c.kind=="Osciloscopio");
                        self.simulation_circuit = Some(self.circuit.clone());
                        self.active_tab = 1;
                        self.wire_mode = false;
                        self.wire_mode_auto = false;
                        self.wire_start = None;
                        self.wire_points.clear();
                        self.wire_dragging = false;
                        self.wire_drag_origin = None;
                        self.wire_endpoint_drag_origin = None;
                        self.component_drag_origin = None;
                        self.status = "Simulación iniciada con una copia del esquemático".into();
                    }
                    ui.separator();
                    ui.selectable_value(&mut self.active_tab, 0, "Esquemático");
                    if self.simulation_circuit.is_some() {
                        ui.selectable_value(&mut self.active_tab, 1, "Simulación");
                    }
                });
            });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.active_tab == 0 {
                    let count = self.selected_components.len();
                    ui.label(match count {
                        0 => "Sin selección de componentes".to_owned(),
                        1 => "1 componente seleccionado".to_owned(),
                        n => format!("{n} componentes seleccionados"),
                    });
                    ui.separator();
                }
                ui.label(&self.status);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(if self.active_tab == 1 {
                        "Modo simulación · copia independiente"
                    } else {
                        "Modo edición"
                    });
                });
            });
        });

        egui::SidePanel::left("components")
            .resizable(true)
            .default_width(275.0)
            .show(ctx, |ui| {
                ui.heading("Componentes");
                if self.active_tab == 1 {
                    ui.label("La simulación usa su propia copia. Cambia a Esquemático para editar el circuito original.");
                    return;
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.search).hint_text("Buscar en catálogo…"),
                );
                let query = self.search.to_lowercase();
                let mut groups: Vec<(String, Vec<(String, Vec<String>)>)> = Vec::new();
                for item in &self.catalog {
                    if query.is_empty()
                        || item.name.to_lowercase().contains(&query)
                        || item.section.to_lowercase().contains(&query)
                        || item.subsection.to_lowercase().contains(&query)
                    {
                        if let Some((last_section, subsections)) = groups.last_mut() {
                            if *last_section == item.section {
                                if let Some((last_subsection, names)) = subsections.last_mut() {
                                    if *last_subsection == item.subsection {
                                        names.push(item.name.clone());
                                        continue;
                                    }
                                }
                                subsections.push((item.subsection.clone(), vec![item.name.clone()]));
                                continue;
                            }
                        }
                        groups.push((
                            item.section.clone(),
                            vec![(item.subsection.clone(), vec![item.name.clone()])],
                        ));
                    }
                }
                egui::ScrollArea::vertical()
                    .id_salt("catalog_scroll")
                    .show(ui, |ui| {
                        for (section, subsections) in groups {
                            ui.push_id(("catalog-section", section.clone()), |ui| {
                                egui::CollapsingHeader::new(&section)
                                    .id_salt(("catalog-section-header", section.clone()))
                                    .default_open(!query.is_empty() || section == "SALIDAS")
                                    .show(ui, |ui| {
                                        for (subsection, names) in subsections {
                                            ui.push_id(("catalog-subsection", subsection.clone()), |ui| {
                                                egui::CollapsingHeader::new(&subsection)
                                                    .id_salt(("catalog-subsection-header", section.clone(), subsection.clone()))
                                                    .default_open(!query.is_empty() || (section == "SALIDAS" && subsection == "LED"))
                                                    .show(ui, |ui| {
                                                        for (index, name) in names.into_iter().enumerate() {
                                                            ui.push_id(("catalog-item", index), |ui| {
                                                            let response = ui.add(
                                                                egui::Button::new(&name)
                                                                    .sense(Sense::click_and_drag()),
                                                            );
                                                            if response.clicked() { self.preview=Some(name.clone());self.placing_kind=None; }
                                                            let lower = name.to_lowercase();
                                                            if lower.contains("osciloscopio") || lower.contains("voltímetro") || lower.contains("amperímetro") {
                                                                response.context_menu(|ui| {
                                                                    if lower.contains("osciloscopio") {
                                                                        if ui.button("Abrir osciloscopio").clicked() {
                                                                            self.show_scope = true;
                                                                            ui.close();
                                                                        }
                                                                    } else if ui.button("Abrir medidores").clicked() {
                                                                        self.show_meter = true;
                                                                        ui.close();
                                                                    }
                                                                });
                                                            }
                                                            if response.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::Grab); }
                                                            });
                                                        }
                                                    });
                                            });
                                        }
                                    });
                            });
                        }
                    });
            });

        egui::SidePanel::right("selection")
            .resizable(true)
            .default_width(230.0)
            .show(ctx, |ui| {
                if self.active_tab==0 {
                    if let Some(name)=&self.preview{
                        if let Some(item)=self.catalog.iter().find(|item|&item.name==name){
                            ui.heading(name);
                            let mut example=Circuit::default();example.place_catalog(name.clone(),Point::default(),self.logic_editor.chip(name));
                            let c=&example.components[0];
                            let (rect,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),(c.chip_height()*68.+32.).max(100.)),Sense::hover());
                            parts::symbol(ui.painter(),c,rect.center(),34.,Color32::WHITE,false);
                            for (pos,label) in c.terminals().iter().zip(c.pin_labels()){
                                let pin=rect.center()+Vec2::new(pos.x as f32,pos.y as f32)*34.;
                                ui.painter().circle_filled(pin,3.,ORANGE);
                                let (offset,align)=parts::pin_label(c,*pos);
                                ui.painter().text(pin+offset,align,label,egui::FontId::proportional(12.),Color32::WHITE);
                            }
                            ui.label(match name.as_str() {
                                "Osciloscopio"=>"Conecta SIG al nodo que quieras medir y REF al retorno. Al iniciar la simulación se abrirá la ventana de la señal.",
                                "Voltímetro"=>"Conecta + y − en paralelo con la pieza que quieres medir.",
                                "Amperímetro"=>"Colócalo sobre un tramo recto para insertarlo en serie, o conecta sus pines en serie con la carga.",
                                _ if c.chip.is_some()=>"Circuito combinacional guardado. Las entradas conservan los nombres de sus canales y Y entrega el resultado.",
                                _=>parts::description(&item.subsection),
                            });
                            if ui.button("Seleccionar para colocar").clicked(){if !self.selected.contains(name){self.selected.push(name.clone());}self.placing_kind=Some(name.clone());}
                            ui.separator();
                        }
                    }
                }
                ui.heading("Seleccionados");
                if self.active_tab == 1 {
                    ui.label("La copia de simulación no permite añadir piezas. Usa Esquemático para editar.");
                    return;
                }
                ui.label("Haz clic en una pieza y luego en la cuadrícula, o arrástrala");
                let mut remove = None;
                egui::ScrollArea::vertical()
                    .max_height(200.0)
                    .show(ui, |ui| {
                        for (i, name) in self.selected.iter().enumerate() {
                            ui.push_id(("selected-item", i), |ui| {
                                ui.horizontal(|ui| {
                                    let r = ui.add(
                                        egui::Button::new(format!("⠿  {name}"))
                                            .sense(Sense::click_and_drag()),
                                    );
                                    r.dnd_set_drag_payload(name.clone());
                                    if r.drag_started() {
                                        self.dragging = Some(name.clone());
                                    }
                                    if r.clicked() {
                                        self.placing_kind = Some(name.clone());
                                        self.status = format!(
                                            "Haz clic en la cuadrícula para colocar {name}"
                                        );
                                    }
                                    if ui.button("Colocar").clicked() {
                                        self.placing_kind = Some(name.clone());
                                        self.status = format!(
                                            "Haz clic en la cuadrícula para colocar {name}"
                                        );
                                    }
                                    if ui.small_button("×").clicked() {
                                        remove = Some(i);
                                    }
                                });
                            });
                        }
                    });
                if let Some(i) = remove {
                    self.selected.remove(i);
                }
            });

        let showing_simulation = self.active_tab == 1 && self.simulation_circuit.is_some();
        if showing_simulation {
            std::mem::swap(&mut self.circuit, self.simulation_circuit.as_mut().unwrap());
        }
        let canvas_bg = if DARK_MODE {
            Color32::from_rgb(29, 34, 42)
        } else {
            BG
        };
        let time = self.simulation_start.elapsed().as_secs_f64();
        if (showing_simulation || self.show_meter || self.show_scope)
            && self.simulation_circuit.is_some()
        {
            let sim = if showing_simulation {
                &self.circuit
            } else {
                self.simulation_circuit.as_ref().unwrap()
            };
            if sim.components.iter().any(|p| p.kind == model::AC_GENERATOR) {
                ctx.request_repaint_after(std::time::Duration::from_millis(33));
            }
        }
        let dc_result = showing_simulation.then(|| dc::measure_at(&self.circuit, time));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(canvas_bg))
            .show(ctx, |ui| {
                let is_simulation_view = self.active_tab == 1;
                if is_simulation_view {
                    ui.horizontal(|ui| {ui.heading("Simulación"); if ui.button("Osciloscopio…").clicked(){self.show_scope=true;} if ui.button("Medidores…").clicked() { self.show_meter = true; }});
                    if let Some(Err(e))=&dc_result{ui.label(e);}
                    ui.label("Esta copia no cambia cuando editas el Esquemático.");
                }
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                pan_canvas(ui,&response,self.hand,&mut self.view_offset);
                let painter = ui.painter_at(rect);
                let center = rect.center();
                if let Some(pointer) = ctx.pointer_hover_pos().filter(|pos| rect.contains(*pos)) {
                    let scroll = ctx.input(|input| input.raw_scroll_delta.y);
                    if scroll != 0.0 {
                        let old_step = self.grid_step * self.zoom;
                        let world_x = (pointer.x - center.x - self.view_offset.x) / old_step;
                        let world_y = (pointer.y - center.y - self.view_offset.y) / old_step;
                        self.zoom = (self.zoom * 2.0_f32.powf(scroll / 480.0)).clamp(0.5, 3.0);
                        let new_step = self.grid_step * self.zoom;
                        self.view_offset = Vec2::new(
                            pointer.x - center.x - world_x * new_step,
                            pointer.y - center.y - world_y * new_step,
                        );
                    }
                }
                let step = self.grid_step * self.zoom;
                let origin = center + self.view_offset;
                if !is_simulation_view && let Some(drag)=&self.component_drag_origin
                    && let Some(pointer)=ctx.pointer_interact_pos() {
                    let center=pointer+drag.pointer_offset;
                    let dx=((center.x-origin.x)/step).round() as i32-drag.anchor_position.x;
                    let dy=((center.y-origin.y)/step).round() as i32-drag.anchor_position.y;
                    drag.apply(&mut self.circuit,dx,dy);
                }
                let x0 = (origin.x - rect.left()).rem_euclid(step);
                let y0 = (origin.y - rect.top()).rem_euclid(step);
                let grid_color = if DARK_MODE {
                    Color32::from_gray(60)
                } else {
                    Color32::from_gray(210)
                };
                if self.grid_style == 0 {
                    let mut x = rect.left() + x0;
                    while x < rect.right() {
                        painter.line_segment(
                            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                            Stroke::new(0.5_f32, grid_color),
                        );
                        x += step;
                    }
                    let mut y = rect.top() + y0;
                    while y < rect.bottom() {
                        painter.line_segment(
                            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                            Stroke::new(0.5_f32, grid_color),
                        );
                        y += step;
                    }
                } else if self.grid_style == 1 {
                    let mut y = rect.top() + y0;
                    while y < rect.bottom() {
                        let mut x = rect.left() + x0;
                        while x < rect.right() {
                            painter.circle_filled(Pos2::new(x, y), 1.25, grid_color);
                            x += step;
                        }
                        y += step;
                    }
                }
                let to_screen = |p: Point| {
                    Pos2::new(origin.x + p.x as f32 * step, origin.y + p.y as f32 * step)
                };
                let mut delete_wire = None;
                let mut wire_interaction = false;
                let mut endpoint_handles = Vec::new();
                let component_pin_points: HashSet<Point> = self
                    .circuit
                    .components
                    .iter()
                    .flat_map(|component|component.terminals())
                    .collect();
                let mut endpoints=HashMap::<Point,usize>::new();
                for wire in &self.circuit.wires {
                    for point in [wire.a,wire.b] {*endpoints.entry(point).or_default()+=1;}
                }
                // A branch endpoint can anchor a vertex in the middle of another wire.
                let junctions:HashSet<_>=self.circuit.wires.iter().flat_map(|w|w.corners.iter().copied()).filter(|p|endpoints.contains_key(p)).collect();
                let grid_at = |pos:Pos2| Point {x:((pos.x-origin.x)/step).round() as i32,y:((pos.y-origin.y)/step).round() as i32};
                let mut tap_target=None;
                let pointer=ctx.pointer_interact_pos().filter(|p| !self.hand && rect.contains(*p));
                for (wire_index, wire) in self.circuit.wires.iter_mut().enumerate() {
                    let wire_color = Color32::from_rgb(wire.color[0], wire.color[1], wire.color[2]);
                    let path = wire.path();
                    for (segment_index, segment) in path.windows(2).enumerate() {
                        let a = to_screen(segment[0]);
                        let b = to_screen(segment[1]);
                        if !is_simulation_view && self.selected_wire == Some(wire_index) {
                            painter.line_segment([a, b], Stroke::new(6.0_f32, ORANGE));
                        }
                        painter.line_segment([a, b], Stroke::new(3.0_f32, wire_color));
                        if is_simulation_view {
                            continue;
                        }
                        if self.wire_mode {
                            if let Some(pos)=pointer {
                                let point=grid_at(pos);
                                if model::on_segment(point,segment[0],segment[1]) && Rect::from_two_pos(a,b).expand(9.).contains(pos) {
                                    tap_target=Some(point);
                                }
                            }
                            continue;
                        }
                        if self.placing_kind.as_deref()==Some("Amperímetro") || self.dragging.as_deref()==Some("Amperímetro") { continue; }
                        let hit_rect = Rect::from_two_pos(a, b).expand(9.0);
                        let segment_response = ui.interact(
                            hit_rect,
                            ui.id().with(("wire", wire_index, segment_index)),
                            Sense::click_and_drag(),
                        );
                        wire_interaction |=
                            segment_response.hovered() && ctx.input(|i| i.pointer.primary_down());
                        if segment_response.clicked() || segment_response.drag_started() {
                            self.selected_wire = Some(wire_index);
                            wire_interaction = true;
                        }
                        if segment_response.drag_started() {
                            wire_interaction = true;
                            if let Some(pointer) = ctx.pointer_interact_pos() {
                                let original = wire.clone();
                                let pinned_points = original
                                    .path()
                                    .into_iter()
                                    .filter(|point| {
                                        component_pin_points.contains(point) || junctions.contains(point)
                                            || endpoints.get(point).copied().unwrap_or(0) > 1
                                    })
                                    .collect();
                                self.wire_drag_origin = Some(WireDragOrigin {
                                    index: wire_index,
                                    pointer_origin: pointer,
                                    original,
                                    pinned_points,
                                });
                            }
                        }
                        if self.wire_start.is_none() {
                            segment_response.context_menu(|ui| {
                                ui.label("Editar cable");
                                for (name, color) in [
                                    ("Azul", [46, 111, 216]),
                                    ("Naranja", [242, 107, 29]),
                                    ("Verde", [46, 163, 111]),
                                ] {
                                    if ui.selectable_label(wire.color == color, name).clicked() {
                                        wire.color = color;
                                        ui.close();
                                    }
                                }
                                if ui.button("Eliminar cable").clicked() {
                                    delete_wire = Some(wire_index);
                                    ui.close();
                                }
                            });
                        }
                    }
                    if !is_simulation_view {
                        endpoint_handles.push((wire_index, true, wire.a));
                        endpoint_handles.push((wire_index, false, wire.b));
                    }
                }
                if let Some(drag) = &self.wire_drag_origin {
                    wire_interaction = true;
                    if let (Some(pointer), Some(wire)) = (
                        ctx.pointer_interact_pos(),
                        self.circuit.wires.get_mut(drag.index),
                    ) {
                        let dx = ((pointer.x - drag.pointer_origin.x) / step).round() as i32;
                        let dy = ((pointer.y - drag.pointer_origin.y) / step).round() as i32;
                        *wire = drag.original.clone();
                        wire.translate(dx, dy);
                        if drag.pinned_points.contains(&drag.original.a) {
                            wire.a = drag.original.a;
                        }
                        if drag.pinned_points.contains(&drag.original.b) {
                            wire.b = drag.original.b;
                        }
                        for (corner, original_corner) in
                            wire.corners.iter_mut().zip(&drag.original.corners)
                        {
                            if drag.pinned_points.contains(original_corner) {
                                *corner = *original_corner;
                            }
                        }
                        if drag.original.corners.is_empty()
                            && drag.pinned_points.contains(&drag.original.a)
                            && drag.pinned_points.contains(&drag.original.b)
                        {
                            if drag.original.a.y == drag.original.b.y && dy != 0 {
                                wire.corners = vec![
                                    Point {
                                        x: drag.original.a.x,
                                        y: drag.original.a.y + dy,
                                    },
                                    Point {
                                        x: drag.original.b.x,
                                        y: drag.original.b.y + dy,
                                    },
                                ];
                            } else if drag.original.a.x == drag.original.b.x && dx != 0 {
                                wire.corners = vec![
                                    Point {
                                        x: drag.original.a.x + dx,
                                        y: drag.original.a.y,
                                    },
                                    Point {
                                        x: drag.original.b.x + dx,
                                        y: drag.original.b.y,
                                    },
                                ];
                            }
                        }
                        wire.keep_orthogonal();
                    }
                }
                if ctx.input(|i| i.pointer.primary_released()) {
                    self.wire_drag_origin = None;
                }
                if let Some(index) = delete_wire {
                    if index < self.circuit.wires.len() {
                        self.circuit.wires.remove(index);
                    }
                    self.selected_wire = None;
                    self.wire_drag_origin = None;
                }
                for wire in &self.circuit.wires {
                    let endpoint_color = if DARK_MODE { Color32::LIGHT_GRAY } else { DARK };
                    painter.circle_filled(to_screen(wire.a), 5.0, endpoint_color);
                    painter.circle_filled(to_screen(wire.b), 5.0, endpoint_color);
                }
                let led_states = simulation::led_states(&self.circuit);
                let mut delete_id = None;
                let mut clicked_terminal = None;
                let mut terminal_positions = Vec::new();
                let mut moved_terminals = Vec::new();
                let mut started_wire_this_frame = false;
                let mut wire_endpoint_clicked_for_route = false;
                let mut start_drag=None;
                let mut component_interaction = false;
                for c in self.circuit.components.iter_mut() {
                    let p = to_screen(c.pos);
                    let half=c.half_size(step);
                    let shape = Rect::from_center_size(p, half * 2.0);
                    let res = ui.interact(shape, ui.id().with(c.id), Sense::click_and_drag());
                    let old_pins = c.terminals();
                    component_interaction |= res.clicked() || res.drag_started() || res.dragged();
                    if !is_simulation_view && !self.wire_mode && res.clicked() {
                        self.selected_wire = None;
                        if !self.selected_components.contains(&c.id) {
                            self.selected_components.clear();
                            self.selected_components.insert(c.id);
                        }
                    }
                    if !is_simulation_view && !self.wire_mode && res.drag_started() {
                        if let Some(pointer) = ctx.pointer_interact_pos() {
                            if !self.selected_components.contains(&c.id) {
                                self.selected_components.clear();
                                self.selected_components.insert(c.id);
                            }
                            self.selected_wire = None;
                            self.wire_drag_origin = None;
                            start_drag=Some((c.pos,p-pointer));
                        }
                    }
                    let kind = c.kind.to_lowercase();
                    let is_led = kind.starts_with("led ");
                    let is_switch = kind.starts_with("interruptor") || kind.starts_with("pulsador");
                    let readings = dc_result.as_ref().and_then(|r| r.as_ref().ok());
                    let current = readings.and_then(|r|r.amps.get(&c.id)).copied();
                    let active = if is_led {
                        is_simulation_view && current.map_or_else(|| led_states.get(&c.id)==Some(&true), |i| i > 1e-7)
                    } else if kind.starts_with("relevador") {
                        readings.is_some_and(|r|r.relays.contains(&c.id))
                    } else {
                        c.enabled
                    };
                    let digital=c.chip.is_some() || logic::gate_name(&c.kind).is_some();
                    let high=digital && readings.and_then(|r|r.volts.get(&c.id)).is_some_and(|v|*v>=2.5);
                    parts::symbol(&painter,c,p,step,if high{GREEN}else{Color32::LIGHT_GRAY},active);
                    if self.show_direction && let Some(i) = current.filter(|i|i.abs()>1e-9) {
                        let (a,b)=c.pins();
                        let axis=(to_screen(b)-to_screen(a)).normalized();
                        let side=Vec2::new(-axis.y,axis.x);
                        let arrow=axis*(i.signum() as f32)*step*0.75;
                        painter.arrow(p+side*step*0.72-arrow*0.5, arrow, Stroke::new(1.8_f32,GREEN));
                    }
                    if !is_simulation_view && self.selected_components.contains(&c.id) {
                        painter.rect_stroke(
                            shape.expand(3.0),
                            7.0,
                            Stroke::new(2.0_f32, ORANGE),
                            egui::StrokeKind::Outside,
                        );
                    }
                    for (pin_index, pin) in old_pins.iter().copied().enumerate() {
                        let pin_pos = to_screen(pin);
                        let pin_color = if self.wire_start == Some(pin) {
                            ORANGE
                        } else if self.wire_mode {
                            GREEN
                        } else if DARK_MODE {
                            Color32::LIGHT_GRAY
                        } else {
                            DARK
                        };
                        painter.circle_filled(pin_pos, 5.0, pin_color);
                        let (offset,align)=parts::pin_label(c,pin);
                        painter.text(pin_pos+offset,align,c.pin_labels()[pin_index],egui::FontId::proportional(11.),Color32::WHITE);
                        terminal_positions.push((pin, pin_pos));
                        let hit = Rect::from_center_size(pin_pos, Vec2::splat(24.0));
                        let cable_endpoint_owns_pin = endpoint_handles
                            .iter()
                            .any(|(_, _, endpoint)| *endpoint == pin);
                        let pin_response = if is_simulation_view || cable_endpoint_owns_pin {
                            None
                        } else {
                            Some(ui.interact(
                                hit,
                                ui.id().with((c.id, "terminal", pin_index)),
                                Sense::click_and_drag(),
                            ))
                        };
                        if let Some(pin_response) = pin_response {
                            if pin_response.drag_started() && !self.wire_mode {
                                self.wire_mode = true;
                                self.wire_mode_auto = true;
                                self.wire_start = Some(pin);
                                self.wire_points.clear();
                                self.wire_dragging = true;
                                started_wire_this_frame = true;
                                self.status = "Arrastra el cable hasta otro terminal".into();
                            } else if pin_response.drag_started() && self.wire_start.is_none() {
                                self.wire_start = Some(pin);
                                self.wire_points.clear();
                                self.wire_dragging = true;
                                started_wire_this_frame = true;
                            } else if pin_response.clicked() {
                                if !self.wire_mode {
                                    self.wire_mode = true;
                                    self.wire_mode_auto = true;
                                    self.wire_start = Some(pin);
                                    self.wire_points.clear();
                                    started_wire_this_frame = true;
                                    self.status =
                                        "Elige otro terminal para completar el cable".into();
                                } else {
                                    clicked_terminal = Some(pin);
                                }
                            }
                        }
                    }
                    let mut caption = c.label.clone();
                    if let Some(error)=readings.and_then(|r|r.meter_errors.get(&c.id)) {
                        caption.push_str(&format!("  {error}"));
                    }
                    if model::is_resistor(&c.kind) {caption.push_str(&format!("  {} Ω",c.value));}
                    if (kind == "voltímetro" || (self.show_voltage && kind != "amperímetro")) && let Some(v)=readings.and_then(|r|r.volts.get(&c.id)) {
                        caption.push_str(&format!("  {v:.4} V"));
                    }
                    if (kind == "amperímetro" || (self.show_current && kind != "voltímetro")) && let Some(i)=current {
                        caption.push_str(&format!("  {:.3} mA",i*1000.));
                    }
                    painter.text(
                        match c.rotation%360{0=>shape.center_top()-Vec2::new(0.,6.),180=>shape.center_bottom()+Vec2::new(0.,14.),90=>shape.right_center()+Vec2::new(12.,0.),_=>shape.left_center()-Vec2::new(12.,0.)},
                        match c.rotation%360{0=>egui::Align2::CENTER_BOTTOM,180=>egui::Align2::CENTER_TOP,90=>egui::Align2::LEFT_CENTER,_=>egui::Align2::RIGHT_CENTER},
                        caption,
                        egui::FontId::proportional((12.0 * self.zoom).clamp(8.0, 18.0)),
                        Color32::WHITE,
                    );
                    if is_simulation_view && kind.contains("momentáneo") {
                        let pressed = res.is_pointer_button_down_on();
                        if c.enabled != pressed { c.enabled = pressed; ctx.request_repaint(); }
                    } else if is_simulation_view && is_switch && res.clicked() {
                        c.enabled = !c.enabled;
                        ctx.request_repaint();
                    }
                    if !is_simulation_view && self.wire_start.is_none() {
                        res.context_menu(|ui| {
                            if ui.button("Editar propiedades…").clicked(){self.edit=Some(PartEdit{id:c.id,name:c.label.clone(),value:c.value.to_string(),led_color:is_led.then_some(c.led_color),control_ohms:kind.starts_with("relevador").then(||c.control_ohms.unwrap_or(400.).to_string()),ac:(c.kind==model::AC_GENERATOR).then(||{let a=c.ac.unwrap_or_default();(a.hz.to_string(),a.waveform)})});ui.close();}
                            if is_switch {
                                ui.label("El interruptor se controla en modo Simulación");
                            }
                            if ui.button("Rotar 90° ↻").clicked() {
                                let old_pins = c.terminals();
                                c.rotate_clockwise();
                                moved_terminals.push((old_pins, c.terminals()));
                                self.status = format!("{} rotado a {}°", c.label, c.rotation);
                                ui.close();
                            }
                            if ui.button("Eliminar componente").clicked() {
                                delete_id = Some(c.id);
                                ui.close();
                            }
                        });
                    } else if is_simulation_view && is_switch {
                        res.context_menu(|ui| {
                            ui.checkbox(&mut c.enabled, "Cerrado / encendido");
                        });
                    }
                }
                if !self.hand && !is_simulation_view && !self.wire_mode {
                    if response.drag_started() && !component_interaction && !wire_interaction {
                        if let Some(pointer) = ctx.pointer_interact_pos() {
                            self.selection_box = Some((pointer, pointer));
                        }
                    }
                    if let (Some((start, _)), Some(pointer)) =
                        (self.selection_box, ctx.pointer_interact_pos())
                    {
                        self.selection_box = Some((start, pointer));
                    }
                    if let Some((start, end)) = self.selection_box {
                        let selection_rect = Rect::from_two_pos(start, end);
                        painter.rect_filled(
                            selection_rect,
                            0.0,
                            Color32::from_rgba_unmultiplied(242, 107, 29, 35),
                        );
                        painter.rect_stroke(
                            selection_rect,
                            0.0,
                            Stroke::new(1.5_f32, ORANGE),
                            egui::StrokeKind::Inside,
                        );
                        if ctx.input(|input| input.pointer.primary_released()) {
                            self.selected_components = self
                                .circuit
                                .components
                                .iter()
                                .filter_map(|component| {
                                    let center = to_screen(component.pos);
                                    let half=component.half_size(step);
                                    Rect::from_center_size(center, half * 2.0)
                                        .intersects(selection_rect)
                                        .then_some(component.id)
                                })
                                .collect();
                            self.selected_wire = None;
                            self.selection_box = None;
                            self.status.clear();
                        }
                    } else if response.clicked()
                        && !component_interaction
                        && !wire_interaction
                    {
                        self.selected_components.clear();
                        self.selected_wire = None;
                    }
                }
                terminal_positions.clear();
                for component in &self.circuit.components {
                    for pin in component.terminals() {
                        terminal_positions.push((pin, to_screen(pin)));
                    }
                }
                for (wire_index, is_a, point) in endpoint_handles {
                    let pos = to_screen(point);
                    painter.circle_filled(pos, 5.5, Color32::LIGHT_GRAY);
                    let response = ui.interact(
                        Rect::from_center_size(pos, Vec2::splat(24.0)),
                        ui.id().with(("wire-terminal", wire_index, is_a)),
                        Sense::click_and_drag(),
                    );
                    wire_interaction |=
                        response.hovered() && ctx.input(|i| i.pointer.primary_down());
                    if response.clicked() || response.drag_started() {
                        self.selected_wire = Some(wire_index);
                        wire_interaction = true;
                    }
                    if response.clicked() && self.wire_mode {
                        if let Some(start) = self.wire_start {
                            if start != point {
                                clicked_terminal = Some(point);
                                wire_endpoint_clicked_for_route = true;
                            }
                        } else {
                            self.wire_start = Some(point);
                            self.wire_points.clear();
                            started_wire_this_frame = true;
                            self.status = "Cable iniciado desde un terminal de cable".into();
                        }
                    }
                    if response.drag_started() && self.wire_mode && self.wire_start.is_none() {
                        self.wire_start=Some(point);
                        self.wire_dragging=true;
                        self.wire_points.clear();
                    } else if response.drag_started() && !self.wire_mode {
                        if let Some(wire) = self.circuit.wires.get(wire_index) {
                            self.wire_endpoint_drag_origin = Some(WireEndpointDragOrigin {
                                index: wire_index,
                                is_a,
                                original: wire.clone(),
                                anchored_to_component: component_pin_points.contains(&point),
                            });
                        }
                    }
                }
                if let Some(tap)=tap_target {
                    terminal_positions.push((tap,to_screen(tap)));
                    painter.circle_stroke(to_screen(tap),7.,Stroke::new(2.0_f32,GREEN));
                    if self.wire_mode && ctx.input(|i| i.pointer.primary_clicked()) && clicked_terminal.is_none() {
                        clicked_terminal=Some(tap);
                        wire_endpoint_clicked_for_route=true;
                    }
                    if self.wire_mode && self.wire_start.is_none() && ctx.input(|i|i.pointer.primary_pressed()) {
                        self.wire_start=Some(tap);
                        self.wire_points.clear();
                        self.wire_dragging=true;
                        started_wire_this_frame=true;
                    }
                }
                let snap_endpoint = |pos: Pos2| {
                    let nearest = terminal_positions
                        .iter()
                        .min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos)));
                    if let Some((pin, _)) =
                        nearest.filter(|(_, p)| p.distance(pos) <= (step * 0.45).max(14.0))
                    {
                        *pin
                    } else {
                        Point {
                            x: ((pos.x - origin.x) / step).round() as i32,
                            y: ((pos.y - origin.y) / step).round() as i32,
                        }
                    }
                };
                if let Some(drag) = &self.wire_endpoint_drag_origin {
                    if let (Some(pointer), Some(wire)) = (
                        ctx.pointer_interact_pos(),
                        self.circuit.wires.get_mut(drag.index),
                    ) {
                        let mut updated = drag.original.clone();
                        let point = if drag.anchored_to_component {
                            terminal_positions
                                .iter()
                                .min_by(|a, b| {
                                    a.1.distance(pointer).total_cmp(&b.1.distance(pointer))
                                })
                                .filter(|(_, pin_pos)| {
                                    pin_pos.distance(pointer) <= (step * 0.45).max(14.0)
                                })
                                .map(|(pin, _)| *pin)
                                .unwrap_or(if drag.is_a {
                                    drag.original.a
                                } else {
                                    drag.original.b
                                })
                        } else {
                            snap_endpoint(pointer)
                        };
                        if drag.is_a {
                            updated.a = point;
                        } else {
                            updated.b = point;
                        }
                        updated.keep_orthogonal();
                        *wire = updated;
                        wire_interaction = true;
                    }
                }
                if let Some((pos,offset))=start_drag {
                    self.component_drag_origin=Some(ComponentDragOrigin::new(&self.circuit,&self.selected_components,pos,offset));
                    self.wire_endpoint_drag_origin=None;
                }
                if self.component_drag_origin.is_none() {
                    for (old_pins, new_pins) in moved_terminals {
                        for wire in &mut self.circuit.wires {
                            for end in [&mut wire.a,&mut wire.b]{if let Some(i)=old_pins.iter().position(|p|p==end){*end=new_pins[i];}}
                            wire.keep_orthogonal();
                        }
                    }
                }
                if ctx.input(|i| i.pointer.primary_released()) {
                    if let Some(drag)=self.wire_endpoint_drag_origin.take() {
                        if let Some(wire)=self.circuit.wires.get(drag.index) {
                            let end=if drag.is_a {wire.a} else {wire.b};
                            self.circuit.tap_wire(end,Some(drag.index));
                        }
                    }
                    self.component_drag_origin = None;
                }
                if let Some(id) = delete_id {
                    if let Some(component) = self.circuit.components.iter().find(|c| c.id == id) {
                        let pins=component.terminals();
                        self.circuit.wires.retain(|w|!pins.contains(&w.a)&&!pins.contains(&w.b));
                    }
                    self.circuit.components.retain(|c| c.id != id);
                    self.selected_components.remove(&id);
                }
                let pointer_pos = ctx.pointer_interact_pos().filter(|_|!self.hand);
                let right_clicked = ctx.input(|i| i.pointer.secondary_clicked());
                let grid_click = ctx.input(|i| i.pointer.primary_clicked())
                    && pointer_pos.is_some_and(|pos| rect.contains(pos));
                let mut wire_completed_this_frame = false;
                let point_at = |pos: Pos2| {
                    terminal_positions
                        .iter()
                        .filter(|(_, pin_pos)| pin_pos.distance(pos) <= 14.0)
                        .min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos)))
                        .map(|(pin, _)| *pin)
                        .unwrap_or(Point {
                            x: ((pos.x - origin.x) / step).round() as i32,
                            y: ((pos.y - origin.y) / step).round() as i32,
                        })
                };
                if self.wire_start.is_some() && right_clicked && !is_simulation_view {
                    let start = self.wire_start.unwrap();
                    let end = pointer_pos
                        .filter(|pos| rect.contains(*pos))
                        .map(point_at)
                        .or_else(|| self.wire_points.last().copied())
                        .unwrap_or(start);
                    if start != end {
                        self.commit_wire(start, end, self.wire_points.clone());
                    } else {
                        self.wire_start = None;
                        self.wire_points.clear();
                        self.wire_dragging = false;
                        if self.wire_mode_auto {
                            self.wire_mode = false;
                            self.wire_mode_auto = false;
                        }
                    }
                    self.status = "Cable terminado con clic derecho".into();
                    wire_completed_this_frame = true;
                } else if self.wire_dragging && ctx.input(|i| i.pointer.primary_released()) {
                    if let (Some(start), Some(pos)) = (
                        self.wire_start,
                        pointer_pos.filter(|pos| rect.contains(*pos)),
                    ) {
                        let end = clicked_terminal.or_else(|| {
                            terminal_positions
                                .iter()
                                .min_by(|a, b| a.1.distance(pos).total_cmp(&b.1.distance(pos)))
                                .filter(|(_, pin_pos)| pin_pos.distance(pos) <= 14.0)
                                .map(|(pin, _)| *pin)
                        });
                        if let Some(end) = end.filter(|end| *end != start) {
                            self.commit_wire(start, end, self.wire_points.clone());
                            wire_completed_this_frame = true;
                        } else {
                            let point = point_at(pos);
                            let last = self.wire_points.last().copied().unwrap_or(start);
                            if point != last {
                                self.wire_points.extend(model::orthogonal_corners(last, point));
                                if self.wire_points.last().copied() != Some(point) {
                                    self.wire_points.push(point);
                                }
                            }
                            self.status = "Esquina añadida; conecta un pin o pulsa el botón derecho".into();
                        }
                    }
                    self.wire_dragging = false;
                } else if (!wire_interaction || wire_endpoint_clicked_for_route)
                    && !started_wire_this_frame
                    && !self.wire_dragging
                    && self.wire_mode
                {
                    if let Some(point) = clicked_terminal {
                        if let Some(start) = self.wire_start {
                            if start != point {
                                self.commit_wire(start, point, self.wire_points.clone());
                                wire_completed_this_frame = true;
                            }
                        } else {
                            self.wire_start = Some(point);
                            self.wire_points.clear();
                            self.status =
                                "Cable iniciado; añade esquinas o selecciona otro pin".into();
                        }
                    } else if grid_click {
                        if let Some(pos) = pointer_pos {
                            let point = point_at(pos);
                            if let Some(start) = self.wire_start {
                                let last = self.wire_points.last().copied().unwrap_or(start);
                                self.wire_points
                                    .extend(model::orthogonal_corners(last, point));
                                if self.wire_points.last().copied() != Some(point) {
                                    self.wire_points.push(point);
                                }
                                self.status =
                                    "Esquina añadida; conecta un pin o pulsa el botón derecho".into();
                            } else {
                                self.wire_start = Some(point);
                                self.wire_points.clear();
                                self.status =
                                    "Cable iniciado; añade esquinas y termina sobre un pin o con clic derecho".into();
                            }
                        }
                    }
                }
                let released_on_grid = ctx.input(|i| i.pointer.primary_released())
                    && pointer_pos.is_some_and(|pos| rect.contains(pos));
                let placement_payload = if is_simulation_view || self.hand {
                    None
                } else {
                    response.dnd_release_payload::<String>()
                };
                if let Some(kind) = placement_payload {
                    let p = pointer_pos.unwrap_or(origin);
                    let pos = Point {
                        x: ((p.x - origin.x) / step).round() as i32,
                        y: ((p.y - origin.y) / step).round() as i32,
                    };
                    self.circuit.place_catalog((*kind).clone(),pos,self.logic_editor.chip(&kind));
                    self.status = format!("{} colocado", kind);
                    self.dragging = None;
                    self.placing_kind = None;
                } else if (released_on_grid || grid_click)
                    && !is_simulation_view
                    && !self.wire_mode
                    && !wire_completed_this_frame
                    && !wire_interaction
                {
                    if let Some(kind) = self.dragging.take().or_else(|| self.placing_kind.take()) {
                        let p = pointer_pos.unwrap_or(origin);
                        let pos = Point {
                            x: ((p.x - origin.x) / step).round() as i32,
                            y: ((p.y - origin.y) / step).round() as i32,
                        };
                        self.circuit.place_catalog(kind.clone(),pos,self.logic_editor.chip(&kind));
                        self.status = format!("{kind} colocado");
                        self.dragging = None;
                        self.placing_kind = None;
                    }
                }
                if ctx.input(|i| i.pointer.primary_released()) && !released_on_grid {
                    self.dragging = None;
                }
                if let Some(start) = self.wire_start {
                    let start_pos = to_screen(start);
                    painter.circle_filled(start_pos, 7.0, ORANGE);
                    let color = Color32::from_rgb(
                        self.wire_color[0],
                        self.wire_color[1],
                        self.wire_color[2],
                    );
                    let mut preview = vec![start];
                    preview.extend(self.wire_points.iter().copied());
                    for segment in preview.windows(2) {
                        painter.line_segment(
                            [to_screen(segment[0]), to_screen(segment[1])],
                            Stroke::new(3.0_f32, color),
                        );
                    }
                    if let Some(pointer) = pointer_pos.filter(|pos| rect.contains(*pos)) {
                        let cursor = point_at(pointer);
                        let last = preview.last().copied().unwrap_or(start);
                        let mut segment = vec![last];
                        segment.extend(model::orthogonal_corners(last, cursor));
                        segment.push(cursor);
                        for pair in segment.windows(2) {
                            painter.line_segment(
                                [to_screen(pair[0]), to_screen(pair[1])],
                                Stroke::new(2.0_f32, color),
                            );
                        }
                    }
                }
                if self.circuit.components.is_empty() {
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        if is_simulation_view {
                            "La copia de simulación no contiene componentes"
                        } else {
                            "Haz clic en un componente del catálogo y luego en la cuadrícula"
                        },
                        egui::FontId::proportional(18.0),
                        if DARK_MODE {
                            Color32::from_gray(175)
                        } else {
                            Color32::from_gray(110)
                        },
                    );
                }
            });
        if showing_simulation {
            std::mem::swap(&mut self.circuit, self.simulation_circuit.as_mut().unwrap());
        }

        if let Some(PartEdit {
            id,
            name,
            value,
            led_color,
            control_ohms,
            ac,
        }) = &mut self.edit
        {
            let mut close = false;
            egui::Window::new("Propiedades de la pieza")
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label("Nombre");
                    ui.text_edit_singleline(name);
                    if let Some(color) = led_color.as_mut() {
                        ui.horizontal(|ui| {
                            ui.label("Color del LED");
                            ui.color_edit_button_srgb(color);
                        });
                    }
                    let relay = self
                        .circuit
                        .components
                        .iter()
                        .any(|c| c.id == *id && c.kind.starts_with("Relevador"));
                    ui.label(if ac.is_some() {"Amplitud (V pico)"} else if relay {
                        "Tensión de actuación (V)"
                    } else {
                        "Valor"
                    });
                    let field = ui.text_edit_singleline(value);
                    let parsed = value
                        .trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite());
                    let mut settings=None;
                    if let Some((hz,wave))=ac {
                        ui.label("Frecuencia (Hz)");
                        ui.text_edit_singleline(hz);
                        ui.horizontal(|ui|{
                            for (variant,label) in [(model::Waveform::Senoidal,"Senoidal"),(model::Waveform::Cuadrada,"Cuadrada"),(model::Waveform::Triangular,"Triangular")] {ui.selectable_value(wave,variant,label);}
                        });
                        if let Ok(hz)=hz.trim().replace(',',".").parse::<f64>() && hz.is_finite() && hz>0. {
                            settings=Some(model::AcSettings{hz,waveform:*wave});
                        }
                    }
                    let resistance=control_ohms.as_mut().and_then(|s|{
                        ui.label("Resistencia de control (Ω)");ui.text_edit_singleline(s);
                        s.trim().replace(',',".").parse::<f64>().ok().filter(|r|r.is_finite() && *r>0.)
                    });
                    let valid = (!relay || (resistance.is_some() && parsed.is_some_and(|v|v>0.))) && parsed.is_some() && !name.trim().is_empty() && (ac.is_none() || (settings.is_some() && parsed.is_some_and(|v|v>=0.)));
                    if !valid {
                        ui.label(if ac.is_some() {"Escribe un nombre, una amplitud de al menos 0 V y una frecuencia positiva."}else{"Escribe un nombre y un número finito."});
                    }
                    if ui
                        .add_enabled(valid, egui::Button::new("Aplicar"))
                        .clicked()
                        || valid
                            && field.lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    {
                        if let Some(c) = self.circuit.components.iter_mut().find(|c| c.id == *id) {
                            c.label = name.trim().into();
                            c.value = parsed.unwrap();
                            c.ac=settings; c.control_ohms=resistance;
                            if let Some(color) = led_color {
                                c.led_color = *color;
                            }
                        }
                        close = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        close = true;
                    }
                });
            if close {
                self.edit = None;
            }
        }
        if self.show_scope {
            self.scope.show(
                ctx,
                self.simulation_circuit.as_ref(),
                time,
                &mut self.show_scope,
            );
        }
        if self.show_meter {
            egui::Window::new("Medidores")
                .open(&mut self.show_meter)
                .default_size([280.0, 160.0])
                .show(ctx, |ui| {
                    if let Some(sim) = &self.simulation_circuit {
                        match dc::measure_at(sim, time) {
                            Ok(readings) => {
                                for (kind, unit, values) in [
                                    ("Voltímetro", "V", &readings.volts),
                                    ("Amperímetro", "A", &readings.amps),
                                ] {
                                    ui.heading(kind);
                                    let mut found = false;
                                    for c in sim.components.iter().filter(|c| c.kind == kind) {
                                        if let Some(error) = readings.meter_errors.get(&c.id) {
                                            ui.label(format!("{}   {error}", c.label));
                                            found = true;
                                        } else if let Some(value) = values.get(&c.id) {
                                            ui.label(format!("{}   {value:.6} {unit}", c.label));
                                            found = true;
                                        }
                                    }
                                    if !found {
                                        ui.label("Sin instrumento conectado");
                                    }
                                }
                            }
                            Err(e) => {
                                ui.label(e);
                            }
                        }
                    } else {
                        ui.label("Inicia la simulación con un medidor conectado.");
                    }
                });
        }
        let pointer_down = ctx.input(|i| i.pointer.primary_down());
        if self.active_tab != 1 && self.circuit != editor_circuit_before {
            if !self.undo_gesture_open {
                self.undo_history.push(editor_circuit_before);
                if self.undo_history.len() > 100 {
                    self.undo_history.remove(0);
                }
            }
            self.undo_gesture_open = pointer_down;
        } else if !pointer_down {
            self.undo_gesture_open = false;
        }
    }
}

fn pan_canvas(ui: &mut egui::Ui, surface: &egui::Response, hand: bool, offset: &mut Vec2) {
    let dragging = surface.dragged_by(egui::PointerButton::Middle)
        || hand && surface.dragged_by(egui::PointerButton::Primary);
    if dragging {
        *offset += ui.input(|i| i.pointer.delta());
    }
    if hand {
        if surface.hovered() || dragging {
            ui.ctx().set_cursor_icon(if dragging {
                egui::CursorIcon::Grabbing
            } else {
                egui::CursorIcon::Grab
            });
        }
        // Keep the canvas response active while preventing hits on parts drawn above it.
        ui.disable();
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([960.0, 640.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Simulador electrónico",
        options,
        Box::new(|_cc| Ok(Box::new(SimulatorApp::default()))),
    )
}

#[cfg(test)]
mod wiring_tests {
    use super::*;

    #[test]
    fn routing_across_a_wire_only_joins_at_a_chosen_endpoint() {
        let mut app = SimulatorApp::default();
        let p = |x, y| Point { x, y };
        app.commit_wire(p(-4, 0), p(4, 0), vec![]);
        app.commit_wire(p(0, -4), p(0, 4), vec![]);
        assert!(
            app.circuit
                .wires
                .iter()
                .all(|w| !w.path().contains(&p(0, 0)))
        );
        app.commit_wire(p(2, 0), p(0, 2), vec![p(2, 2)]);
        assert!(app.circuit.wires[0].corners.contains(&p(2, 0)));
        assert!(app.circuit.wires[1].corners.contains(&p(0, 2)));
        assert!(
            app.circuit
                .wires
                .iter()
                .all(|w| !w.path().contains(&p(0, 0)))
        );
    }
    #[test]
    fn dragging_the_divider_moves_taps_and_preserves_probe_voltage() {
        let original = scope::divider_example();
        for selected in [HashSet::from([1, 2, 3, 4]), HashSet::from([4])] {
            let mut circuit = original.clone();
            let drag = ComponentDragOrigin::new(&circuit, &selected, Point::default(), Vec2::ZERO);
            for (dx, dy) in [(3, 2), (-8, -4), (0, 0)] {
                drag.apply(&mut circuit, dx, dy);
                for (before, after) in original.components.iter().zip(&circuit.components) {
                    let expected = if selected.contains(&before.id) {
                        Point {
                            x: before.pos.x + dx,
                            y: before.pos.y + dy,
                        }
                    } else {
                        before.pos
                    };
                    assert_eq!(after.pos, expected);
                }
                if selected.len() == 4 {
                    for (before, after) in original.wires.iter().zip(&circuit.wires) {
                        let mut expected = before.clone();
                        expected.translate(dx, dy);
                        assert_eq!(*after, expected);
                    }
                }
                let readings = dc::measure_at(&circuit, 1. / 240.).unwrap();
                assert!((readings.volts[&4] - 2.5).abs() < 1e-8);
            }
        }
    }
}
