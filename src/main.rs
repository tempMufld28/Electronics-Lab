mod app_icon;
mod dc;
mod gate_symbol;
mod i18n;
mod logic;
mod model;
mod parts;
mod scope;
mod settings;
mod shortcuts;
mod simulation;
mod storage;
mod theme;
mod ui_chrome;
mod updater;

use crate::i18n::{Language, Text, translate_catalog_description, translate_catalog_section};
use crate::settings::{AppSettings, CircuitKind};
use crate::shortcuts::{ShortcutAction, detect_shortcuts, shortcut_hint};
use crate::theme::{ThemeId, ThemePalette};
use crate::ui_chrome::{
    ChromeView, CloseConfirmAction, SettingsModalAction, SetupWizardAction, SetupWizardState,
    TitleBarAction, TitleBarProps, UpdateBannerAction, UpdateModalAction,
};
use crate::updater::{TRACKED_BRANCH, UpdateChecker, UpdateStatus};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Layout, Margin, Pos2,
    Rect, RichText, Sense, Stroke, StrokeKind, Vec2, ViewportCommand,
};
use image::{ImageFormat, Rgb, RgbImage};
use model::{Circuit, Point};
use std::collections::{HashMap, HashSet};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CATALOG: &str = include_str!("../lista_componentes_menu.txt");
const WIRE_BLUE: [u8; 3] = [46, 111, 216];
const WIRE_ORANGE: [u8; 3] = [242, 107, 29];
const WIRE_GREEN: [u8; 3] = [46, 163, 111];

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
    settings: AppSettings,
    lang: Language,
    theme: ThemeId,
    app_logo: Option<egui::TextureHandle>,
    logo_loaded: bool,
    setup_wizard: SetupWizardState,
    update_checker: UpdateChecker,
    show_settings_modal: bool,
    show_about_modal: bool,
    show_update_modal: bool,
    show_shortcuts_modal: bool,
    show_close_confirm: bool,
    allow_close: bool,
    last_window_title: String,

    main_menu: bool,
    circuit: Circuit,
    saved_circuit: Circuit,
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
    redo_history: Vec<Circuit>,
    undo_gesture_open: bool,
    grid_style: u8,
    working_dir: Option<PathBuf>,
    component_drag_origin: Option<ComponentDragOrigin>,
    selection_box: Option<(Pos2, Pos2)>,
    grid_step: f32,
    zoom: f32,
    view_offset: Vec2,
    hand: bool,
    status: String,
    file_path: Option<PathBuf>,
    show_scope: bool,
    scope: scope::Scope,
    simulation_start: Instant,
    show_meter: bool,
    logic_editor: logic::Editor,
    in_logic: bool,
}

impl Default for SimulatorApp {
    fn default() -> Self {
        Self::build(AppSettings::default(), false)
    }
}

impl SimulatorApp {
    fn from_startup_settings(app_settings: AppSettings) -> Self {
        Self::build(app_settings, true)
    }

    fn build(app_settings: AppSettings, startup_side_effects: bool) -> Self {
        let lang = Language::from_code(&app_settings.language);
        let theme = ThemeId::from_id(&app_settings.theme_id);
        let grid_style = app_settings.grid_style.min(2);
        let working_dir = app_settings.working_dir.clone();
        let wizard_open = startup_side_effects && !app_settings.setup_completed;
        let setup_wizard = SetupWizardState::from_preferences(
            wizard_open,
            lang,
            theme,
            working_dir.clone(),
            grid_style,
            app_settings.check_updates_on_startup,
        );
        let mut update_checker = UpdateChecker::new();
        if startup_side_effects && app_settings.check_updates_on_startup {
            update_checker.check_async();
        }
        let mut logic_editor = logic::Editor::default();
        logic_editor.set_grid_style(grid_style);
        let circuit = Circuit::default();
        let saved_circuit = circuit.clone();

        let mut app = Self {
            settings: app_settings,
            lang,
            theme,
            app_logo: None,
            logo_loaded: false,
            setup_wizard,
            update_checker,
            show_settings_modal: false,
            show_about_modal: false,
            show_update_modal: false,
            show_shortcuts_modal: false,
            show_close_confirm: false,
            allow_close: false,
            last_window_title: String::new(),

            main_menu: true,
            circuit,
            saved_circuit,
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
            wire_color: WIRE_BLUE,
            simulation_circuit: None,
            undo_history: Vec::new(),
            redo_history: Vec::new(),
            undo_gesture_open: false,
            grid_style,
            working_dir,
            component_drag_origin: None,
            selection_box: None,
            grid_step: 28.0,
            zoom: 1.0,
            view_offset: Vec2::ZERO,
            hand: false,
            status: lang.tr(Text::StatusReady).into(),
            file_path: None,
            show_scope: false,
            scope: Default::default(),
            simulation_start: Instant::now(),
            show_meter: false,
            logic_editor,
            in_logic: false,
        };
        app.sync_chip_catalog();
        app
    }

    fn persist_settings(&mut self) {
        self.settings.language = self.lang.code().to_string();
        self.settings.theme_id = self.theme.id().to_string();
        self.settings.working_dir = self.working_dir.clone();
        self.settings.grid_style = self.grid_style.min(2);
        let _ = self.settings.save();
    }

    fn set_language(&mut self, lang: Language) {
        self.lang = lang;
        self.setup_wizard.language = lang;
        self.persist_settings();
    }

    fn set_theme(&mut self, theme: ThemeId) {
        self.theme = theme;
        self.setup_wizard.theme = theme;
        self.persist_settings();
    }

    fn set_grid_style(&mut self, style: u8) {
        self.grid_style = style.min(2);
        self.setup_wizard.grid_style = self.grid_style;
        self.logic_editor.set_grid_style(self.grid_style);
        self.persist_settings();
    }

    fn open_setup_wizard(&mut self, step: u8) {
        self.setup_wizard = SetupWizardState::from_preferences(
            true,
            self.lang,
            self.theme,
            self.working_dir.clone(),
            self.grid_style,
            self.settings.check_updates_on_startup,
        );
        self.setup_wizard.step = step.min(2);
    }

    fn is_schematic_dirty(&self) -> bool {
        self.circuit != self.saved_circuit
    }

    fn has_any_unsaved_changes(&self) -> bool {
        self.is_schematic_dirty() || self.logic_editor.is_dirty()
    }

    fn active_chrome_view(&self) -> ChromeView {
        if self.main_menu {
            ChromeView::MainMenu
        } else if self.in_logic {
            ChromeView::Logic
        } else {
            ChromeView::Schematic
        }
    }

    fn schematic_document_name(&self) -> String {
        self.file_path
            .as_deref()
            .and_then(|path| path.file_name())
            .and_then(|name| name.to_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| self.lang.tr(Text::UntitledCircuit).to_string())
    }

    fn active_document_name(&self) -> String {
        match self.active_chrome_view() {
            ChromeView::MainMenu => String::new(),
            ChromeView::Schematic => self.schematic_document_name(),
            ChromeView::Logic => self.logic_editor.document_name(self.lang),
        }
    }

    fn active_view_dirty(&self) -> bool {
        match self.active_chrome_view() {
            ChromeView::MainMenu => self.has_any_unsaved_changes(),
            ChromeView::Schematic => self.is_schematic_dirty(),
            ChromeView::Logic => self.logic_editor.is_dirty(),
        }
    }

    fn request_exit(&mut self, ctx: &egui::Context) {
        if self.has_any_unsaved_changes() {
            self.show_close_confirm = true;
        } else {
            self.allow_close = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn switch_view(&mut self, view: ChromeView) {
        if self.in_logic && view != ChromeView::Logic {
            self.sync_chip_catalog();
        }
        match view {
            ChromeView::MainMenu => {
                self.main_menu = true;
                self.in_logic = false;
            }
            ChromeView::Schematic => {
                self.main_menu = false;
                self.in_logic = false;
            }
            ChromeView::Logic => {
                self.main_menu = false;
                self.in_logic = true;
            }
        }
    }

    fn open_safe_url(ctx: &egui::Context, url: &str) {
        if UpdateChecker::is_safe_repo_url(url) {
            ctx.open_url(egui::OpenUrl::new_tab(url));
        }
    }

    fn sync_chip_catalog(&mut self) {
        self.catalog.retain(|c| c.section != "MIS CHIPS");
        self.catalog
            .extend(self.logic_editor.library().iter().map(|chip| CatalogItem {
                section: "MIS CHIPS".into(),
                subsection: "Mis chips".into(),
                name: chip.catalog_name(),
            }));
    }

    fn new_circuit(&mut self) {
        self.edit = None;
        self.circuit = Circuit::default();
        self.saved_circuit = self.circuit.clone();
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
        self.status = self.lang.tr(Text::StatusNewCircuit).into();
        self.placing_kind = None;
        self.dragging = None;
        self.undo_history.clear();
        self.redo_history.clear();
        self.main_menu = false;
        self.in_logic = false;
    }

    fn save_as(&mut self) -> bool {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .set_file_name("circuito.json");
        if let Some(dir) = &self.working_dir {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.save_file() else {
            return false;
        };
        let serialized = match serde_json::to_string_pretty(&self.circuit) {
            Ok(s) => s,
            Err(_) => {
                self.status = self.lang.tr(Text::StatusSaveFailed).into();
                return false;
            }
        };
        match storage::atomic_write_bytes(&path, serialized.as_bytes(), false) {
            Ok(()) => {
                self.working_dir = path.parent().map(Path::to_path_buf);
                self.file_path = Some(path.clone());
                self.saved_circuit = self.circuit.clone();
                self.settings
                    .record_recent_circuit(&path, CircuitKind::Schematic);
                self.persist_settings();
                self.status = self.lang.tr(Text::StatusSaved).into();
                true
            }
            Err(e) => {
                self.status = format!("{}: {e}", self.lang.tr(Text::StatusSaveFailed));
                false
            }
        }
    }

    fn save(&mut self) -> bool {
        if let Some(path) = self.file_path.clone() {
            let serialized = match serde_json::to_string_pretty(&self.circuit) {
                Ok(s) => s,
                Err(_) => {
                    self.status = self.lang.tr(Text::StatusSaveFailed).into();
                    return false;
                }
            };
            match storage::atomic_write_bytes(&path, serialized.as_bytes(), false) {
                Ok(()) => {
                    self.saved_circuit = self.circuit.clone();
                    self.settings
                        .record_recent_circuit(&path, CircuitKind::Schematic);
                    self.persist_settings();
                    self.status = self.lang.tr(Text::StatusSaved).into();
                    true
                }
                Err(e) => {
                    self.status = format!("{}: {e}", self.lang.tr(Text::StatusSaveFailed));
                    false
                }
            }
        } else {
            self.save_as()
        }
    }

    fn push_undo_snapshot(&mut self, previous: Circuit) {
        if self.undo_history.len() >= 100 {
            self.undo_history.remove(0);
        }
        self.undo_history.push(previous);
        self.redo_history.clear();
    }

    fn undo(&mut self) {
        if let Some(previous) = self.undo_history.pop() {
            if self.redo_history.len() >= 100 {
                self.redo_history.remove(0);
            }
            self.redo_history.push(self.circuit.clone());
            self.circuit = previous;
            self.selected_components
                .retain(|id| self.circuit.components.iter().any(|c| c.id == *id));
            self.status = self.lang.tr(Text::StatusUndone).into();
            self.undo_gesture_open = false;
        } else {
            self.status = self.lang.tr(Text::StatusNothingToUndo).into();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_history.pop() {
            if self.undo_history.len() >= 100 {
                self.undo_history.remove(0);
            }
            self.undo_history.push(self.circuit.clone());
            self.circuit = next;
            self.selected_components
                .retain(|id| self.circuit.components.iter().any(|c| c.id == *id));
            self.status = self.lang.tr(Text::StatusRedone).into();
            self.undo_gesture_open = false;
        } else {
            self.status = self.lang.tr(Text::StatusNothingToRedo).into();
        }
    }

    fn select_all_components(&mut self) {
        self.selected_components = self.circuit.components.iter().map(|c| c.id).collect();
        self.selected_wire = None;
    }

    fn rotate_selected_components(&mut self) {
        if self.selected_components.is_empty() {
            return;
        }
        let mut moved_terminals = Vec::new();
        for c in &mut self.circuit.components {
            if self.selected_components.contains(&c.id) {
                let old_pins = c.terminals();
                c.rotate_clockwise();
                moved_terminals.push((old_pins, c.terminals()));
            }
        }
        for (old_pins, new_pins) in moved_terminals {
            for wire in &mut self.circuit.wires {
                for end in [&mut wire.a, &mut wire.b] {
                    if let Some(i) = old_pins.iter().position(|p| p == end) {
                        *end = new_pins[i];
                    }
                }
                wire.keep_orthogonal();
            }
        }
    }

    fn duplicate_selected_components(&mut self) {
        if self.selected_components.is_empty() {
            return;
        }
        let saved_clip = self.clipboard.clone();
        let saved_offset = self.paste_offset;
        self.copy_selected_components();
        self.paste_components();
        self.clipboard = saved_clip;
        self.paste_offset = saved_offset;
    }

    fn delete_selected_components(&mut self) {
        if self.selected_components.is_empty() {
            if let Some(wire_idx) = self.selected_wire.take()
                && wire_idx < self.circuit.wires.len()
            {
                self.circuit.wires.remove(wire_idx);
                self.status = self.lang.tr(Text::StatusDeleted).into();
            }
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
        self.status = self.lang.tr(Text::StatusDeleted).into();
    }

    fn copy_selected_components(&mut self) {
        if self.selected_components.is_empty() {
            self.status = self.lang.tr(Text::NoComponentsSelected).into();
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
        self.status = self.lang.tr(Text::StatusCopied).into();
    }

    fn paste_components(&mut self) {
        let Some(mut copied) = self.clipboard.clone() else {
            self.status = self.lang.tr(Text::StatusNothingCopied).into();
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
        self.status = self.lang.tr(Text::StatusPasted).into();
    }

    fn open(&mut self) {
        let mut dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
        if let Some(dir) = &self.working_dir {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.pick_file() else {
            return;
        };
        self.open_schematic_path(&path);
    }

    fn open_schematic_path(&mut self, path: &Path) -> bool {
        if !path.exists() {
            self.settings.remove_recent_circuit(path);
            self.persist_settings();
            self.status = match self.lang {
                Language::Es => format!(
                    "{} (archivo no encontrado: {})",
                    self.lang.tr(Text::StatusOpenFailed),
                    path.display()
                ),
                Language::En => format!(
                    "{} (file not found: {})",
                    self.lang.tr(Text::StatusOpenFailed),
                    path.display()
                ),
            };
            return false;
        }
        let result = storage::read_bounded_string(path, storage::MAX_CIRCUIT_FILE_BYTES).and_then(
            |s| {
                serde_json::from_str::<Circuit>(&s)
                    .map_err(|_| self.lang.tr(Text::StatusOpenFailed).to_string())
            },
        );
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
                self.in_logic = false;
                self.edit = None;
                self.circuit = c;
                self.saved_circuit = self.circuit.clone();
                self.working_dir = path.parent().map(Path::to_path_buf);
                self.file_path = Some(path.to_path_buf());
                self.settings
                    .record_recent_circuit(path, CircuitKind::Schematic);
                self.persist_settings();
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
                self.undo_history.clear();
                self.redo_history.clear();
                self.status = self.lang.tr(Text::StatusOpened).into();
                true
            }
            Err(e) => {
                self.status = format!("{}: {e}", self.lang.tr(Text::StatusOpenFailed));
                false
            }
        }
    }

    fn open_logic_dialog(&mut self) -> bool {
        if let Some(path) = self
            .logic_editor
            .open_circuit(self.lang, self.working_dir.as_deref())
        {
            self.working_dir = path.parent().map(Path::to_path_buf);
            self.settings
                .record_recent_circuit(&path, CircuitKind::Logic);
            self.persist_settings();
            true
        } else {
            false
        }
    }

    fn open_logic_path(&mut self, path: &Path) -> bool {
        if !path.exists() {
            self.settings.remove_recent_circuit(path);
            self.persist_settings();
            self.status = match self.lang {
                Language::Es => format!(
                    "{} (archivo no encontrado: {})",
                    self.lang.tr(Text::StatusOpenFailed),
                    path.display()
                ),
                Language::En => format!(
                    "{} (file not found: {})",
                    self.lang.tr(Text::StatusOpenFailed),
                    path.display()
                ),
            };
            return false;
        }
        if self.logic_editor.open_path(path, self.lang) {
            self.working_dir = path.parent().map(Path::to_path_buf);
            self.settings
                .record_recent_circuit(path, CircuitKind::Logic);
            self.persist_settings();
            self.switch_view(ChromeView::Logic);
            true
        } else {
            self.status = self.lang.tr(Text::StatusOpenFailed).into();
            false
        }
    }

    fn save_logic(&mut self) -> bool {
        if let Some(path) = self
            .logic_editor
            .save_circuit(self.working_dir.as_deref(), self.lang)
        {
            self.working_dir = path.parent().map(Path::to_path_buf);
            self.settings
                .record_recent_circuit(&path, CircuitKind::Logic);
            self.persist_settings();
            true
        } else {
            false
        }
    }

    fn save_logic_as(&mut self) -> bool {
        if let Some(path) = self
            .logic_editor
            .save_circuit_as(self.working_dir.as_deref(), self.lang)
        {
            self.working_dir = path.parent().map(Path::to_path_buf);
            self.settings
                .record_recent_circuit(&path, CircuitKind::Logic);
            self.persist_settings();
            true
        } else {
            false
        }
    }

    fn apply_schematic_edit_with_undo(&mut self, edit: impl FnOnce(&mut Self)) {
        let before = self.circuit.clone();
        edit(self);
        if self.circuit != before {
            self.push_undo_snapshot(before);
        }
    }

    fn choose_working_folder(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        if let Some(dir) = &self.working_dir {
            dialog = dialog.set_directory(dir);
        }
        if let Some(dir) = dialog.pick_folder() {
            self.working_dir = Some(dir.clone());
            self.setup_wizard.working_dir = Some(dir);
            self.persist_settings();
            self.status = self.lang.tr(Text::StatusFolderSelected).into();
        }
    }

    fn load_ac_scope_example(&mut self) {
        self.new_circuit();
        self.circuit = scope::divider_example();
        self.saved_circuit = self.circuit.clone();
        self.view_offset = Vec2::ZERO;
        self.zoom = 1.0;
        self.status = self.lang.tr(Text::ExampleAcScope).into();
    }

    fn load_example(&mut self, two_leds: bool) {
        self.edit = None;
        self.main_menu = false;
        self.in_logic = false;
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
                    color: WIRE_BLUE,
                },
                model::Wire {
                    a: led1_cathode,
                    b: led2_anode,
                    corners: vec![],
                    color: WIRE_BLUE,
                },
                model::Wire {
                    a: led2_cathode,
                    b: resistor_left,
                    corners: vec![],
                    color: WIRE_BLUE,
                },
                model::Wire {
                    a: resistor_right,
                    b: battery_negative,
                    corners: vec![Point { x: 5, y: 0 }],
                    color: WIRE_BLUE,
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
                    color: WIRE_BLUE,
                },
                model::Wire {
                    a: Point { x: -1, y: -4 },
                    b: Point { x: 1, y: -4 },
                    corners: vec![],
                    color: WIRE_BLUE,
                },
                model::Wire {
                    a: Point { x: 3, y: -4 },
                    b: Point { x: -3, y: 0 },
                    corners: vec![Point { x: 3, y: 0 }],
                    color: WIRE_BLUE,
                },
            ];
        }
        self.circuit = circuit;
        self.saved_circuit = self.circuit.clone();
        self.file_path = None;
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
        self.redo_history.clear();
        self.view_offset = Vec2::ZERO;
        self.zoom = 1.0;
        self.status = self
            .lang
            .tr(if two_leds {
                Text::ExampleTwoLeds
            } else {
                Text::ExampleBasicLed
            })
            .into();
    }

    fn start_or_update_simulation(&mut self) {
        self.simulation_start = Instant::now();
        self.scope = Default::default();
        self.show_scope = self
            .circuit
            .components
            .iter()
            .any(|c| c.kind == "Osciloscopio");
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
        self.status = self.lang.tr(Text::StatusSimStarted).into();
    }

    fn zoom_in(&mut self) {
        self.zoom = (self.zoom * 1.15).clamp(0.5, 3.0);
    }

    fn zoom_out(&mut self) {
        self.zoom = (self.zoom / 1.15).clamp(0.5, 3.0);
    }

    fn reset_view(&mut self) {
        self.zoom = 1.0;
        self.view_offset = Vec2::ZERO;
    }

    fn export_png(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter("PNG", &["png"])
            .set_file_name("esquematico.png");
        if let Some(dir) = &self.working_dir {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.save_file() else {
            return;
        };
        let mut img = RgbImage::from_pixel(1200, 800, Rgb([237, 235, 231]));
        let col = Rgb(WIRE_BLUE);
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
                    if (0..1200).contains(&px)
                        && (0..800).contains(&py)
                        && (x * x + y * y <= 150
                            || x.abs() <= body_half_x && y.abs() <= body_half_y)
                    {
                        img.put_pixel(px as u32, py as u32, col);
                    }
                }
            }
        }
        let mut bytes = Vec::new();
        let res = img
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .map_err(|_| self.lang.tr(Text::StatusExportFailed).to_string())
            .and_then(|()| storage::atomic_write_bytes(&path, &bytes, false));
        match res {
            Ok(()) => self.status = self.lang.tr(Text::StatusExportedPng).into(),
            Err(e) => self.status = format!("{}: {e}", self.lang.tr(Text::StatusExportFailed)),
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
            self.status = self.lang.tr(Text::StatusWireConnected).into();
        }
        self.wire_start = None;
        self.wire_points.clear();
        self.wire_dragging = false;
        if self.wire_mode_auto {
            self.wire_mode = false;
            self.wire_mode_auto = false;
        }
    }

    fn render_title_bar_menus(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        palette: &ThemePalette,
    ) {
        let lang = self.lang;
        let in_logic = self.in_logic;

        // 1. File (`Archivo` / `File`)
        ui.menu_button(lang.tr(Text::MenuFile), |ui| {
            ui.set_min_width(250.0);
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::NewCircuit),
                shortcut_hint(ShortcutAction::NewCircuit),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.new_circuit(lang);
                } else {
                    self.new_circuit();
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::Open),
                shortcut_hint(ShortcutAction::Open),
                palette,
            ) {
                if in_logic {
                    self.open_logic_dialog();
                } else {
                    self.open();
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::Save),
                shortcut_hint(ShortcutAction::Save),
                palette,
            ) {
                if in_logic {
                    self.save_logic();
                } else {
                    self.save();
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::SaveAs),
                shortcut_hint(ShortcutAction::SaveAs),
                palette,
            ) {
                if in_logic {
                    self.save_logic_as();
                } else {
                    self.save_as();
                }
                ui.close();
            }
            ui.separator();
            if ui.button(lang.tr(Text::ChooseWorkingFolder)).clicked() {
                self.choose_working_folder();
                ui.close();
            }
            ui.separator();
            if in_logic {
                let can_export_png =
                    !self.logic_editor.is_table_tab() && !self.logic_editor.is_sim_tab();
                if ui
                    .add_enabled(
                        can_export_png,
                        egui::Button::new(lang.tr(Text::ExportLogicPng)),
                    )
                    .clicked()
                {
                    self.logic_editor
                        .export_png_dialog(self.working_dir.as_deref());
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.logic_editor.has_table(),
                        egui::Button::new(lang.tr(Text::ExportTruthTableSvg)),
                    )
                    .clicked()
                {
                    self.logic_editor
                        .export_truth_table_svg(lang, self.working_dir.as_deref());
                    ui.close();
                }
            } else if ui.button(lang.tr(Text::ExportSchematicPng)).clicked() {
                self.export_png();
                ui.close();
            }
            ui.separator();
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::BackToMainMenu),
                shortcut_hint(ShortcutAction::ViewMainMenu),
                palette,
            ) {
                self.switch_view(ChromeView::MainMenu);
                ui.close();
            }
            if ui.button(lang.tr(Text::Exit)).clicked() {
                self.request_exit(ctx);
                ui.close();
            }
        });

        // 2. Edit (`Edición` / `Edit`)
        let can_edit = if in_logic {
            !self.logic_editor.is_sim_tab() && !self.logic_editor.is_table_tab()
        } else {
            self.active_tab != 1
        };
        let can_undo = if in_logic {
            can_edit && self.logic_editor.can_undo()
        } else {
            can_edit && !self.undo_history.is_empty()
        };
        let can_redo = if in_logic {
            can_edit && self.logic_editor.can_redo()
        } else {
            can_edit && !self.redo_history.is_empty()
        };
        let has_sel = if in_logic {
            can_edit && self.logic_editor.has_selection()
        } else {
            can_edit && !self.selected_components.is_empty()
        };
        let can_delete = if in_logic {
            has_sel
        } else {
            can_edit && (!self.selected_components.is_empty() || self.selected_wire.is_some())
        };
        let has_clip = if in_logic {
            can_edit && self.logic_editor.has_clipboard()
        } else {
            can_edit && self.clipboard.is_some()
        };
        let has_items = if in_logic {
            can_edit && self.logic_editor.has_nodes()
        } else {
            can_edit && !self.circuit.components.is_empty()
        };

        ui.menu_button(lang.tr(Text::MenuEdit), |ui| {
            ui.set_min_width(235.0);
            if menu_shortcut_button(
                ui,
                can_undo,
                lang.tr(Text::Undo),
                shortcut_hint(ShortcutAction::Undo),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.apply_menu_action(ctx, "Deshacer", lang);
                } else {
                    self.undo();
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                can_redo,
                lang.tr(Text::Redo),
                shortcut_hint(ShortcutAction::Redo),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.apply_menu_action(ctx, "Rehacer", lang);
                } else {
                    self.redo();
                }
                ui.close();
            }
            ui.separator();
            if menu_shortcut_button(
                ui,
                has_sel,
                lang.tr(Text::Cut),
                shortcut_hint(ShortcutAction::Cut),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.apply_menu_action(ctx, "Cortar", lang);
                } else {
                    self.apply_schematic_edit_with_undo(|app| {
                        app.copy_selected_components();
                        if let Some(fragment) = &app.clipboard
                            && let Ok(json) = serde_json::to_string(fragment)
                        {
                            ctx.copy_text(json);
                        }
                        app.delete_selected_components();
                        app.status = lang.tr(Text::StatusCut).into();
                    });
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                has_sel,
                lang.tr(Text::Copy),
                shortcut_hint(ShortcutAction::Copy),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.apply_menu_action(ctx, "Copiar", lang);
                } else {
                    self.copy_selected_components();
                    if let Some(fragment) = &self.clipboard
                        && let Ok(json) = serde_json::to_string(fragment)
                    {
                        ctx.copy_text(json);
                    }
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                has_clip,
                lang.tr(Text::Paste),
                shortcut_hint(ShortcutAction::Paste),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.apply_menu_action(ctx, "Pegar", lang);
                } else {
                    self.apply_schematic_edit_with_undo(|app| {
                        app.paste_components();
                    });
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                has_sel,
                lang.tr(Text::Duplicate),
                shortcut_hint(ShortcutAction::Duplicate),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.apply_menu_action(ctx, "Duplicar", lang);
                } else {
                    self.apply_schematic_edit_with_undo(|app| {
                        app.duplicate_selected_components();
                    });
                }
                ui.close();
            }
            ui.separator();
            if menu_shortcut_button(
                ui,
                has_items,
                lang.tr(Text::SelectAll),
                shortcut_hint(ShortcutAction::SelectAll),
                palette,
            ) {
                if in_logic {
                    self.logic_editor
                        .apply_menu_action(ctx, "SeleccionarTodo", lang);
                } else {
                    self.select_all_components();
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                has_sel,
                lang.tr(Text::Rotate90),
                shortcut_hint(ShortcutAction::Rotate),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.apply_menu_action(ctx, "Rotar", lang);
                } else {
                    self.apply_schematic_edit_with_undo(|app| {
                        app.rotate_selected_components();
                    });
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                can_delete,
                lang.tr(Text::Delete),
                shortcut_hint(ShortcutAction::Delete),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.apply_menu_action(ctx, "Eliminar", lang);
                } else {
                    self.apply_schematic_edit_with_undo(|app| {
                        app.delete_selected_components();
                    });
                }
                ui.close();
            }
        });

        // 3. View (`Vista` / `View`)
        ui.menu_button(lang.tr(Text::MenuView), |ui| {
            ui.set_min_width(245.0);
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::ZoomIn),
                shortcut_hint(ShortcutAction::ZoomIn),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.zoom_in();
                } else {
                    self.zoom_in();
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::ZoomOut),
                shortcut_hint(ShortcutAction::ZoomOut),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.zoom_out();
                } else {
                    self.zoom_out();
                }
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::ResetView),
                shortcut_hint(ShortcutAction::ResetZoom),
                palette,
            ) {
                if in_logic {
                    self.logic_editor.reset_view();
                } else {
                    self.reset_view();
                }
                ui.close();
            }
            ui.separator();
            if in_logic {
                if ui.button(lang.tr(Text::Schematic)).clicked() {
                    self.logic_editor.set_mode_schematic();
                    ui.close();
                }
                if ui.button(lang.tr(Text::TruthTables)).clicked() {
                    self.logic_editor.set_mode_table();
                    ui.close();
                }
                if self.logic_editor.has_sim() && ui.button(lang.tr(Text::Simulation)).clicked() {
                    self.logic_editor.set_mode_sim();
                    ui.close();
                }
            } else {
                if ui.button(lang.tr(Text::OpenOscilloscope)).clicked() {
                    self.show_scope = true;
                    ui.close();
                }
                if ui.button(lang.tr(Text::OpenMeters)).clicked() {
                    self.show_meter = true;
                    ui.close();
                }
                ui.separator();
                ui.label(
                    RichText::new(lang.tr(Text::SimulationReadings))
                        .color(palette.text_secondary)
                        .size(11.5),
                );
                ui.checkbox(&mut self.show_voltage, lang.tr(Text::Voltage));
                ui.checkbox(&mut self.show_current, lang.tr(Text::Current));
                ui.checkbox(&mut self.show_direction, lang.tr(Text::CurrentDirection));
                ui.separator();
                if ui.button(lang.tr(Text::Schematic)).clicked() {
                    self.active_tab = 0;
                    ui.close();
                }
                if self.simulation_circuit.is_some()
                    && ui.button(lang.tr(Text::Simulation)).clicked()
                {
                    self.active_tab = 1;
                    ui.close();
                }
            }
            ui.separator();
            if in_logic {
                if menu_shortcut_button(
                    ui,
                    true,
                    lang.tr(Text::Schematic),
                    shortcut_hint(ShortcutAction::ViewSchematic),
                    palette,
                ) {
                    self.switch_view(ChromeView::Schematic);
                    ui.close();
                }
            } else if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::LogicCircuits),
                shortcut_hint(ShortcutAction::ViewLogic),
                palette,
            ) {
                self.switch_view(ChromeView::Logic);
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::BackToMainMenu),
                shortcut_hint(ShortcutAction::ViewMainMenu),
                palette,
            ) {
                self.switch_view(ChromeView::MainMenu);
                ui.close();
            }
            ui.separator();
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::Shortcuts),
                shortcut_hint(ShortcutAction::ShowShortcutsHelp),
                palette,
            ) {
                self.show_shortcuts_modal = true;
                ui.close();
            }
            if menu_shortcut_button(
                ui,
                true,
                lang.tr(Text::Settings),
                shortcut_hint(ShortcutAction::OpenPreferences),
                palette,
            ) {
                self.show_settings_modal = true;
                ui.close();
            }
        });

        // 4. Grid (`Cuadrícula` / `Grid`)
        ui.menu_button(lang.tr(Text::MenuGrid), |ui| {
            ui.set_min_width(220.0);
            let prev = self.grid_style;
            ui.radio_value(&mut self.grid_style, 0, lang.tr(Text::GridLines));
            ui.radio_value(&mut self.grid_style, 1, lang.tr(Text::GridDots));
            ui.radio_value(&mut self.grid_style, 2, lang.tr(Text::GridHidden));
            if self.grid_style != prev {
                self.set_grid_style(self.grid_style);
            }
            ui.separator();
            if in_logic {
                ui.add(
                    egui::Slider::new(self.logic_editor.spacing_mut(), 14.0..=36.0)
                        .text(lang.tr(Text::GridSpacing)),
                );
            } else {
                ui.add(
                    egui::Slider::new(&mut self.grid_step, 18.0..=42.0)
                        .text(lang.tr(Text::GridSpacing)),
                );
            }
        });

        // 5. Pre-built (`Pre-hechos` / `Pre-built`)
        ui.menu_button(lang.tr(Text::MenuPrebuilt), |ui| {
            ui.set_min_width(240.0);
            ui.label(
                RichText::new(lang.tr(Text::Schematic))
                    .color(palette.text_muted)
                    .size(11.0)
                    .strong(),
            );
            if ui.button(lang.tr(Text::ExampleAcScope)).clicked() {
                self.load_ac_scope_example();
                ui.close();
            }
            if ui.button(lang.tr(Text::ExampleBasicLed)).clicked() {
                self.load_example(false);
                ui.close();
            }
            if ui.button(lang.tr(Text::ExampleTwoLeds)).clicked() {
                self.load_example(true);
                ui.close();
            }
            ui.separator();
            ui.label(
                RichText::new(lang.tr(Text::LogicCircuits))
                    .color(palette.text_muted)
                    .size(11.0)
                    .strong(),
            );
            if ui.button(lang.tr(Text::ExampleAlu)).clicked() {
                self.logic_editor.load_alu_example(lang);
                self.switch_view(ChromeView::Logic);
                ui.close();
            }
        });
    }

    fn show_main_menu(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        let lang = self.lang;
        let info = updater::build_info();
        let mut open_recent: Option<(PathBuf, CircuitKind)> = None;

        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(palette.canvas_bg)
                    .inner_margin(Margin::symmetric(24, 16)),
            )
            .show(ctx, |ui| {
                let avail_h = ui.available_height();
                let lower_reserved = 266.0;
                let home_h = (avail_h * 0.62)
                    .min((avail_h - lower_reserved).max(210.0))
                    .max(210.0);

                egui::ScrollArea::vertical()
                    .id_salt("main_menu_outer_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let box_width = ui.available_width().max(320.0);
                        let inner_w = (box_width - 32.0).max(280.0);

                        let box_frame = || {
                            Frame::NONE
                                .fill(palette.surface_elevated)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(16, 12))
                        };

                        let accent_btn = |label: &str| {
                            egui::Button::new(
                                RichText::new(label)
                                    .color(ThemePalette::contrasting_text(palette.accent))
                                    .strong(),
                            )
                            .fill(palette.accent)
                            .stroke(Stroke::new(1.0_f32, palette.accent))
                            .corner_radius(CornerRadius::same(5))
                            .min_size(Vec2::new(104.0, 28.0))
                        };

                        let secondary_btn = |label: &str| {
                            egui::Button::new(RichText::new(label).color(palette.text_primary))
                                .fill(palette.panel_bg)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(CornerRadius::same(5))
                                .min_size(Vec2::new(104.0, 28.0))
                        };

                        // ---- Caja 1: Inicio (Recent / Saved Circuits, ~2/3 viewport height) ----
                        box_frame().show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.set_min_height((home_h - 24.0).max(180.0));

                            // Header
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(lang.tr(Text::Home))
                                        .color(palette.text_primary)
                                        .size(18.0)
                                        .strong(),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} ({})",
                                            lang.tr(Text::SavedCircuits),
                                            self.settings.recent_circuits.len()
                                        ))
                                        .color(palette.text_muted)
                                        .size(12.0),
                                    );
                                });
                            });

                            ui.add_space(8.0);

                            // Column layout
                            let table_w = inner_w;
                            let col_name_w = (table_w * 0.30).clamp(160.0, 360.0);
                            let col_date_w = 148.0;
                            let col_loc_w = (table_w - col_name_w - col_date_w - 20.0).max(110.0);

                            // Column header bar
                            let (hdr_rect, _) =
                                ui.allocate_exact_size(Vec2::new(table_w, 26.0), Sense::hover());
                            let hdr_painter = ui.painter();
                            hdr_painter.rect_filled(
                                hdr_rect,
                                CornerRadius::same(4),
                                palette.panel_bg,
                            );
                            hdr_painter.line_segment(
                                [
                                    Pos2::new(hdr_rect.left(), hdr_rect.bottom() - 0.5),
                                    Pos2::new(hdr_rect.right(), hdr_rect.bottom() - 0.5),
                                ],
                                Stroke::new(1.0_f32, palette.border),
                            );
                            let hdr_font = FontId::proportional(12.0);
                            hdr_painter.text(
                                Pos2::new(hdr_rect.left() + 10.0, hdr_rect.center().y),
                                Align2::LEFT_CENTER,
                                lang.tr(Text::ColumnName),
                                hdr_font.clone(),
                                palette.text_secondary,
                            );
                            hdr_painter.text(
                                Pos2::new(hdr_rect.left() + col_name_w + 10.0, hdr_rect.center().y),
                                Align2::LEFT_CENTER,
                                lang.tr(Text::ColumnLocation),
                                hdr_font.clone(),
                                palette.text_secondary,
                            );
                            hdr_painter.text(
                                Pos2::new(hdr_rect.right() - 10.0, hdr_rect.center().y),
                                Align2::RIGHT_CENTER,
                                lang.tr(Text::ColumnLastOpened),
                                hdr_font,
                                palette.text_secondary,
                            );

                            ui.add_space(4.0);

                            let list_h = (home_h - 86.0).max(110.0);
                            if self.settings.recent_circuits.is_empty() {
                                let (empty_rect, _) = ui.allocate_exact_size(
                                    Vec2::new(table_w, list_h),
                                    Sense::hover(),
                                );
                                ui.painter().text(
                                    empty_rect.center(),
                                    Align2::CENTER_CENTER,
                                    lang.tr(Text::NoSavedCircuits),
                                    FontId::proportional(13.0),
                                    palette.text_muted,
                                );
                            } else {
                                let recent_list = self.settings.recent_circuits.clone();
                                let max_loc_chars = ((col_loc_w / 7.2) as usize).max(16);
                                let max_name_chars = (((col_name_w - 92.0) / 7.4) as usize).max(10);

                                egui::ScrollArea::vertical()
                                    .id_salt("home_recent_circuits_scroll")
                                    .min_scrolled_height(list_h)
                                    .max_height(list_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        let row_w = ui.available_width().max(260.0);
                                        for (idx, circuit) in recent_list.iter().enumerate() {
                                            let (row_rect, resp) = ui.allocate_exact_size(
                                                Vec2::new(row_w, 34.0),
                                                Sense::click(),
                                            );
                                            let painter = ui.painter();

                                            let row_bg = if resp.hovered() {
                                                palette.panel_bg
                                            } else if idx % 2 == 1 {
                                                Color32::from_rgba_unmultiplied(
                                                    palette.panel_bg.r(),
                                                    palette.panel_bg.g(),
                                                    palette.panel_bg.b(),
                                                    if palette.is_dark { 110 } else { 150 },
                                                )
                                            } else {
                                                Color32::TRANSPARENT
                                            };

                                            if row_bg != Color32::TRANSPARENT {
                                                painter.rect_filled(
                                                    row_rect,
                                                    CornerRadius::same(4),
                                                    row_bg,
                                                );
                                            }
                                            if resp.hovered() {
                                                painter.rect_stroke(
                                                    row_rect,
                                                    CornerRadius::same(4),
                                                    Stroke::new(1.0_f32, palette.accent),
                                                    StrokeKind::Inside,
                                                );
                                            } else {
                                                painter.line_segment(
                                                    [
                                                        Pos2::new(
                                                            row_rect.left() + 6.0,
                                                            row_rect.bottom() - 0.5,
                                                        ),
                                                        Pos2::new(
                                                            row_rect.right() - 6.0,
                                                            row_rect.bottom() - 0.5,
                                                        ),
                                                    ],
                                                    Stroke::new(0.6_f32, palette.border),
                                                );
                                            }

                                            // Name + subtle kind tag
                                            let name_disp =
                                                truncate_chars(&circuit.name, max_name_chars);
                                            let name_galley = painter.layout_no_wrap(
                                                name_disp,
                                                FontId::proportional(13.0),
                                                palette.text_primary,
                                            );
                                            let name_pos = Pos2::new(
                                                row_rect.left() + 10.0,
                                                row_rect.center().y - name_galley.size().y * 0.5,
                                            );
                                            let tag_x = name_pos.x + name_galley.size().x + 8.0;
                                            painter.galley(
                                                name_pos,
                                                name_galley,
                                                palette.text_primary,
                                            );

                                            let kind_label = match circuit.kind {
                                                CircuitKind::Schematic => {
                                                    lang.tr(Text::KindSchematic)
                                                }
                                                CircuitKind::Logic => lang.tr(Text::KindLogic),
                                            };
                                            let tag_galley = painter.layout_no_wrap(
                                                kind_label.to_string(),
                                                FontId::proportional(10.5),
                                                palette.text_secondary,
                                            );
                                            let tag_w = tag_galley.size().x + 10.0;
                                            let tag_max_x = row_rect.left() + col_name_w - 4.0;
                                            if tag_x + tag_w <= tag_max_x {
                                                let tag_rect = Rect::from_min_size(
                                                    Pos2::new(tag_x, row_rect.center().y - 9.0),
                                                    Vec2::new(tag_w, 18.0),
                                                );
                                                painter.rect(
                                                    tag_rect,
                                                    CornerRadius::same(4),
                                                    palette.canvas_bg,
                                                    Stroke::new(0.8_f32, palette.border),
                                                    StrokeKind::Inside,
                                                );
                                                painter.galley(
                                                    Pos2::new(
                                                        tag_rect.left() + 5.0,
                                                        tag_rect.center().y
                                                            - tag_galley.size().y * 0.5,
                                                    ),
                                                    tag_galley,
                                                    palette.text_secondary,
                                                );
                                            }

                                            // Location (truncated with full path tooltip)
                                            let full_path = circuit.path.display().to_string();
                                            let loc_disp =
                                                truncate_chars(&full_path, max_loc_chars);
                                            painter.text(
                                                Pos2::new(
                                                    row_rect.left() + col_name_w + 10.0,
                                                    row_rect.center().y,
                                                ),
                                                Align2::LEFT_CENTER,
                                                loc_disp,
                                                FontId::monospace(11.5),
                                                palette.text_secondary,
                                            );

                                            // Last opened
                                            painter.text(
                                                Pos2::new(
                                                    row_rect.right() - 10.0,
                                                    row_rect.center().y,
                                                ),
                                                Align2::RIGHT_CENTER,
                                                &circuit.last_opened,
                                                FontId::monospace(11.5),
                                                palette.text_muted,
                                            );

                                            let resp = resp
                                                .on_hover_cursor(CursorIcon::PointingHand)
                                                .on_hover_text(full_path);
                                            if resp.clicked() {
                                                open_recent =
                                                    Some((circuit.path.clone(), circuit.kind));
                                            }
                                        }
                                    });
                            }
                        });

                        ui.add_space(10.0);

                        // ---- Caja 2: Esquemático (exact same box_width, ONLY Nuevo & Abrir) ----
                        box_frame().show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.label(
                                RichText::new(lang.tr(Text::Schematic))
                                    .color(palette.text_primary)
                                    .size(16.0)
                                    .strong(),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if ui.add(accent_btn(lang.tr(Text::BtnNew))).clicked() {
                                    self.new_circuit();
                                }
                                if ui.add(secondary_btn(lang.tr(Text::BtnOpen))).clicked() {
                                    self.open();
                                }
                            });
                        });

                        ui.add_space(10.0);

                        // ---- Caja 3: Circuitos Lógicos (exact same box_width, ONLY Nuevo & Abrir) ----
                        box_frame().show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.label(
                                RichText::new(lang.tr(Text::LogicCircuits))
                                    .color(palette.text_primary)
                                    .size(16.0)
                                    .strong(),
                            );
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                if ui.add(accent_btn(lang.tr(Text::BtnNew))).clicked() {
                                    self.logic_editor.new_circuit(self.lang);
                                    self.switch_view(ChromeView::Logic);
                                }
                                if ui.add(secondary_btn(lang.tr(Text::BtnOpen))).clicked()
                                    && self.open_logic_dialog()
                                {
                                    self.switch_view(ChromeView::Logic);
                                }
                            });
                        });

                        ui.add_space(10.0);

                        // ---- Parte inferior izquierda (apilados): Ajustes & Acerca de ----
                        box_frame().show(ui, |ui| {
                            ui.set_width(inner_w);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                if ui_chrome::icon_action_button(
                                    ui,
                                    lang.tr(Text::Settings),
                                    ui_chrome::ChromeIcon::Gear,
                                    palette,
                                    210.0,
                                )
                                .clicked()
                                {
                                    self.show_settings_modal = true;
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "v{} · {} · {}",
                                        info.version,
                                        self.theme.display_name(),
                                        self.lang.native_name()
                                    ))
                                    .color(palette.text_muted)
                                    .size(12.0),
                                );
                            });

                            ui.add_space(8.0);

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                if ui_chrome::icon_action_button(
                                    ui,
                                    lang.tr(Text::About),
                                    ui_chrome::ChromeIcon::Info,
                                    palette,
                                    210.0,
                                )
                                .clicked()
                                {
                                    self.show_about_modal = true;
                                }
                                ui.label(
                                    RichText::new(format!(
                                        "{} · v{} · GNU GPLv3",
                                        lang.tr(Text::AppName),
                                        info.version
                                    ))
                                    .color(palette.text_muted)
                                    .size(12.0),
                                );
                                if !self.status.is_empty()
                                    && self.status != lang.tr(Text::StatusReady)
                                {
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        ui.label(
                                            RichText::new(&self.status)
                                                .color(palette.text_secondary)
                                                .size(11.5),
                                        );
                                    });
                                }
                            });
                        });
                    });
            });

        if let Some((path, kind)) = open_recent {
            match kind {
                CircuitKind::Schematic => {
                    self.open_schematic_path(&path);
                }
                CircuitKind::Logic => {
                    self.open_logic_path(&path);
                }
            }
        }
    }

    fn render_schematic_workspace(
        &mut self,
        ctx: &egui::Context,
        palette: &ThemePalette,
        shortcuts: &[ShortcutAction],
        update_available: bool,
    ) {
        let lang = self.lang;
        let editor_circuit_before = self.circuit.clone();
        let mut undo_or_redo_ran = false;

        // Dispatch keyboard shortcuts for Schematic editor
        for &action in shortcuts {
            match action {
                ShortcutAction::NewCircuit => self.new_circuit(),
                ShortcutAction::Open => self.open(),
                ShortcutAction::Save => {
                    self.save();
                }
                ShortcutAction::SaveAs => {
                    self.save_as();
                }
                ShortcutAction::Undo if self.active_tab != 1 => {
                    self.undo();
                    undo_or_redo_ran = true;
                }
                ShortcutAction::Redo if self.active_tab != 1 => {
                    self.redo();
                    undo_or_redo_ran = true;
                }
                ShortcutAction::Cut if self.active_tab == 0 => {
                    if !self.selected_components.is_empty() {
                        self.copy_selected_components();
                        if let Some(fragment) = &self.clipboard
                            && let Ok(json) = serde_json::to_string(fragment)
                        {
                            ctx.copy_text(json);
                        }
                        self.delete_selected_components();
                        self.status = lang.tr(Text::StatusCut).into();
                    }
                }
                ShortcutAction::Copy if self.active_tab == 0 => {
                    if !self.selected_components.is_empty() {
                        self.copy_selected_components();
                        if let Some(fragment) = &self.clipboard
                            && let Ok(json) = serde_json::to_string(fragment)
                        {
                            ctx.copy_text(json);
                        }
                    }
                }
                ShortcutAction::Paste if self.active_tab == 0 => {
                    if self.clipboard.is_some() {
                        self.paste_components();
                    }
                }
                ShortcutAction::Duplicate if self.active_tab == 0 => {
                    self.duplicate_selected_components();
                }
                ShortcutAction::SelectAll if self.active_tab == 0 => {
                    self.select_all_components();
                }
                ShortcutAction::Delete if self.active_tab == 0 => {
                    self.delete_selected_components();
                }
                ShortcutAction::Rotate if self.active_tab == 0 => {
                    self.rotate_selected_components();
                }
                ShortcutAction::ToggleWire if self.active_tab == 0 => {
                    self.wire_mode = !self.wire_mode;
                    self.wire_mode_auto = false;
                    if !self.wire_mode {
                        self.wire_start = None;
                        self.wire_points.clear();
                        self.wire_dragging = false;
                    }
                }
                ShortcutAction::TogglePan => {
                    self.hand = !self.hand;
                }
                ShortcutAction::Cancel => {
                    self.wire_mode = false;
                    self.wire_mode_auto = false;
                    self.wire_start = None;
                    self.wire_points.clear();
                    self.wire_dragging = false;
                    self.placing_kind = None;
                    self.dragging = None;
                    self.hand = false;
                }
                ShortcutAction::ZoomIn => self.zoom_in(),
                ShortcutAction::ZoomOut => self.zoom_out(),
                ShortcutAction::ResetZoom => self.reset_view(),
                ShortcutAction::StartOrUpdateSim => self.start_or_update_simulation(),
                _ => {}
            }
        }

        if self.component_drag_origin.is_some() {
            self.wire_drag_origin = None;
            self.wire_endpoint_drag_origin = None;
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

                    // Mode pill tabs (Schematic / Simulation)
                    let schem_active = self.active_tab == 0;
                    let schem_fill = if schem_active {
                        palette.accent
                    } else {
                        palette.surface_elevated
                    };
                    let schem_fg = if schem_active {
                        ThemePalette::contrasting_text(palette.accent)
                    } else {
                        palette.text_primary
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(lang.tr(Text::Schematic))
                                    .color(schem_fg)
                                    .strong(),
                            )
                            .fill(schem_fill)
                            .corner_radius(CornerRadius::same(4)),
                        )
                        .clicked()
                    {
                        self.active_tab = 0;
                    }
                    if self.simulation_circuit.is_some() {
                        let sim_active = self.active_tab == 1;
                        let sim_fill = if sim_active {
                            palette.accent
                        } else {
                            palette.surface_elevated
                        };
                        let sim_fg = if sim_active {
                            ThemePalette::contrasting_text(palette.accent)
                        } else {
                            palette.text_primary
                        };
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(lang.tr(Text::Simulation))
                                        .color(sim_fg)
                                        .strong(),
                                )
                                .fill(sim_fill)
                                .corner_radius(CornerRadius::same(4)),
                            )
                            .clicked()
                        {
                            self.active_tab = 1;
                        }
                    }

                    ui.separator();

                    // Pan & Wire tools
                    ui.toggle_value(&mut self.hand, lang.tr(Text::PanView))
                        .on_hover_text(lang.tr(Text::PanViewTooltip));

                    let was_wire_mode = self.wire_mode;
                    ui.add_enabled_ui(self.active_tab != 1, |ui| {
                        ui.toggle_value(&mut self.wire_mode, lang.tr(Text::ConnectTerminals))
                            .on_hover_text(lang.tr(Text::WireHelp));
                    });
                    if was_wire_mode != self.wire_mode {
                        self.wire_mode_auto = false;
                        if !self.wire_mode {
                            self.wire_start = None;
                            self.wire_points.clear();
                            self.wire_dragging = false;
                        }
                    }
                    if self.wire_start.is_some()
                        && !self.wire_dragging
                        && !self.wire_points.is_empty()
                        && ui.small_button(lang.tr(Text::FinishWire)).clicked()
                    {
                        let start = self.wire_start.unwrap();
                        let mut points = self.wire_points.clone();
                        let end = points.pop().unwrap();
                        self.commit_wire(start, end, points);
                    }

                    ui.separator();

                    // Wire color dot swatches
                    ui.label(
                        RichText::new(lang.tr(Text::WireColor))
                            .color(palette.text_secondary)
                            .size(12.0),
                    );
                    for (name_key, color) in [
                        (Text::ColorBlue, WIRE_BLUE),
                        (Text::ColorOrange, WIRE_ORANGE),
                        (Text::ColorGreen, WIRE_GREEN),
                    ] {
                        ui.push_id(("wire-color", name_key), |ui| {
                            if ui
                                .selectable_label(
                                    self.wire_color == color,
                                    RichText::new("●")
                                        .size(14.0)
                                        .color(Color32::from_rgb(color[0], color[1], color[2])),
                                )
                                .on_hover_text(lang.tr(name_key))
                                .clicked()
                            {
                                self.wire_color = color;
                            }
                        });
                    }

                    ui.separator();
                    ui.add_sized(
                        [150.0, 20.0],
                        egui::Slider::new(&mut self.grid_step, 18.0..=42.0)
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
                        RichText::new(format!("{}%", (self.zoom * 100.0).round() as i32))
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

                    ui.separator();
                    let sim_label = if self.simulation_circuit.is_some() {
                        lang.tr(Text::UpdateSimulation)
                    } else {
                        lang.tr(Text::StartSimulation)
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
                        self.start_or_update_simulation();
                    }
                });
            });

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
                    if self.active_tab == 0 {
                        let count = self.selected_components.len();
                        let sel_text = match count {
                            0 => lang.tr(Text::NoComponentsSelected).to_owned(),
                            1 => lang.tr(Text::OneComponentSelected).to_owned(),
                            n => match lang {
                                Language::Es => format!("{n} componentes seleccionados"),
                                Language::En => format!("{n} components selected"),
                            },
                        };
                        ui.label(RichText::new(sel_text).color(fg).size(11.5));
                        ui.label(RichText::new("|").color(fg).size(11.0));
                    }
                    let msg = if self.status.is_empty() {
                        lang.tr(Text::StatusReady)
                    } else {
                        &self.status
                    };
                    ui.label(RichText::new(msg).color(fg).size(11.5));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let branch_txt = if update_available {
                            format!("{TRACKED_BRANCH} · {}", lang.tr(Text::UpdateAvailableShort))
                        } else {
                            TRACKED_BRANCH.to_string()
                        };
                        ui.label(RichText::new(branch_txt).color(fg).monospace().size(11.0));
                        ui.label(RichText::new("|").color(fg).size(11.0));
                        let mode_badge = if self.active_tab == 1 {
                            lang.tr(Text::SimulationMode)
                        } else {
                            lang.tr(Text::EditMode)
                        };
                        ui.label(RichText::new(mode_badge).color(fg).strong().size(11.0));
                        ui.label(RichText::new("|").color(fg).size(11.0));
                        ui.label(
                            RichText::new(format!("{}%", (self.zoom * 100.0).round() as i32))
                                .color(fg)
                                .monospace()
                                .size(11.0),
                        );
                    });
                });
            });

        // ---- 4. Left Sidebar (Components Catalog) ----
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
                if self.active_tab == 1 {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(lang.tr(Text::SimNoEditParts))
                            .color(palette.text_secondary)
                            .size(12.0),
                    );
                    return;
                }
                ui.add_space(4.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(lang.tr(Text::SearchCatalog))
                        .desired_width(ui.available_width()),
                );
                ui.add_space(6.0);
                let query = self.search.to_lowercase();
                let mut groups: Vec<(String, Vec<(String, Vec<String>)>)> = Vec::new();
                for item in &self.catalog {
                    let sec_tr = translate_catalog_section(lang, &item.section);
                    let sub_tr = translate_catalog_section(lang, &item.subsection);
                    if query.is_empty()
                        || item.name.to_lowercase().contains(&query)
                        || item.section.to_lowercase().contains(&query)
                        || item.subsection.to_lowercase().contains(&query)
                        || sec_tr.to_lowercase().contains(&query)
                        || sub_tr.to_lowercase().contains(&query)
                    {
                        if let Some((last_section, subsections)) = groups.last_mut()
                            && *last_section == item.section
                        {
                            if let Some((last_subsection, names)) = subsections.last_mut()
                                && *last_subsection == item.subsection
                            {
                                names.push(item.name.clone());
                                continue;
                            }
                            subsections.push((item.subsection.clone(), vec![item.name.clone()]));
                            continue;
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
                            let section_display = translate_catalog_section(lang, &section);
                            ui.push_id(("catalog-section", section.clone()), |ui| {
                                egui::CollapsingHeader::new(section_display)
                                    .id_salt(("catalog-section-header", section.clone()))
                                    .default_open(!query.is_empty() || section == "SALIDAS")
                                    .show(ui, |ui| {
                                        for (subsection, names) in subsections {
                                            let sub_display =
                                                translate_catalog_section(lang, &subsection);
                                            ui.push_id(
                                                ("catalog-subsection", subsection.clone()),
                                                |ui| {
                                                    egui::CollapsingHeader::new(sub_display)
                                                        .id_salt((
                                                            "catalog-subsection-header",
                                                            section.clone(),
                                                            subsection.clone(),
                                                        ))
                                                        .default_open(
                                                            !query.is_empty()
                                                                || (section == "SALIDAS"
                                                                    && subsection == "LED"),
                                                        )
                                                        .show(ui, |ui| {
                                                            for (index, name) in
                                                                names.into_iter().enumerate()
                                                            {
                                                                ui.push_id(
                                                                    ("catalog-item", index),
                                                                    |ui| {
                                                                        let response = ui.add(
                                                                            egui::Button::new(&name)
                                                                                .sense(
                                                                                    Sense::click_and_drag(),
                                                                                ),
                                                                        );
                                                                        if response.clicked() {
                                                                            self.preview =
                                                                                Some(name.clone());
                                                                            self.placing_kind =
                                                                                None;
                                                                        }
                                                                        let lower =
                                                                            name.to_lowercase();
                                                                        if lower
                                                                            .contains("osciloscopio")
                                                                            || lower.contains(
                                                                                "voltímetro",
                                                                            )
                                                                            || lower.contains(
                                                                                "amperímetro",
                                                                            )
                                                                        {
                                                                            response.context_menu(
                                                                                |ui| {
                                                                                    if lower.contains("osciloscopio") {
                                                                                        if ui.button(lang.tr(Text::OpenOscilloscope)).clicked() {
                                                                                            self.show_scope = true;
                                                                                            ui.close();
                                                                                        }
                                                                                    } else if ui.button(lang.tr(Text::OpenMeters)).clicked() {
                                                                                        self.show_meter = true;
                                                                                        ui.close();
                                                                                    }
                                                                                },
                                                                            );
                                                                        }
                                                                        if response.hovered() {
                                                                            ui.ctx().set_cursor_icon(
                                                                                egui::CursorIcon::Grab,
                                                                            );
                                                                        }
                                                                    },
                                                                );
                                                            }
                                                        });
                                                },
                                            );
                                        }
                                    });
                            });
                        }
                    });
            });

        // ---- 5. Right Sidebar (Preview + Selected Palette) ----
        egui::SidePanel::right("selection")
            .resizable(true)
            .default_width(230.0)
            .frame(
                Frame::NONE
                    .fill(palette.panel_bg)
                    .inner_margin(Margin::same(10)),
            )
            .show(ctx, |ui| {
                if self.active_tab == 0
                    && let Some(name) = &self.preview
                    && let Some(item) = self.catalog.iter().find(|item| &item.name == name)
                {
                    ui.heading(RichText::new(name).color(palette.text_primary).strong());
                    let mut example = Circuit::default();
                    example.place_catalog(
                        name.clone(),
                        Point::default(),
                        self.logic_editor.chip(name),
                    );
                    let c = &example.components[0];
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), (c.chip_height() * 68. + 32.).max(100.)),
                        Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(6), palette.canvas_bg);
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(6),
                        Stroke::new(1.0_f32, palette.border),
                        StrokeKind::Inside,
                    );
                    parts::symbol(
                        ui.painter(),
                        c,
                        rect.center(),
                        34.,
                        palette.symbol_stroke,
                        palette.canvas_bg,
                        false,
                    );
                    for (pos, label) in c.terminals().iter().zip(c.pin_labels()) {
                        let pin = rect.center() + Vec2::new(pos.x as f32, pos.y as f32) * 34.;
                        ui.painter()
                            .circle_filled(pin, 3., palette.accent_secondary);
                        let (offset, align) = parts::pin_label(c, *pos);
                        ui.painter().text(
                            pin + offset,
                            align,
                            label,
                            FontId::proportional(12.),
                            palette.text_primary,
                        );
                    }
                    let desc = match name.as_str() {
                        "Osciloscopio" => match lang {
                            Language::Es => "Conecta SIG al nodo que quieras medir y REF al retorno. Al iniciar la simulación se abrirá la ventana de la señal.".to_string(),
                            Language::En => "Connect SIG to the node you want to measure and REF to ground/return. Starting simulation opens the waveform window.".to_string(),
                        },
                        "Voltímetro" => match lang {
                            Language::Es => "Conecta + y − en paralelo con la pieza que quieres medir.".to_string(),
                            Language::En => "Connect + and − in parallel across the component to measure voltage.".to_string(),
                        },
                        "Amperímetro" => match lang {
                            Language::Es => "Colócalo sobre un tramo recto para insertarlo en serie, o conecta sus pines en serie con la carga.".to_string(),
                            Language::En => "Drop onto a straight wire segment to insert in series, or wire in series with the load.".to_string(),
                        },
                        _ if c.chip.is_some() => translate_catalog_description(
                            lang,
                            "Mis chips",
                            "Circuito combinacional guardado. Las entradas conservan los nombres de sus canales y Y entrega el resultado.",
                        ),
                        _ => translate_catalog_description(
                            lang,
                            &item.subsection,
                            parts::description(&item.subsection),
                        ),
                    };
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(desc)
                            .color(palette.text_secondary)
                            .size(12.0),
                    );
                    ui.add_space(6.0);
                    if ui.button(lang.tr(Text::SelectToPlace)).clicked() {
                        if !self.selected.contains(name) {
                            self.selected.push(name.clone());
                        }
                        self.placing_kind = Some(name.clone());
                    }
                    ui.separator();
                }
                ui.heading(
                    RichText::new(lang.tr(Text::Selected))
                        .color(palette.text_primary)
                        .strong(),
                );
                if self.active_tab == 1 {
                    ui.label(
                        RichText::new(lang.tr(Text::SimNoAddParts))
                            .color(palette.text_secondary)
                            .size(12.0),
                    );
                    return;
                }
                ui.label(
                    RichText::new(lang.tr(Text::ClickOrDragHint))
                        .color(palette.text_secondary)
                        .size(11.5),
                );
                ui.add_space(4.0);
                let mut remove = None;
                egui::ScrollArea::vertical()
                    .max_height(240.0)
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
                                            "{}: {name}",
                                            lang.tr(Text::Place)
                                        );
                                    }
                                    if ui.button(lang.tr(Text::Place)).clicked() {
                                        self.placing_kind = Some(name.clone());
                                        self.status = format!(
                                            "{}: {name}",
                                            lang.tr(Text::Place)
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

        // ---- 6. Central Schematic / Simulation Canvas ----
        let showing_simulation = self.active_tab == 1 && self.simulation_circuit.is_some();
        if showing_simulation {
            std::mem::swap(&mut self.circuit, self.simulation_circuit.as_mut().unwrap());
        }
        let canvas_bg = palette.canvas_bg;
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
                ctx.request_repaint_after(Duration::from_millis(33));
            }
        }
        let dc_result = showing_simulation.then(|| dc::measure_at(&self.circuit, time));

        egui::CentralPanel::default()
            .frame(Frame::NONE.fill(canvas_bg))
            .show(ctx, |ui| {
                let is_simulation_view = self.active_tab == 1;
                if is_simulation_view {
                    Frame::NONE
                        .fill(palette.panel_bg)
                        .inner_margin(Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(lang.tr(Text::Simulation))
                                        .color(palette.text_primary)
                                        .strong(),
                                );
                                if ui.button(lang.tr(Text::Oscilloscope)).clicked() {
                                    self.show_scope = true;
                                }
                                if ui.button(lang.tr(Text::Meters)).clicked() {
                                    self.show_meter = true;
                                }
                                ui.label(
                                    RichText::new(lang.tr(Text::SimReadOnlyHint))
                                        .color(palette.text_secondary)
                                        .size(12.0),
                                )
                                .on_hover_text(lang.tr(Text::SimulationIndependentCopy));
                            });
                            if let Some(Err(e)) = &dc_result {
                                ui.label(RichText::new(e).color(palette.danger));
                            }
                        });
                }
                let (rect, response) =
                    ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
                let space_pan =
                    ctx.input(|i| i.key_down(egui::Key::Space)) && !ctx.wants_keyboard_input();
                let hand_active = self.hand || space_pan;
                pan_canvas(ui, &response, hand_active, &mut self.view_offset);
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
                if !is_simulation_view
                    && let Some(drag) = &self.component_drag_origin
                    && let Some(pointer) = ctx.pointer_interact_pos()
                {
                    let center = pointer + drag.pointer_offset;
                    let dx = ((center.x - origin.x) / step).round() as i32 - drag.anchor_position.x;
                    let dy = ((center.y - origin.y) / step).round() as i32 - drag.anchor_position.y;
                    drag.apply(&mut self.circuit, dx, dy);
                }
                let x0 = (origin.x - rect.left()).rem_euclid(step);
                let y0 = (origin.y - rect.top()).rem_euclid(step);
                let grid_color = palette.grid;
                if self.grid_style == 0 {
                    let mut x = rect.left() + x0;
                    while x < rect.right() {
                        painter.line_segment(
                            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                            Stroke::new(0.6_f32, grid_color),
                        );
                        x += step;
                    }
                    let mut y = rect.top() + y0;
                    while y < rect.bottom() {
                        painter.line_segment(
                            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                            Stroke::new(0.6_f32, grid_color),
                        );
                        y += step;
                    }
                } else if self.grid_style == 1 {
                    let mut y = rect.top() + y0;
                    while y < rect.bottom() {
                        let mut x = rect.left() + x0;
                        while x < rect.right() {
                            painter.circle_filled(Pos2::new(x, y), 1.35, grid_color);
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
                    .flat_map(|component| component.terminals())
                    .collect();
                let mut endpoints = HashMap::<Point, usize>::new();
                for wire in &self.circuit.wires {
                    for point in [wire.a, wire.b] {
                        *endpoints.entry(point).or_default() += 1;
                    }
                }
                let junctions: HashSet<_> = self
                    .circuit
                    .wires
                    .iter()
                    .flat_map(|w| w.corners.iter().copied())
                    .filter(|p| endpoints.contains_key(p))
                    .collect();
                let grid_at = |pos: Pos2| Point {
                    x: ((pos.x - origin.x) / step).round() as i32,
                    y: ((pos.y - origin.y) / step).round() as i32,
                };
                let mut tap_target = None;
                let pointer = ctx
                    .pointer_interact_pos()
                    .filter(|p| !hand_active && rect.contains(*p));
                for (wire_index, wire) in self.circuit.wires.iter_mut().enumerate() {
                    let wire_color = Color32::from_rgb(wire.color[0], wire.color[1], wire.color[2]);
                    let path = wire.path();
                    for (segment_index, segment) in path.windows(2).enumerate() {
                        let a = to_screen(segment[0]);
                        let b = to_screen(segment[1]);
                        if !is_simulation_view && self.selected_wire == Some(wire_index) {
                            painter.line_segment(
                                [a, b],
                                Stroke::new(6.0_f32, palette.accent_secondary),
                            );
                        }
                        painter.line_segment([a, b], Stroke::new(3.0_f32, wire_color));
                        if is_simulation_view {
                            continue;
                        }
                        if self.wire_mode {
                            if let Some(pos) = pointer {
                                let point = grid_at(pos);
                                if model::on_segment(point, segment[0], segment[1])
                                    && Rect::from_two_pos(a, b).expand(9.).contains(pos)
                                {
                                    tap_target = Some(point);
                                }
                            }
                            continue;
                        }
                        if self.placing_kind.as_deref() == Some("Amperímetro")
                            || self.dragging.as_deref() == Some("Amperímetro")
                        {
                            continue;
                        }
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
                                        component_pin_points.contains(point)
                                            || junctions.contains(point)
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
                                ui.label(lang.tr(Text::EditWire));
                                for (name_key, color) in [
                                    (Text::ColorBlue, WIRE_BLUE),
                                    (Text::ColorOrange, WIRE_ORANGE),
                                    (Text::ColorGreen, WIRE_GREEN),
                                ] {
                                    if ui
                                        .selectable_label(wire.color == color, lang.tr(name_key))
                                        .clicked()
                                    {
                                        wire.color = color;
                                        ui.close();
                                    }
                                }
                                ui.separator();
                                if ui.button(lang.tr(Text::DeleteWire)).clicked() {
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
                    painter.circle_filled(to_screen(wire.a), 5.0, palette.pin_idle);
                    painter.circle_filled(to_screen(wire.b), 5.0, palette.pin_idle);
                }
                let led_states = simulation::led_states(&self.circuit);
                let mut delete_id = None;
                let mut clicked_terminal = None;
                let mut terminal_positions = Vec::new();
                let mut moved_terminals = Vec::new();
                let mut started_wire_this_frame = false;
                let mut wire_endpoint_clicked_for_route = false;
                let mut start_drag = None;
                let mut component_interaction = false;
                for c in self.circuit.components.iter_mut() {
                    let p = to_screen(c.pos);
                    let half = c.half_size(step);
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
                    if !is_simulation_view
                        && !self.wire_mode
                        && res.drag_started()
                        && let Some(pointer) = ctx.pointer_interact_pos()
                    {
                        if !self.selected_components.contains(&c.id) {
                            self.selected_components.clear();
                            self.selected_components.insert(c.id);
                        }
                        self.selected_wire = None;
                        self.wire_drag_origin = None;
                        start_drag = Some((c.pos, p - pointer));
                    }
                    let kind = c.kind.to_lowercase();
                    let is_led = kind.starts_with("led ");
                    let is_switch = kind.starts_with("interruptor") || kind.starts_with("pulsador");
                    let readings = dc_result.as_ref().and_then(|r| r.as_ref().ok());
                    let current = readings.and_then(|r| r.amps.get(&c.id)).copied();
                    let active = if is_led {
                        is_simulation_view
                            && current.map_or_else(
                                || led_states.get(&c.id) == Some(&true),
                                |i| i > 1e-7,
                            )
                    } else if kind.starts_with("relevador") {
                        readings.is_some_and(|r| r.relays.contains(&c.id))
                    } else {
                        c.enabled
                    };
                    let digital = c.chip.is_some() || logic::gate_name(&c.kind).is_some();
                    let high = digital
                        && readings
                            .and_then(|r| r.volts.get(&c.id))
                            .is_some_and(|v| *v >= 2.5);
                    parts::symbol(
                        &painter,
                        c,
                        p,
                        step,
                        if high {
                            palette.success
                        } else {
                            palette.symbol_stroke
                        },
                        canvas_bg,
                        active,
                    );
                    if self.show_direction
                        && let Some(i) = current.filter(|i| i.abs() > 1e-9)
                    {
                        let (a, b) = c.pins();
                        let axis = (to_screen(b) - to_screen(a)).normalized();
                        let side = Vec2::new(-axis.y, axis.x);
                        let arrow = axis * (i.signum() as f32) * step * 0.75;
                        painter.arrow(
                            p + side * step * 0.72 - arrow * 0.5,
                            arrow,
                            Stroke::new(1.8_f32, palette.success),
                        );
                    }
                    if !is_simulation_view && self.selected_components.contains(&c.id) {
                        painter.rect_stroke(
                            shape.expand(3.0),
                            7.0,
                            Stroke::new(2.0_f32, palette.accent_secondary),
                            StrokeKind::Outside,
                        );
                    }
                    for (pin_index, pin) in old_pins.iter().copied().enumerate() {
                        let pin_pos = to_screen(pin);
                        let pin_color = if self.wire_start == Some(pin) {
                            palette.accent_secondary
                        } else if self.wire_mode {
                            palette.success
                        } else {
                            palette.pin_idle
                        };
                        painter.circle_filled(pin_pos, 5.0, pin_color);
                        let (offset, align) = parts::pin_label(c, pin);
                        painter.text(
                            pin_pos + offset,
                            align,
                            c.pin_labels()[pin_index],
                            FontId::proportional(11.),
                            palette.text_primary,
                        );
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
                                self.status = lang.tr(Text::WireHelp).into();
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
                                    self.status = lang.tr(Text::WireHelp).into();
                                } else {
                                    clicked_terminal = Some(pin);
                                }
                            }
                        }
                    }
                    let mut caption = c.label.clone();
                    if let Some(error) = readings.and_then(|r| r.meter_errors.get(&c.id)) {
                        caption.push_str(&format!("  {error}"));
                    }
                    if model::is_resistor(&c.kind) {
                        caption.push_str(&format!("  {} Ω", c.value));
                    }
                    if (kind == "voltímetro" || (self.show_voltage && kind != "amperímetro"))
                        && let Some(v) = readings.and_then(|r| r.volts.get(&c.id))
                    {
                        caption.push_str(&format!("  {v:.4} V"));
                    }
                    if (kind == "amperímetro" || (self.show_current && kind != "voltímetro"))
                        && let Some(i) = current
                    {
                        caption.push_str(&format!("  {:.3} mA", i * 1000.));
                    }
                    painter.text(
                        match c.rotation % 360 {
                            0 => shape.center_top() - Vec2::new(0., 6.),
                            180 => shape.center_bottom() + Vec2::new(0., 14.),
                            90 => shape.right_center() + Vec2::new(12., 0.),
                            _ => shape.left_center() - Vec2::new(12., 0.),
                        },
                        match c.rotation % 360 {
                            0 => Align2::CENTER_BOTTOM,
                            180 => Align2::CENTER_TOP,
                            90 => Align2::LEFT_CENTER,
                            _ => Align2::RIGHT_CENTER,
                        },
                        caption,
                        FontId::proportional((12.0 * self.zoom).clamp(8.0, 18.0)),
                        palette.text_primary,
                    );
                    if is_simulation_view && kind.contains("momentáneo") {
                        let pressed = res.is_pointer_button_down_on();
                        if c.enabled != pressed {
                            c.enabled = pressed;
                            ctx.request_repaint();
                        }
                    } else if is_simulation_view && is_switch && res.clicked() {
                        c.enabled = !c.enabled;
                        ctx.request_repaint();
                    }
                    if !is_simulation_view && self.wire_start.is_none() {
                        res.context_menu(|ui| {
                            if ui.button(lang.tr(Text::EditProperties)).clicked() {
                                self.edit = Some(PartEdit {
                                    id: c.id,
                                    name: c.label.clone(),
                                    value: c.value.to_string(),
                                    led_color: is_led.then_some(c.led_color),
                                    control_ohms: kind
                                        .starts_with("relevador")
                                        .then(|| c.control_ohms.unwrap_or(400.).to_string()),
                                    ac: (c.kind == model::AC_GENERATOR).then(|| {
                                        let a = c.ac.unwrap_or_default();
                                        (a.hz.to_string(), a.waveform)
                                    }),
                                });
                                ui.close();
                            }
                            if is_switch {
                                ui.label(
                                    RichText::new(lang.tr(Text::SwitchInSimHint))
                                        .color(palette.text_secondary)
                                        .size(11.5),
                                );
                            }
                            if ui.button(lang.tr(Text::Rotate90)).clicked() {
                                let old_pins = c.terminals();
                                c.rotate_clockwise();
                                moved_terminals.push((old_pins, c.terminals()));
                                self.status = format!("{} -> {}°", c.label, c.rotation);
                                ui.close();
                            }
                            if ui.button(lang.tr(Text::DeleteComponent)).clicked() {
                                delete_id = Some(c.id);
                                ui.close();
                            }
                        });
                    } else if is_simulation_view && is_switch {
                        res.context_menu(|ui| {
                            ui.checkbox(&mut c.enabled, lang.tr(Text::ClosedOn));
                        });
                    }
                }
                if !hand_active && !is_simulation_view && !self.wire_mode {
                    if response.drag_started()
                        && !component_interaction
                        && !wire_interaction
                        && let Some(pointer) = ctx.pointer_interact_pos()
                    {
                        self.selection_box = Some((pointer, pointer));
                    }
                    if let (Some((start, _)), Some(pointer)) =
                        (self.selection_box, ctx.pointer_interact_pos())
                    {
                        self.selection_box = Some((start, pointer));
                    }
                    if let Some((start, end)) = self.selection_box {
                        let selection_rect = Rect::from_two_pos(start, end);
                        painter.rect_filled(selection_rect, 0.0, palette.selection_fill);
                        painter.rect_stroke(
                            selection_rect,
                            0.0,
                            Stroke::new(1.5_f32, palette.accent_secondary),
                            StrokeKind::Inside,
                        );
                        if ctx.input(|input| input.pointer.primary_released()) {
                            self.selected_components = self
                                .circuit
                                .components
                                .iter()
                                .filter_map(|component| {
                                    let center = to_screen(component.pos);
                                    let half = component.half_size(step);
                                    Rect::from_center_size(center, half * 2.0)
                                        .intersects(selection_rect)
                                        .then_some(component.id)
                                })
                                .collect();
                            self.selected_wire = None;
                            self.selection_box = None;
                            self.status.clear();
                        }
                    } else if response.clicked() && !component_interaction && !wire_interaction {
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
                    painter.circle_filled(pos, 5.5, palette.pin_idle);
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
                            self.status = lang.tr(Text::WireHelp).into();
                        }
                    }
                    if response.drag_started() && self.wire_mode && self.wire_start.is_none() {
                        self.wire_start = Some(point);
                        self.wire_dragging = true;
                        self.wire_points.clear();
                    } else if response.drag_started()
                        && !self.wire_mode
                        && let Some(wire) = self.circuit.wires.get(wire_index)
                    {
                        self.wire_endpoint_drag_origin = Some(WireEndpointDragOrigin {
                            index: wire_index,
                            is_a,
                            original: wire.clone(),
                            anchored_to_component: component_pin_points.contains(&point),
                        });
                    }
                }
                if let Some(tap) = tap_target {
                    terminal_positions.push((tap, to_screen(tap)));
                    painter.circle_stroke(
                        to_screen(tap),
                        7.,
                        Stroke::new(2.0_f32, palette.success),
                    );
                    if self.wire_mode
                        && ctx.input(|i| i.pointer.primary_clicked())
                        && clicked_terminal.is_none()
                    {
                        clicked_terminal = Some(tap);
                        wire_endpoint_clicked_for_route = true;
                    }
                    if self.wire_mode
                        && self.wire_start.is_none()
                        && ctx.input(|i| i.pointer.primary_pressed())
                    {
                        self.wire_start = Some(tap);
                        self.wire_points.clear();
                        self.wire_dragging = true;
                        started_wire_this_frame = true;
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
                if let Some(drag) = &self.wire_endpoint_drag_origin
                    && let (Some(pointer), Some(wire)) = (
                        ctx.pointer_interact_pos(),
                        self.circuit.wires.get_mut(drag.index),
                    )
                {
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
                if let Some((pos, offset)) = start_drag {
                    self.component_drag_origin = Some(ComponentDragOrigin::new(
                        &self.circuit,
                        &self.selected_components,
                        pos,
                        offset,
                    ));
                    self.wire_endpoint_drag_origin = None;
                }
                if self.component_drag_origin.is_none() {
                    for (old_pins, new_pins) in moved_terminals {
                        for wire in &mut self.circuit.wires {
                            for end in [&mut wire.a, &mut wire.b] {
                                if let Some(i) = old_pins.iter().position(|p| p == end) {
                                    *end = new_pins[i];
                                }
                            }
                            wire.keep_orthogonal();
                        }
                    }
                }
                if ctx.input(|i| i.pointer.primary_released()) {
                    if let Some(drag) = self.wire_endpoint_drag_origin.take()
                        && let Some(wire) = self.circuit.wires.get(drag.index)
                    {
                        let end = if drag.is_a { wire.a } else { wire.b };
                        self.circuit.tap_wire(end, Some(drag.index));
                    }
                    self.component_drag_origin = None;
                }
                if let Some(id) = delete_id {
                    if let Some(component) = self.circuit.components.iter().find(|c| c.id == id) {
                        let pins = component.terminals();
                        self.circuit
                            .wires
                            .retain(|w| !pins.contains(&w.a) && !pins.contains(&w.b));
                    }
                    self.circuit.components.retain(|c| c.id != id);
                    self.selected_components.remove(&id);
                }
                let pointer_pos = ctx.pointer_interact_pos().filter(|_| !hand_active);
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
                    self.status = lang.tr(Text::StatusWireEndedRightClick).into();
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
                                self.wire_points
                                    .extend(model::orthogonal_corners(last, point));
                                if self.wire_points.last().copied() != Some(point) {
                                    self.wire_points.push(point);
                                }
                            }
                            self.status = lang.tr(Text::WireHelp).into();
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
                            self.status = lang.tr(Text::WireHelp).into();
                        }
                    } else if grid_click
                        && let Some(pos) = pointer_pos
                    {
                        let point = point_at(pos);
                        if let Some(start) = self.wire_start {
                            let last = self.wire_points.last().copied().unwrap_or(start);
                            self.wire_points
                                .extend(model::orthogonal_corners(last, point));
                            if self.wire_points.last().copied() != Some(point) {
                                self.wire_points.push(point);
                            }
                            self.status = lang.tr(Text::WireHelp).into();
                        } else {
                            self.wire_start = Some(point);
                            self.wire_points.clear();
                            self.status = lang.tr(Text::WireHelp).into();
                        }
                    }
                }
                let released_on_grid = ctx.input(|i| i.pointer.primary_released())
                    && pointer_pos.is_some_and(|pos| rect.contains(pos));
                let placement_payload = if is_simulation_view || hand_active {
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
                    self.circuit
                        .place_catalog((*kind).clone(), pos, self.logic_editor.chip(&kind));
                    self.status = format!("{}: {kind}", lang.tr(Text::Place));
                    self.dragging = None;
                    self.placing_kind = None;
                } else if (released_on_grid || grid_click)
                    && !is_simulation_view
                    && !self.wire_mode
                    && !wire_completed_this_frame
                    && !wire_interaction
                    && let Some(kind) = self.dragging.take().or_else(|| self.placing_kind.take())
                {
                    let p = pointer_pos.unwrap_or(origin);
                    let pos = Point {
                        x: ((p.x - origin.x) / step).round() as i32,
                        y: ((p.y - origin.y) / step).round() as i32,
                    };
                    self.circuit
                        .place_catalog(kind.clone(), pos, self.logic_editor.chip(&kind));
                    self.status = format!("{}: {kind}", lang.tr(Text::Place));
                    self.dragging = None;
                    self.placing_kind = None;
                }
                if ctx.input(|i| i.pointer.primary_released()) && !released_on_grid {
                    self.dragging = None;
                }
                if let Some(start) = self.wire_start {
                    let start_pos = to_screen(start);
                    painter.circle_filled(start_pos, 7.0, palette.accent_secondary);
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
                        Align2::CENTER_CENTER,
                        if is_simulation_view {
                            lang.tr(Text::EmptySimHint)
                        } else {
                            lang.tr(Text::EmptyCanvasHint)
                        },
                        FontId::proportional(16.0),
                        palette.text_muted,
                    );
                }
            });
        if showing_simulation {
            std::mem::swap(&mut self.circuit, self.simulation_circuit.as_mut().unwrap());
        }

        // ---- 7. Component Properties Modal ----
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
            egui::Window::new(lang.tr(Text::PartProperties))
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label(lang.tr(Text::Name));
                    ui.text_edit_singleline(name);
                    if let Some(color) = led_color.as_mut() {
                        ui.horizontal(|ui| {
                            ui.label(lang.tr(Text::LedColor));
                            ui.color_edit_button_srgb(color);
                        });
                    }
                    let relay = self
                        .circuit
                        .components
                        .iter()
                        .any(|c| c.id == *id && c.kind.starts_with("Relevador"));
                    ui.label(if ac.is_some() {
                        lang.tr(Text::AmplitudePeak)
                    } else if relay {
                        lang.tr(Text::ActuationVoltage)
                    } else {
                        lang.tr(Text::Value)
                    });
                    let field = ui.text_edit_singleline(value);
                    let parsed = value
                        .trim()
                        .replace(',', ".")
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite());
                    let mut settings = None;
                    if let Some((hz, wave)) = ac {
                        ui.label(lang.tr(Text::FrequencyHz));
                        ui.text_edit_singleline(hz);
                        ui.horizontal(|ui| {
                            for (variant, key) in [
                                (model::Waveform::Senoidal, Text::Sine),
                                (model::Waveform::Cuadrada, Text::Square),
                                (model::Waveform::Triangular, Text::Triangle),
                            ] {
                                ui.selectable_value(wave, variant, lang.tr(key));
                            }
                        });
                        if let Ok(hz) = hz.trim().replace(',', ".").parse::<f64>()
                            && hz.is_finite()
                            && hz > 0.
                        {
                            settings = Some(model::AcSettings {
                                hz,
                                waveform: *wave,
                            });
                        }
                    }
                    let resistance = control_ohms.as_mut().and_then(|s| {
                        ui.label(lang.tr(Text::ControlResistance));
                        ui.text_edit_singleline(s);
                        s.trim()
                            .replace(',', ".")
                            .parse::<f64>()
                            .ok()
                            .filter(|r| r.is_finite() && *r > 0.)
                    });
                    let valid = (!relay
                        || (resistance.is_some() && parsed.is_some_and(|v| v > 0.)))
                        && parsed.is_some()
                        && !name.trim().is_empty()
                        && (ac.is_none()
                            || (settings.is_some() && parsed.is_some_and(|v| v >= 0.)));
                    if !valid {
                        ui.label(
                            RichText::new(if ac.is_some() {
                                lang.tr(Text::ValidationAc)
                            } else {
                                lang.tr(Text::ValidationGeneric)
                            })
                            .color(palette.warning),
                        );
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(valid, egui::Button::new(lang.tr(Text::Apply)))
                            .clicked()
                            || (valid
                                && field.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        {
                            if let Some(c) =
                                self.circuit.components.iter_mut().find(|c| c.id == *id)
                            {
                                c.label = name.trim().into();
                                c.value = parsed.unwrap();
                                c.ac = settings;
                                c.control_ohms = resistance;
                                if let Some(color) = led_color {
                                    c.led_color = *color;
                                }
                            }
                            close = true;
                        }
                        if ui.button(lang.tr(Text::Cancel)).clicked() {
                            close = true;
                        }
                    });
                });
            if close {
                self.edit = None;
            }
        }

        // ---- 8. Oscilloscope & Meters ----
        if self.show_scope {
            self.scope.show(
                ctx,
                self.simulation_circuit.as_ref(),
                time,
                &mut self.show_scope,
                lang,
                palette,
            );
        }
        if self.show_meter {
            egui::Window::new(lang.tr(Text::Meters))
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
                                    let heading = match (lang, kind) {
                                        (Language::En, "Voltímetro") => "Voltmeter",
                                        (Language::En, "Amperímetro") => "Ammeter",
                                        _ => kind,
                                    };
                                    ui.heading(heading);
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
                                        ui.label(
                                            RichText::new(lang.tr(Text::NoMeterConnected))
                                                .color(palette.text_secondary),
                                        );
                                    }
                                }
                            }
                            Err(e) => {
                                ui.label(RichText::new(e).color(palette.danger));
                            }
                        }
                    } else {
                        ui.label(lang.tr(Text::StartSimWithMeter));
                    }
                });
        }

        // ---- 9. Undo/Redo History Tracking ----
        let pointer_down = ctx.input(|i| i.pointer.primary_down());
        if !undo_or_redo_ran && self.active_tab != 1 && self.circuit != editor_circuit_before {
            if !self.undo_gesture_open {
                self.push_undo_snapshot(editor_circuit_before);
            }
            self.undo_gesture_open = pointer_down;
        } else if !pointer_down {
            self.undo_gesture_open = false;
        }
    }
}

fn truncate_chars(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars || max_chars < 4 {
        text.to_string()
    } else {
        let mut out: String = text.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}

fn menu_shortcut_button(
    ui: &mut egui::Ui,
    enabled: bool,
    label: &str,
    shortcut: &str,
    palette: &ThemePalette,
) -> bool {
    let mut clicked = false;
    ui.add_enabled_ui(enabled, |ui| {
        let resp = ui.button(label);
        if !shortcut.is_empty() {
            let rect = resp.rect;
            ui.painter().text(
                Pos2::new(rect.right() - 6.0, rect.center().y),
                Align2::RIGHT_CENTER,
                shortcut,
                FontId::monospace(10.5),
                palette.text_muted,
            );
        }
        clicked = resp.clicked();
    });
    clicked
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
        // 1. Lazy-load application logo texture once
        if !self.logo_loaded {
            self.app_logo =
                app_icon::load_logo_texture(ctx, self.settings.custom_icon_path.as_deref());
            self.logo_loaded = true;
        }

        // 2. Poll async update checker
        self.update_checker.poll();
        if self.update_checker.is_checking() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // 3. Apply active VS Code theme
        let palette = self.theme.palette();
        self.theme.apply(ctx);

        // 4. Intercept OS close requests BEFORE rendering
        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_close {
            if self.has_any_unsaved_changes() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.show_close_confirm = true;
            } else {
                self.allow_close = true;
            }
        }

        // 5. Frameless window edge resize handles
        ui_chrome::handle_window_resize_edges(ctx);

        // 6. Sync OS window title when changed
        let active_doc = self.active_document_name();
        let active_dirty = self.active_view_dirty();
        let window_title = if active_doc.is_empty() {
            "Electronics Lab".to_string()
        } else if active_dirty {
            format!("Electronics Lab — {active_doc}*")
        } else {
            format!("Electronics Lab — {active_doc}")
        };
        if window_title != self.last_window_title {
            self.last_window_title = window_title.clone();
            ctx.send_viewport_cmd(ViewportCommand::Title(window_title));
        }

        // Compute update badge info
        let (update_available, update_short_sha, update_url, update_sha) =
            match self.update_checker.status() {
                UpdateStatus::UpdateAvailable { remote, .. } => {
                    let dismissed = self
                        .settings
                        .dismissed_update_sha
                        .as_deref()
                        .is_some_and(|d| d.eq_ignore_ascii_case(&remote.sha));
                    (
                        !dismissed,
                        Some(remote.short_sha.clone()),
                        Some(remote.html_url.clone()),
                        Some(remote.sha.clone()),
                    )
                }
                _ => (false, None, None, None),
            };

        // 7. Dedicated Visual Setup Wizard (Compact First-Run Installer)
        if self.setup_wizard.open {
            let app_logo = self.app_logo.clone();
            let title_action = ui_chrome::show_title_bar(
                ctx,
                &TitleBarProps {
                    active_view: ChromeView::MainMenu,
                    document_name: "",
                    has_unsaved_changes: false,
                    lang: self.lang,
                    palette: &palette,
                    app_logo: app_logo.as_ref(),
                    update_available: false,
                    update_short_sha: None,
                },
                |_| {},
            );
            if title_action == TitleBarAction::RequestClose {
                self.request_exit(ctx);
            }

            let wizard_action = ui_chrome::show_setup_wizard(
                ctx,
                &mut self.setup_wizard,
                &palette,
                app_logo.as_ref(),
            );
            match wizard_action {
                SetupWizardAction::None => {}
                SetupWizardAction::LanguageChanged(new_lang) => {
                    self.set_language(new_lang);
                }
                SetupWizardAction::ThemeChanged(new_theme) => {
                    self.set_theme(new_theme);
                }
                SetupWizardAction::ChooseWorkingDir => {
                    self.choose_working_folder();
                }
                SetupWizardAction::PreferencesChanged => {
                    self.settings.check_updates_on_startup =
                        self.setup_wizard.check_updates_on_startup;
                    self.set_grid_style(self.setup_wizard.grid_style);
                }
                SetupWizardAction::Skip | SetupWizardAction::Finish => {
                    self.settings.setup_completed = true;
                    self.setup_wizard.open = false;
                    self.settings.check_updates_on_startup =
                        self.setup_wizard.check_updates_on_startup;
                    self.grid_style = self.setup_wizard.grid_style.min(2);
                    self.logic_editor.set_grid_style(self.grid_style);
                    self.persist_settings();
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
                }
            }

            if self.show_close_confirm {
                self.render_close_confirm_modal(ctx, &palette);
            }
            return;
        }

        // 8. Global left-aligned custom frameless title bar with integrated menus
        let app_logo = self.app_logo.clone();
        let active_view = self.active_chrome_view();
        let title_action = ui_chrome::show_title_bar(
            ctx,
            &TitleBarProps {
                active_view,
                document_name: &active_doc,
                has_unsaved_changes: active_dirty,
                lang: self.lang,
                palette: &palette,
                app_logo: app_logo.as_ref(),
                update_available,
                update_short_sha: update_short_sha.as_deref(),
            },
            |ui| self.render_title_bar_menus(ui, ctx, &palette),
        );
        match title_action {
            TitleBarAction::None => {}
            TitleBarAction::OpenUpdateModal => self.show_update_modal = true,
            TitleBarAction::RequestClose => self.request_exit(ctx),
        }

        // 9. Global non-intrusive update banner below title bar
        match ui_chrome::show_update_banner(
            ctx,
            self.update_checker.status(),
            self.settings.dismissed_update_sha.as_deref(),
            self.lang,
            &palette,
        ) {
            UpdateBannerAction::None => {}
            UpdateBannerAction::ViewDetails => self.show_update_modal = true,
            UpdateBannerAction::OpenGitHub => {
                if let Some(url) = update_url.as_deref() {
                    Self::open_safe_url(ctx, url);
                }
            }
            UpdateBannerAction::Dismiss => {
                if let Some(sha) = update_sha.clone() {
                    self.settings.dismissed_update_sha = Some(sha);
                    self.persist_settings();
                }
            }
        }

        // 10. Detect shortcuts (suppressed while blocking modals or property editor are open)
        let modal_blocking = self.show_settings_modal
            || self.show_about_modal
            || self.show_close_confirm
            || self.show_update_modal
            || self.show_shortcuts_modal
            || self.edit.is_some();
        let editing_text = ctx
            .memory(|memory| memory.focused())
            .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
        let shortcuts = if modal_blocking {
            Vec::new()
        } else {
            detect_shortcuts(ctx, editing_text)
        };

        // Handle global navigation / help / settings shortcuts
        for &action in &shortcuts {
            match action {
                ShortcutAction::ViewMainMenu => self.switch_view(ChromeView::MainMenu),
                ShortcutAction::ViewSchematic => self.switch_view(ChromeView::Schematic),
                ShortcutAction::ViewLogic => self.switch_view(ChromeView::Logic),
                ShortcutAction::OpenPreferences => self.show_settings_modal = true,
                ShortcutAction::ShowShortcutsHelp => self.show_shortcuts_modal = true,
                _ => {}
            }
        }

        // 11. Render Active Workspace View
        if self.main_menu {
            self.show_main_menu(ctx, &palette);
        } else if self.in_logic {
            // Handle Logic file shortcuts in SimulatorApp so recent circuits are recorded
            for &action in &shortcuts {
                match action {
                    ShortcutAction::NewCircuit => self.logic_editor.new_circuit(self.lang),
                    ShortcutAction::Open => {
                        self.open_logic_dialog();
                    }
                    ShortcutAction::Save => {
                        self.save_logic();
                    }
                    ShortcutAction::SaveAs => {
                        self.save_logic_as();
                    }
                    _ => {}
                }
            }

            let mut host = logic::LogicUiContext {
                lang: self.lang,
                palette: &palette,
                working_dir: self.working_dir.as_deref(),
                update_available,
                shortcuts: &shortcuts,
            };
            let action = self.logic_editor.show(ctx, &mut host);
            match action {
                logic::LogicHostAction::None => {}
                logic::LogicHostAction::ChipsUpdated => self.sync_chip_catalog(),
            }
        } else {
            self.render_schematic_workspace(ctx, &palette, &shortcuts, update_available);
        }

        // 12. Global Modals (Settings, About, Update Details, Shortcuts, Close Confirmation)
        if self.show_settings_modal {
            let mut grid_style = self.grid_style;
            let mut auto_updates = self.settings.check_updates_on_startup;
            let update_status = self.update_checker.status().clone();
            let settings_action = ui_chrome::show_settings_modal(
                ctx,
                &mut self.show_settings_modal,
                self.lang,
                self.theme,
                &palette,
                self.working_dir.as_deref(),
                &mut grid_style,
                &mut auto_updates,
                &update_status,
            );
            if grid_style != self.grid_style {
                self.set_grid_style(grid_style);
            }
            if auto_updates != self.settings.check_updates_on_startup {
                self.settings.check_updates_on_startup = auto_updates;
                self.setup_wizard.check_updates_on_startup = auto_updates;
                self.persist_settings();
            }
            match settings_action {
                SettingsModalAction::None => {}
                SettingsModalAction::LanguageChanged(new_lang) => self.set_language(new_lang),
                SettingsModalAction::ThemeChanged(new_theme) => self.set_theme(new_theme),
                SettingsModalAction::ChooseWorkingDir => self.choose_working_folder(),
                SettingsModalAction::CheckUpdatesNow => self.update_checker.check_async(),
                SettingsModalAction::RunSetupWizard => {
                    self.show_settings_modal = false;
                    self.open_setup_wizard(0);
                }
                SettingsModalAction::PreferencesChanged => {
                    self.persist_settings();
                }
            }
        }

        if self.show_about_modal
            && ui_chrome::show_about_modal(
                ctx,
                &mut self.show_about_modal,
                self.lang,
                &palette,
                self.app_logo.as_ref(),
            )
        {
            Self::open_safe_url(ctx, updater::REPO_WEB_URL);
        }

        if self.show_update_modal {
            match ui_chrome::show_update_modal(
                ctx,
                &mut self.show_update_modal,
                self.update_checker.status(),
                self.lang,
                &palette,
            ) {
                UpdateModalAction::None | UpdateModalAction::RemindLater => {}
                UpdateModalAction::OpenGitHub => {
                    if let Some(url) = update_url.as_deref() {
                        Self::open_safe_url(ctx, url);
                    }
                }
                UpdateModalAction::IgnoreThisCommit => {
                    if let Some(sha) = update_sha {
                        self.settings.dismissed_update_sha = Some(sha);
                        self.persist_settings();
                    }
                }
            }
        }

        if self.show_shortcuts_modal {
            ui_chrome::show_shortcuts_modal(
                ctx,
                &mut self.show_shortcuts_modal,
                self.lang,
                &palette,
            );
        }

        if self.show_close_confirm {
            self.render_close_confirm_modal(ctx, &palette);
        }
    }
}

impl SimulatorApp {
    fn render_close_confirm_modal(&mut self, ctx: &egui::Context, palette: &ThemePalette) {
        let schematic_dirty = self.is_schematic_dirty();
        let logic_dirty = self.logic_editor.is_dirty();
        match ui_chrome::show_close_confirm_modal(
            ctx,
            schematic_dirty,
            logic_dirty,
            self.lang,
            palette,
        ) {
            CloseConfirmAction::None => {}
            CloseConfirmAction::SaveAndExit => {
                let mut all_saved = true;
                if schematic_dirty && !self.save() {
                    all_saved = false;
                }
                if all_saved && logic_dirty && !self.save_logic() {
                    all_saved = false;
                }
                self.show_close_confirm = false;
                if all_saved {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            CloseConfirmAction::DiscardAndExit => {
                self.show_close_confirm = false;
                self.allow_close = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            CloseConfirmAction::Cancel => {
                self.show_close_confirm = false;
            }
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
    let app_settings = AppSettings::load();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Electronics Lab")
        .with_decorations(false);
    viewport = if app_settings.setup_completed {
        viewport
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([960.0, 640.0])
            .with_maximized(true)
    } else {
        viewport
            .with_inner_size([880.0, 680.0])
            .with_min_inner_size([740.0, 560.0])
            .with_maximized(false)
    };
    if let Some(icon) = app_icon::load_window_icon(app_settings.custom_icon_path.as_deref()) {
        viewport = viewport.with_icon(Arc::new(icon));
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Electronics Lab",
        options,
        Box::new(move |_cc| Ok(Box::new(SimulatorApp::from_startup_settings(app_settings)))),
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

    #[test]
    fn schematic_undo_redo_and_dirty_tracking_work() {
        let mut app = SimulatorApp::default();
        assert!(!app.is_schematic_dirty());

        // Add component + record undo snapshot
        let before = app.circuit.clone();
        app.circuit
            .add("Resistencia 1 kΩ".into(), Point { x: 0, y: 0 });
        app.push_undo_snapshot(before);
        assert!(app.is_schematic_dirty());
        assert_eq!(app.circuit.components.len(), 1);

        // Undo reverts back to saved clean state
        app.undo();
        assert!(!app.is_schematic_dirty());
        assert_eq!(app.circuit.components.len(), 0);

        // Redo restores the component and marks dirty again
        app.redo();
        assert!(app.is_schematic_dirty());
        assert_eq!(app.circuit.components.len(), 1);

        // New edit clears redo stack
        let snap2 = app.circuit.clone();
        app.select_all_components();
        app.duplicate_selected_components();
        app.push_undo_snapshot(snap2);
        assert_eq!(app.circuit.components.len(), 2);
        assert!(app.redo_history.is_empty());

        // new_circuit resets dirty state & histories
        app.new_circuit();
        assert!(!app.is_schematic_dirty());
        assert!(app.undo_history.is_empty());
        assert!(app.redo_history.is_empty());
    }

    #[test]
    fn main_menu_and_integrated_title_bar_render_cleanly_in_dark_and_light() {
        for theme in [ThemeId::DarkModern, ThemeId::LightModern] {
            let mut app = SimulatorApp::default();
            app.theme = theme;
            let palette = theme.palette();

            let ctx = egui::Context::default();
            theme.apply(&ctx);
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1360.0, 860.0))),
                ..Default::default()
            };

            // 1. Main menu with empty recent circuits
            let _ = ctx.run(raw.clone(), |c| {
                let tb = ui_chrome::show_title_bar(
                    c,
                    &TitleBarProps {
                        active_view: ChromeView::MainMenu,
                        document_name: "",
                        has_unsaved_changes: false,
                        lang: app.lang,
                        palette: &palette,
                        app_logo: None,
                        update_available: false,
                        update_short_sha: None,
                    },
                    |ui| app.render_title_bar_menus(ui, c, &palette),
                );
                assert_eq!(tb, TitleBarAction::None);
                app.show_main_menu(c, &palette);
            });

            // 2. Main menu with populated recent circuits
            app.settings.recent_circuits.push(settings::RecentCircuit {
                name: "RC Filter".into(),
                path: PathBuf::from("/tmp/rc_filter.json"),
                kind: CircuitKind::Schematic,
                last_opened: "2026-04-12 10:00".into(),
            });
            app.settings.recent_circuits.push(settings::RecentCircuit {
                name: "Half Adder".into(),
                path: PathBuf::from("/tmp/half_adder.json"),
                kind: CircuitKind::Logic,
                last_opened: "2026-04-12 09:30".into(),
            });
            let _ = ctx.run(raw.clone(), |c| {
                app.show_main_menu(c, &palette);
            });

            // 3. Schematic view with integrated 5-menu title bar
            app.switch_view(ChromeView::Schematic);
            let _ = ctx.run(raw.clone(), |c| {
                let tb = ui_chrome::show_title_bar(
                    c,
                    &TitleBarProps {
                        active_view: ChromeView::Schematic,
                        document_name: "rc_filter.json",
                        has_unsaved_changes: false,
                        lang: app.lang,
                        palette: &palette,
                        app_logo: None,
                        update_available: false,
                        update_short_sha: None,
                    },
                    |ui| app.render_title_bar_menus(ui, c, &palette),
                );
                assert_eq!(tb, TitleBarAction::None);
                app.render_schematic_workspace(c, &palette, &[], false);
            });

            // 4. Logic view with integrated 5-menu title bar
            app.switch_view(ChromeView::Logic);
            let _ = ctx.run(raw, |c| {
                let tb = ui_chrome::show_title_bar(
                    c,
                    &TitleBarProps {
                        active_view: ChromeView::Logic,
                        document_name: "half_adder.json",
                        has_unsaved_changes: false,
                        lang: app.lang,
                        palette: &palette,
                        app_logo: None,
                        update_available: false,
                        update_short_sha: None,
                    },
                    |ui| app.render_title_bar_menus(ui, c, &palette),
                );
                assert_eq!(tb, TitleBarAction::None);
                let mut host = logic::LogicUiContext {
                    lang: app.lang,
                    palette: &palette,
                    working_dir: app.working_dir.as_deref(),
                    update_available: false,
                    shortcuts: &[],
                };
                let _ = app.logic_editor.show(c, &mut host);
            });
        }
    }

    #[test]
    fn open_missing_recent_circuit_prunes_entry_gracefully() {
        let mut app = SimulatorApp::default();
        let missing = PathBuf::from("/tmp/definitely_missing_electronics_lab_test_circuit.json");
        app.settings.recent_circuits.push(settings::RecentCircuit {
            name: "missing".into(),
            path: missing.clone(),
            kind: CircuitKind::Schematic,
            last_opened: "2026-04-12 10:00".into(),
        });
        assert!(!app.open_schematic_path(&missing));
        assert!(app.settings.recent_circuits.is_empty());
        assert!(app.status.contains("archivo no encontrado"));
    }
}
