use crate::i18n::Text;
use eframe::egui::{self, Event, InputState, Key};

/// High-level keyboard actions shared across both the Schematic and Logic editors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutAction {
    NewCircuit,
    Open,
    Save,
    SaveAs,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Duplicate,
    SelectAll,
    Delete,
    Rotate,
    ToggleWire,
    TogglePan,
    Cancel,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    StartOrUpdateSim,
    ViewMainMenu,
    ViewSchematic,
    ViewLogic,
    OpenPreferences,
    ShowShortcutsHelp,
}

/// Logical grouping for keyboard shortcuts in the Help modal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutCategory {
    File,
    Edit,
    Canvas,
    Navigation,
}

impl ShortcutCategory {
    /// All categories in display order.
    #[cfg(test)]
    pub const ALL: &'static [ShortcutCategory] = &[
        ShortcutCategory::File,
        ShortcutCategory::Edit,
        ShortcutCategory::Canvas,
        ShortcutCategory::Navigation,
    ];

    /// Localized heading key for this shortcut category.
    pub const fn title(self) -> Text {
        match self {
            Self::File => Text::ShortcutsCategoryFile,
            Self::Edit => Text::ShortcutsCategoryEdit,
            Self::Canvas => Text::ShortcutsCategoryCanvas,
            Self::Navigation => Text::ShortcutsCategoryNavigation,
        }
    }
}

/// Descriptive entry used by the Keyboard Shortcuts modal and UI tooltips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutEntry {
    pub keys: &'static str,
    pub label: Text,
    pub category: ShortcutCategory,
}

const SHORTCUT_ENTRIES: &[ShortcutEntry] = &[
    // File
    ShortcutEntry {
        keys: "Ctrl+N",
        label: Text::NewCircuit,
        category: ShortcutCategory::File,
    },
    ShortcutEntry {
        keys: "Ctrl+O",
        label: Text::Open,
        category: ShortcutCategory::File,
    },
    ShortcutEntry {
        keys: "Ctrl+S",
        label: Text::Save,
        category: ShortcutCategory::File,
    },
    ShortcutEntry {
        keys: "Ctrl+Shift+S",
        label: Text::SaveAs,
        category: ShortcutCategory::File,
    },
    // Edit
    ShortcutEntry {
        keys: "Ctrl+Z",
        label: Text::Undo,
        category: ShortcutCategory::Edit,
    },
    ShortcutEntry {
        keys: "Ctrl+Y / Ctrl+Shift+Z",
        label: Text::Redo,
        category: ShortcutCategory::Edit,
    },
    ShortcutEntry {
        keys: "Ctrl+X",
        label: Text::Cut,
        category: ShortcutCategory::Edit,
    },
    ShortcutEntry {
        keys: "Ctrl+C",
        label: Text::Copy,
        category: ShortcutCategory::Edit,
    },
    ShortcutEntry {
        keys: "Ctrl+V",
        label: Text::Paste,
        category: ShortcutCategory::Edit,
    },
    ShortcutEntry {
        keys: "Ctrl+D",
        label: Text::Duplicate,
        category: ShortcutCategory::Edit,
    },
    ShortcutEntry {
        keys: "Ctrl+A",
        label: Text::SelectAll,
        category: ShortcutCategory::Edit,
    },
    ShortcutEntry {
        keys: "Del / Backspace",
        label: Text::Delete,
        category: ShortcutCategory::Edit,
    },
    ShortcutEntry {
        keys: "R",
        label: Text::Rotate90,
        category: ShortcutCategory::Edit,
    },
    // Canvas
    ShortcutEntry {
        keys: "W",
        label: Text::ConnectTerminals,
        category: ShortcutCategory::Canvas,
    },
    ShortcutEntry {
        keys: "H",
        label: Text::PanView,
        category: ShortcutCategory::Canvas,
    },
    ShortcutEntry {
        keys: "Esc",
        label: Text::Cancel,
        category: ShortcutCategory::Canvas,
    },
    ShortcutEntry {
        keys: "Ctrl++ / Ctrl+=",
        label: Text::ZoomIn,
        category: ShortcutCategory::Canvas,
    },
    ShortcutEntry {
        keys: "Ctrl+-",
        label: Text::ZoomOut,
        category: ShortcutCategory::Canvas,
    },
    ShortcutEntry {
        keys: "Ctrl+0",
        label: Text::ResetView,
        category: ShortcutCategory::Canvas,
    },
    ShortcutEntry {
        keys: "F5",
        label: Text::StartSimulation,
        category: ShortcutCategory::Canvas,
    },
    // Navigation
    ShortcutEntry {
        keys: "Ctrl+1",
        label: Text::MainMenu,
        category: ShortcutCategory::Navigation,
    },
    ShortcutEntry {
        keys: "Ctrl+2",
        label: Text::Schematic,
        category: ShortcutCategory::Navigation,
    },
    ShortcutEntry {
        keys: "Ctrl+3",
        label: Text::LogicCircuits,
        category: ShortcutCategory::Navigation,
    },
    ShortcutEntry {
        keys: "Ctrl+,",
        label: Text::Preferences,
        category: ShortcutCategory::Navigation,
    },
    ShortcutEntry {
        keys: "F1 / Ctrl+/",
        label: Text::Shortcuts,
        category: ShortcutCategory::Navigation,
    },
];

/// Returns all documented keyboard shortcuts for the Help modal and tooltips.
pub fn all_shortcuts() -> &'static [ShortcutEntry] {
    SHORTCUT_ENTRIES
}

/// Returns the compact canonical shortcut hint string for menus and tooltips.
pub const fn shortcut_hint(action: ShortcutAction) -> &'static str {
    match action {
        ShortcutAction::NewCircuit => "Ctrl+N",
        ShortcutAction::Open => "Ctrl+O",
        ShortcutAction::Save => "Ctrl+S",
        ShortcutAction::SaveAs => "Ctrl+Shift+S",
        ShortcutAction::Undo => "Ctrl+Z",
        ShortcutAction::Redo => "Ctrl+Y",
        ShortcutAction::Cut => "Ctrl+X",
        ShortcutAction::Copy => "Ctrl+C",
        ShortcutAction::Paste => "Ctrl+V",
        ShortcutAction::Duplicate => "Ctrl+D",
        ShortcutAction::SelectAll => "Ctrl+A",
        ShortcutAction::Delete => "Del",
        ShortcutAction::Rotate => "R",
        ShortcutAction::ToggleWire => "W",
        ShortcutAction::TogglePan => "H",
        ShortcutAction::Cancel => "Esc",
        ShortcutAction::ZoomIn => "Ctrl++",
        ShortcutAction::ZoomOut => "Ctrl+-",
        ShortcutAction::ResetZoom => "Ctrl+0",
        ShortcutAction::StartOrUpdateSim => "F5",
        ShortcutAction::ViewMainMenu => "Ctrl+1",
        ShortcutAction::ViewSchematic => "Ctrl+2",
        ShortcutAction::ViewLogic => "Ctrl+3",
        ShortcutAction::OpenPreferences => "Ctrl+,",
        ShortcutAction::ShowShortcutsHelp => "F1",
    }
}

/// Detects all active keyboard shortcuts triggered during the current frame.
///
/// When `editing_text` is `true` (for example, when a `TextEdit` widget has keyboard focus),
/// single-key canvas tools (`R`, `W`, `H`, `Delete`, `Backspace`, `Escape`) and text-conflicting
/// editing chords (`Ctrl+C/X/V/A/Z/Y/D`) are suppressed while global window shortcuts
/// (`Ctrl+S`, `Ctrl+Shift+S`, `Ctrl+N`, `Ctrl+O`, `F1`, `F5`, `Ctrl+1/2/3`, `Ctrl+,`) remain active.
pub fn detect_shortcuts(ctx: &egui::Context, editing_text: bool) -> Vec<ShortcutAction> {
    ctx.input(|i| detect_shortcuts_from_input(i, editing_text))
}

/// Pure input-state shortcut detector used by [`detect_shortcuts`] and unit tests.
pub fn detect_shortcuts_from_input(i: &InputState, editing_text: bool) -> Vec<ShortcutAction> {
    let mut actions = Vec::new();
    let push = |list: &mut Vec<ShortcutAction>, action: ShortcutAction| {
        if !list.contains(&action) {
            list.push(action);
        }
    };

    // Support both Ctrl (Windows/Linux) and Command (macOS), ignoring AltGr combos.
    let primary = (i.modifiers.ctrl || i.modifiers.command) && !i.modifiers.alt;
    let shift = i.modifiers.shift;
    let plain = !primary && !shift && !i.modifiers.alt;

    // -------------------------------------------------------------------------
    // Global file, simulation, and navigation shortcuts (safe even while typing)
    // -------------------------------------------------------------------------
    if primary && shift && i.key_pressed(Key::S) {
        push(&mut actions, ShortcutAction::SaveAs);
    } else if primary && !shift && i.key_pressed(Key::S) {
        push(&mut actions, ShortcutAction::Save);
    }

    if primary && !shift && i.key_pressed(Key::N) {
        push(&mut actions, ShortcutAction::NewCircuit);
    }
    if primary && !shift && i.key_pressed(Key::O) {
        push(&mut actions, ShortcutAction::Open);
    }

    if plain && i.key_pressed(Key::F5) {
        push(&mut actions, ShortcutAction::StartOrUpdateSim);
    }

    if (plain && i.key_pressed(Key::F1)) || (primary && i.key_pressed(Key::Slash)) {
        push(&mut actions, ShortcutAction::ShowShortcutsHelp);
    }

    if primary && !shift && i.key_pressed(Key::Comma) {
        push(&mut actions, ShortcutAction::OpenPreferences);
    }

    if primary && !shift && i.key_pressed(Key::Num1) {
        push(&mut actions, ShortcutAction::ViewMainMenu);
    }
    if primary && !shift && i.key_pressed(Key::Num2) {
        push(&mut actions, ShortcutAction::ViewSchematic);
    }
    if primary && !shift && i.key_pressed(Key::Num3) {
        push(&mut actions, ShortcutAction::ViewLogic);
    }

    // Zoom shortcuts (Ctrl++ / Ctrl+=, Ctrl+-, Ctrl+0)
    if primary && (i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals)) {
        push(&mut actions, ShortcutAction::ZoomIn);
    }
    if primary && !shift && i.key_pressed(Key::Minus) {
        push(&mut actions, ShortcutAction::ZoomOut);
    }
    if primary && !shift && i.key_pressed(Key::Num0) {
        push(&mut actions, ShortcutAction::ResetZoom);
    }

    if editing_text {
        return actions;
    }

    // -------------------------------------------------------------------------
    // Canvas & circuit-editing shortcuts (suppressed while typing in TextEdit)
    // -------------------------------------------------------------------------

    // Check Redo (Ctrl+Shift+Z or Ctrl+Y) BEFORE Undo (Ctrl+Z) to avoid double-firing.
    if primary && ((shift && i.key_pressed(Key::Z)) || (!shift && i.key_pressed(Key::Y))) {
        push(&mut actions, ShortcutAction::Redo);
    } else if primary && !shift && i.key_pressed(Key::Z) {
        push(&mut actions, ShortcutAction::Undo);
    }

    // Clipboard events + explicit Ctrl+X/C/V fallback (deduplicated via `push`).
    let mut saw_cut_event = false;
    let mut saw_copy_event = false;
    let mut saw_paste_event = false;
    for ev in &i.events {
        match ev {
            Event::Cut => saw_cut_event = true,
            Event::Copy => saw_copy_event = true,
            Event::Paste(_) => saw_paste_event = true,
            _ => {}
        }
    }
    if saw_cut_event || (primary && !shift && i.key_pressed(Key::X)) {
        push(&mut actions, ShortcutAction::Cut);
    }
    if saw_copy_event || (primary && !shift && i.key_pressed(Key::C)) {
        push(&mut actions, ShortcutAction::Copy);
    }
    if saw_paste_event || (primary && !shift && i.key_pressed(Key::V)) {
        push(&mut actions, ShortcutAction::Paste);
    }

    if primary && !shift && i.key_pressed(Key::D) {
        push(&mut actions, ShortcutAction::Duplicate);
    }
    if primary && !shift && i.key_pressed(Key::A) {
        push(&mut actions, ShortcutAction::SelectAll);
    }

    // Single-key canvas tools & actions
    if plain && (i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
        push(&mut actions, ShortcutAction::Delete);
    }
    if plain && i.key_pressed(Key::R) {
        push(&mut actions, ShortcutAction::Rotate);
    }
    if plain && i.key_pressed(Key::W) {
        push(&mut actions, ShortcutAction::ToggleWire);
    }
    if plain && i.key_pressed(Key::H) {
        push(&mut actions, ShortcutAction::TogglePan);
    }
    if plain && i.key_pressed(Key::Escape) {
        push(&mut actions, ShortcutAction::Cancel);
    }

    actions
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Modifiers, RawInput};

    fn run_with_events(
        events: Vec<Event>,
        modifiers: Modifiers,
        editing_text: bool,
    ) -> Vec<ShortcutAction> {
        let ctx = egui::Context::default();
        let mut detected = Vec::new();
        let raw = RawInput {
            modifiers,
            events,
            ..Default::default()
        };
        let _ = ctx.run(raw, |c| {
            detected = detect_shortcuts(c, editing_text);
        });
        detected
    }

    fn key_event(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn all_shortcuts_covers_core_entries_including_ctrl_y_redo() {
        let entries = all_shortcuts();
        assert!(entries.len() >= 25);

        let redo = entries
            .iter()
            .find(|e| e.label == Text::Redo)
            .expect("Redo entry missing");
        assert!(
            redo.keys.contains("Ctrl+Y"),
            "Redo must document Ctrl+Y, got: {}",
            redo.keys
        );
        assert!(
            redo.keys.contains("Ctrl+Shift+Z"),
            "Redo must document Ctrl+Shift+Z, got: {}",
            redo.keys
        );

        let undo = entries
            .iter()
            .find(|e| e.label == Text::Undo)
            .expect("Undo entry missing");
        assert_eq!(undo.keys, "Ctrl+Z");

        let save = entries
            .iter()
            .find(|e| e.label == Text::Save)
            .expect("Save entry missing");
        assert_eq!(save.keys, "Ctrl+S");

        let save_as = entries
            .iter()
            .find(|e| e.label == Text::SaveAs)
            .expect("SaveAs entry missing");
        assert_eq!(save_as.keys, "Ctrl+Shift+S");

        for &cat in ShortcutCategory::ALL {
            assert!(
                entries.iter().any(|e| e.category == cat),
                "Category {cat:?} has no entries"
            );
        }
    }

    #[test]
    fn redo_and_undo_do_not_conflict() {
        let ctrl = Modifiers::CTRL;
        let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;

        assert_eq!(
            run_with_events(vec![key_event(Key::Y, ctrl)], ctrl, false),
            vec![ShortcutAction::Redo]
        );
        assert_eq!(
            run_with_events(vec![key_event(Key::Z, ctrl_shift)], ctrl_shift, false),
            vec![ShortcutAction::Redo]
        );
        assert_eq!(
            run_with_events(vec![key_event(Key::Z, ctrl)], ctrl, false),
            vec![ShortcutAction::Undo]
        );
    }

    #[test]
    fn save_as_does_not_double_fire_save() {
        let ctrl = Modifiers::CTRL;
        let ctrl_shift = Modifiers::CTRL | Modifiers::SHIFT;

        assert_eq!(
            run_with_events(vec![key_event(Key::S, ctrl_shift)], ctrl_shift, false),
            vec![ShortcutAction::SaveAs]
        );
        assert_eq!(
            run_with_events(vec![key_event(Key::S, ctrl)], ctrl, false),
            vec![ShortcutAction::Save]
        );
    }

    #[test]
    fn editing_text_suppresses_text_conflicting_and_single_key_shortcuts() {
        let none = Modifiers::NONE;
        let ctrl = Modifiers::CTRL;

        // Suppressed while typing in a TextEdit
        for key in [
            Key::R,
            Key::W,
            Key::H,
            Key::Delete,
            Key::Backspace,
            Key::Escape,
        ] {
            assert!(
                run_with_events(vec![key_event(key, none)], none, true).is_empty(),
                "Expected {key:?} to be suppressed when editing_text=true"
            );
        }
        for key in [Key::C, Key::X, Key::V, Key::A, Key::Z, Key::Y, Key::D] {
            assert!(
                run_with_events(vec![key_event(key, ctrl)], ctrl, true).is_empty(),
                "Expected Ctrl+{key:?} to be suppressed when editing_text=true"
            );
        }

        // Global shortcuts remain active while editing text
        assert_eq!(
            run_with_events(vec![key_event(Key::S, ctrl)], ctrl, true),
            vec![ShortcutAction::Save]
        );
        assert_eq!(
            run_with_events(vec![key_event(Key::F1, none)], none, true),
            vec![ShortcutAction::ShowShortcutsHelp]
        );
        assert_eq!(
            run_with_events(vec![key_event(Key::F5, none)], none, true),
            vec![ShortcutAction::StartOrUpdateSim]
        );
    }

    #[test]
    fn clipboard_events_deduplicate_with_key_chords() {
        let ctrl = Modifiers::CTRL;
        let events = vec![Event::Copy, key_event(Key::C, ctrl)];
        assert_eq!(
            run_with_events(events, ctrl, false),
            vec![ShortcutAction::Copy]
        );

        let paste_events = vec![Event::Paste("clip".to_string()), key_event(Key::V, ctrl)];
        assert_eq!(
            run_with_events(paste_events, ctrl, false),
            vec![ShortcutAction::Paste]
        );
    }

    #[test]
    fn command_modifier_supports_macos_chords() {
        let cmd = Modifiers::COMMAND;
        assert_eq!(
            run_with_events(vec![key_event(Key::Y, cmd)], cmd, false),
            vec![ShortcutAction::Redo]
        );
        assert_eq!(
            run_with_events(vec![key_event(Key::Num2, cmd)], cmd, false),
            vec![ShortcutAction::ViewSchematic]
        );
    }
}
