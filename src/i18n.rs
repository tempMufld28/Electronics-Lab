use serde::{Deserialize, Serialize};

/// Supported UI languages for Electronics Lab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[default]
    Es,
    En,
}

impl Language {
    /// All supported languages in display order.
    #[allow(dead_code)]
    pub const ALL: &'static [Language] = &[Language::Es, Language::En];

    /// ISO 639-1 language code (`"es"` or `"en"`).
    pub fn code(self) -> &'static str {
        match self {
            Self::Es => "es",
            Self::En => "en",
        }
    }

    /// Parses a language code, falling back to [`Language::Es`].
    pub fn from_code(s: &str) -> Self {
        let normalized = s.trim().to_ascii_lowercase();
        if normalized == "en" || normalized.starts_with("en-") || normalized.starts_with("en_") {
            Self::En
        } else {
            Self::Es
        }
    }

    /// Endonym shown in language selectors.
    pub fn native_name(self) -> &'static str {
        match self {
            Self::Es => "Español",
            Self::En => "English",
        }
    }

    /// Switches between Spanish and English.
    #[allow(dead_code)]
    pub fn toggle(self) -> Self {
        match self {
            Self::Es => Self::En,
            Self::En => Self::Es,
        }
    }

    /// Translates a [`Text`] key into this language without allocation.
    #[inline]
    pub fn tr(self, key: Text) -> &'static str {
        t(self, key)
    }
}

/// Exhaustive set of localized UI text keys across the entire application.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Text {
    // App identity
    AppName,
    UntitledCircuit,

    // Views & Navigation
    MainMenu,
    Schematic,
    LogicCircuits,
    Simulation,
    TruthTables,
    Preferences,
    Shortcuts,
    SetupWizard,

    // Title bar tooltips
    Minimize,
    Maximize,
    Restore,
    Close,
    UnsavedChanges,
    CheckUpdates,
    UpdateAvailableShort,

    // Menus
    MenuFile,
    MenuEdit,
    MenuView,
    MenuGrid,
    MenuPrebuilt,
    MenuExamples,
    MenuPreferences,
    MenuHelp,

    // File actions
    NewCircuit,
    Open,
    Save,
    SaveAs,
    ChooseWorkingFolder,
    ExportSchematicPng,
    ExportLogicPng,
    ExportTruthTableSvg,
    Exit,

    // Edit actions
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Duplicate,
    SelectAll,
    Rotate90,
    Delete,
    DeleteWire,

    // View actions
    OpenOscilloscope,
    OpenMeters,
    SimulationReadings,
    Voltage,
    Current,
    CurrentDirection,
    ZoomIn,
    ZoomOut,
    ResetView,
    Theme,
    LanguageLabel,
    AppImage,
    SelectAppImage,
    ResetAppImage,

    // Grid
    GridLines,
    GridDots,
    GridHidden,
    GridSpacing,

    // Toolbar & Modes
    PanView,
    PanViewTooltip,
    ConnectTerminals,
    FinishWire,
    WireHelp,
    WireColor,
    ColorBlue,
    ColorOrange,
    ColorGreen,
    StartSimulation,
    UpdateSimulation,
    EditMode,
    SimulationMode,
    SimulationIndependentCopy,

    // Panels
    Components,
    SearchCatalog,
    Selected,
    Place,
    SelectToPlace,
    ClickOrDragHint,
    SimNoAddParts,
    SimNoEditParts,
    Oscilloscope,
    Meters,
    NoMeterConnected,
    StartSimWithMeter,

    // Properties modal
    PartProperties,
    Name,
    LedColor,
    AmplitudePeak,
    ActuationVoltage,
    Value,
    FrequencyHz,
    ControlResistance,
    Sine,
    Square,
    Triangle,
    Apply,
    Cancel,
    ValidationAc,
    ValidationGeneric,

    // Logic editor
    InputChannels,
    AddChannel,
    RemoveLastChannel,
    Output,
    RemoveLastGate,
    ChipName,
    CreateChip,
    ChipCreatedMsg,
    Signals,
    ActiveGreenHint,
    NewEditableTable,
    GenerateTableFromCircuit,
    ReplaceCircuitWithTable,
    ToggleBitHint,
    AddCorner,
    ResetPinZero,
    InputsCount,
    Alu1Bit,
    AluHint,
    ConnectEarlierGate,
    PlacePartOnGrid,
    SelectInputPin,

    // Examples
    ExampleAcScope,
    ExampleBasicLed,
    ExampleTwoLeds,
    ExampleAlu,

    // Main menu & Home
    Home,
    SavedCircuits,
    ColumnName,
    ColumnLocation,
    ColumnLastOpened,
    ColumnType,
    NoSavedCircuits,
    BtnNew,
    BtnOpen,
    KindSchematic,
    KindLogic,
    Subtitle,
    QuickStart,
    WorkingFolder,
    ChooseFolder,
    Appearance,
    CheckForUpdatesNow,
    CheckingUpdates,
    UpToDate,
    RunSetupWizard,
    CustomAppIconHint,

    // Settings & About modals / buttons
    Settings,
    About,
    VersionLabel,
    LicenseLabel,
    LicenseGnuGplV3,
    AuthorLabel,
    RepositoryLabel,
    NoCustomIconSelected,
    BackToMainMenu,

    // Setup Wizard (Visual Installer)
    WizardTitle,
    WizardSubtitle,
    WizardStep1Title,
    WizardStep2Title,
    WizardStep3Title,
    WizardChooseLanguage,
    WizardChooseTheme,
    WizardWorkspacePrefs,
    WizardAutoUpdates,
    WizardBack,
    WizardNext,
    WizardFinish,
    WizardSkip,
    WizardThemeDarkGroup,
    WizardThemeLightGroup,
    WizardThemeHcGroup,

    // Update Notification (main / stable)
    UpdateAvailableTitle,
    UpdateAvailableBody,
    UpdateCurrentCommit,
    UpdateLatestCommit,
    UpdateBranchLabel,
    UpdateOpenGitHub,
    UpdateRemindLater,
    UpdateDismissCommit,
    UpdateCheckFailed,

    // Close Confirmation Dialog
    CloseConfirmTitle,
    CloseConfirmBody,
    CloseConfirmUnsavedSchematic,
    CloseConfirmUnsavedLogic,
    CloseConfirmBothUnsaved,
    CloseYesSave,
    CloseNoDiscard,
    CloseCancelReturn,

    // Keyboard Shortcuts Modal
    ShortcutsTitle,
    ShortcutsCategoryFile,
    ShortcutsCategoryEdit,
    ShortcutsCategoryCanvas,
    ShortcutsCategoryNavigation,
    ShortcutsClose,

    // Status messages
    StatusReady,
    StatusNewCircuit,
    StatusSaved,
    StatusOpened,
    StatusSaveFailed,
    StatusOpenFailed,
    StatusExportedPng,
    StatusExportedSvg,
    StatusExportFailed,
    StatusUndone,
    StatusNothingToUndo,
    StatusRedone,
    StatusNothingToRedo,
    StatusCopied,
    StatusCut,
    StatusPasted,
    StatusNothingCopied,
    StatusDeleted,
    StatusWireConnected,
    StatusWireEndedRightClick,
    StatusFolderSelected,
    StatusSimStarted,
    NoComponentsSelected,
    OneComponentSelected,
    EmptyCanvasHint,
    EmptySimHint,
    SimReadOnlyHint,
    EditWire,
    EditProperties,
    SwitchInSimHint,
    ClosedOn,
    DeleteComponent,
}

impl Text {
    /// Complete list of all [`Text`] variants for exhaustive validation.
    #[cfg(test)]
    pub const ALL: &'static [Text] = &[
        Self::AppName,
        Self::UntitledCircuit,
        Self::MainMenu,
        Self::Schematic,
        Self::LogicCircuits,
        Self::Simulation,
        Self::TruthTables,
        Self::Preferences,
        Self::Shortcuts,
        Self::SetupWizard,
        Self::Minimize,
        Self::Maximize,
        Self::Restore,
        Self::Close,
        Self::UnsavedChanges,
        Self::CheckUpdates,
        Self::UpdateAvailableShort,
        Self::MenuFile,
        Self::MenuEdit,
        Self::MenuView,
        Self::MenuGrid,
        Self::MenuPrebuilt,
        Self::MenuExamples,
        Self::MenuPreferences,
        Self::MenuHelp,
        Self::NewCircuit,
        Self::Open,
        Self::Save,
        Self::SaveAs,
        Self::ChooseWorkingFolder,
        Self::ExportSchematicPng,
        Self::ExportLogicPng,
        Self::ExportTruthTableSvg,
        Self::Exit,
        Self::Undo,
        Self::Redo,
        Self::Cut,
        Self::Copy,
        Self::Paste,
        Self::Duplicate,
        Self::SelectAll,
        Self::Rotate90,
        Self::Delete,
        Self::DeleteWire,
        Self::OpenOscilloscope,
        Self::OpenMeters,
        Self::SimulationReadings,
        Self::Voltage,
        Self::Current,
        Self::CurrentDirection,
        Self::ZoomIn,
        Self::ZoomOut,
        Self::ResetView,
        Self::Theme,
        Self::LanguageLabel,
        Self::AppImage,
        Self::SelectAppImage,
        Self::ResetAppImage,
        Self::GridLines,
        Self::GridDots,
        Self::GridHidden,
        Self::GridSpacing,
        Self::PanView,
        Self::PanViewTooltip,
        Self::ConnectTerminals,
        Self::FinishWire,
        Self::WireHelp,
        Self::WireColor,
        Self::ColorBlue,
        Self::ColorOrange,
        Self::ColorGreen,
        Self::StartSimulation,
        Self::UpdateSimulation,
        Self::EditMode,
        Self::SimulationMode,
        Self::SimulationIndependentCopy,
        Self::Components,
        Self::SearchCatalog,
        Self::Selected,
        Self::Place,
        Self::SelectToPlace,
        Self::ClickOrDragHint,
        Self::SimNoAddParts,
        Self::SimNoEditParts,
        Self::Oscilloscope,
        Self::Meters,
        Self::NoMeterConnected,
        Self::StartSimWithMeter,
        Self::PartProperties,
        Self::Name,
        Self::LedColor,
        Self::AmplitudePeak,
        Self::ActuationVoltage,
        Self::Value,
        Self::FrequencyHz,
        Self::ControlResistance,
        Self::Sine,
        Self::Square,
        Self::Triangle,
        Self::Apply,
        Self::Cancel,
        Self::ValidationAc,
        Self::ValidationGeneric,
        Self::InputChannels,
        Self::AddChannel,
        Self::RemoveLastChannel,
        Self::Output,
        Self::RemoveLastGate,
        Self::ChipName,
        Self::CreateChip,
        Self::ChipCreatedMsg,
        Self::Signals,
        Self::ActiveGreenHint,
        Self::NewEditableTable,
        Self::GenerateTableFromCircuit,
        Self::ReplaceCircuitWithTable,
        Self::ToggleBitHint,
        Self::AddCorner,
        Self::ResetPinZero,
        Self::InputsCount,
        Self::Alu1Bit,
        Self::AluHint,
        Self::ConnectEarlierGate,
        Self::PlacePartOnGrid,
        Self::SelectInputPin,
        Self::ExampleAcScope,
        Self::ExampleBasicLed,
        Self::ExampleTwoLeds,
        Self::ExampleAlu,
        Self::Home,
        Self::SavedCircuits,
        Self::ColumnName,
        Self::ColumnLocation,
        Self::ColumnLastOpened,
        Self::ColumnType,
        Self::NoSavedCircuits,
        Self::BtnNew,
        Self::BtnOpen,
        Self::KindSchematic,
        Self::KindLogic,
        Self::Subtitle,
        Self::QuickStart,
        Self::WorkingFolder,
        Self::ChooseFolder,
        Self::Appearance,
        Self::CheckForUpdatesNow,
        Self::CheckingUpdates,
        Self::UpToDate,
        Self::RunSetupWizard,
        Self::CustomAppIconHint,
        Self::Settings,
        Self::About,
        Self::VersionLabel,
        Self::LicenseLabel,
        Self::LicenseGnuGplV3,
        Self::AuthorLabel,
        Self::RepositoryLabel,
        Self::NoCustomIconSelected,
        Self::BackToMainMenu,
        Self::WizardTitle,
        Self::WizardSubtitle,
        Self::WizardStep1Title,
        Self::WizardStep2Title,
        Self::WizardStep3Title,
        Self::WizardChooseLanguage,
        Self::WizardChooseTheme,
        Self::WizardWorkspacePrefs,
        Self::WizardAutoUpdates,
        Self::WizardBack,
        Self::WizardNext,
        Self::WizardFinish,
        Self::WizardSkip,
        Self::WizardThemeDarkGroup,
        Self::WizardThemeLightGroup,
        Self::WizardThemeHcGroup,
        Self::UpdateAvailableTitle,
        Self::UpdateAvailableBody,
        Self::UpdateCurrentCommit,
        Self::UpdateLatestCommit,
        Self::UpdateBranchLabel,
        Self::UpdateOpenGitHub,
        Self::UpdateRemindLater,
        Self::UpdateDismissCommit,
        Self::UpdateCheckFailed,
        Self::CloseConfirmTitle,
        Self::CloseConfirmBody,
        Self::CloseConfirmUnsavedSchematic,
        Self::CloseConfirmUnsavedLogic,
        Self::CloseConfirmBothUnsaved,
        Self::CloseYesSave,
        Self::CloseNoDiscard,
        Self::CloseCancelReturn,
        Self::ShortcutsTitle,
        Self::ShortcutsCategoryFile,
        Self::ShortcutsCategoryEdit,
        Self::ShortcutsCategoryCanvas,
        Self::ShortcutsCategoryNavigation,
        Self::ShortcutsClose,
        Self::StatusReady,
        Self::StatusNewCircuit,
        Self::StatusSaved,
        Self::StatusOpened,
        Self::StatusSaveFailed,
        Self::StatusOpenFailed,
        Self::StatusExportedPng,
        Self::StatusExportedSvg,
        Self::StatusExportFailed,
        Self::StatusUndone,
        Self::StatusNothingToUndo,
        Self::StatusRedone,
        Self::StatusNothingToRedo,
        Self::StatusCopied,
        Self::StatusCut,
        Self::StatusPasted,
        Self::StatusNothingCopied,
        Self::StatusDeleted,
        Self::StatusWireConnected,
        Self::StatusWireEndedRightClick,
        Self::StatusFolderSelected,
        Self::StatusSimStarted,
        Self::NoComponentsSelected,
        Self::OneComponentSelected,
        Self::EmptyCanvasHint,
        Self::EmptySimHint,
        Self::SimReadOnlyHint,
        Self::EditWire,
        Self::EditProperties,
        Self::SwitchInSimHint,
        Self::ClosedOn,
        Self::DeleteComponent,
    ];
}

/// Zero-allocation bilingual translation lookup.
pub fn t(lang: Language, key: Text) -> &'static str {
    use Language::{En, Es};
    match (lang, key) {
        // App identity
        (_, Text::AppName) => "Electronics Lab",
        (Es, Text::UntitledCircuit) => "Circuito sin título",
        (En, Text::UntitledCircuit) => "Untitled Circuit",

        // Views & Navigation
        (Es, Text::MainMenu) => "Menú principal",
        (En, Text::MainMenu) => "Main Menu",
        (Es, Text::Schematic) => "Esquemático",
        (En, Text::Schematic) => "Schematic",
        (Es, Text::LogicCircuits) => "Circuitos lógicos",
        (En, Text::LogicCircuits) => "Logic Circuits",
        (Es, Text::Simulation) => "Simulación",
        (En, Text::Simulation) => "Simulation",
        (Es, Text::TruthTables) => "Tablas de verdad",
        (En, Text::TruthTables) => "Truth Tables",
        (Es, Text::Preferences) => "Preferencias",
        (En, Text::Preferences) => "Preferences",
        (Es, Text::Shortcuts) => "Atajos de teclado",
        (En, Text::Shortcuts) => "Keyboard Shortcuts",
        (Es, Text::SetupWizard) => "Asistente de configuración",
        (En, Text::SetupWizard) => "Setup Wizard",

        // Title bar tooltips
        (Es, Text::Minimize) => "Minimizar",
        (En, Text::Minimize) => "Minimize",
        (Es, Text::Maximize) => "Maximizar",
        (En, Text::Maximize) => "Maximize",
        (Es, Text::Restore) => "Restaurar",
        (En, Text::Restore) => "Restore",
        (Es, Text::Close) => "Cerrar",
        (En, Text::Close) => "Close",
        (Es, Text::UnsavedChanges) => "Cambios sin guardar",
        (En, Text::UnsavedChanges) => "Unsaved changes",
        (Es, Text::CheckUpdates) => "Buscar actualizaciones",
        (En, Text::CheckUpdates) => "Check for updates",
        (Es, Text::UpdateAvailableShort) => "Actualización disponible",
        (En, Text::UpdateAvailableShort) => "Update available",

        // Menus
        (Es, Text::MenuFile) => "Archivo",
        (En, Text::MenuFile) => "File",
        (Es, Text::MenuEdit) => "Edición",
        (En, Text::MenuEdit) => "Edit",
        (Es, Text::MenuView) => "Vista",
        (En, Text::MenuView) => "View",
        (Es, Text::MenuGrid) => "Cuadrícula",
        (En, Text::MenuGrid) => "Grid",
        (Es, Text::MenuPrebuilt) => "Pre-hechos",
        (En, Text::MenuPrebuilt) => "Pre-built",
        (Es, Text::MenuExamples) => "Ejemplos",
        (En, Text::MenuExamples) => "Examples",
        (Es, Text::MenuPreferences) => "Preferencias",
        (En, Text::MenuPreferences) => "Preferences",
        (Es, Text::MenuHelp) => "Ayuda",
        (En, Text::MenuHelp) => "Help",

        // File actions
        (Es, Text::NewCircuit) => "Nuevo circuito",
        (En, Text::NewCircuit) => "New Circuit",
        (Es, Text::Open) => "Abrir...",
        (En, Text::Open) => "Open...",
        (Es, Text::Save) => "Guardar",
        (En, Text::Save) => "Save",
        (Es, Text::SaveAs) => "Guardar como...",
        (En, Text::SaveAs) => "Save As...",
        (Es, Text::ChooseWorkingFolder) => "Elegir carpeta de trabajo...",
        (En, Text::ChooseWorkingFolder) => "Choose Working Folder...",
        (Es, Text::ExportSchematicPng) => "Exportar esquemático (PNG)...",
        (En, Text::ExportSchematicPng) => "Export Schematic (PNG)...",
        (Es, Text::ExportLogicPng) => "Exportar circuito lógico (PNG)...",
        (En, Text::ExportLogicPng) => "Export Logic Circuit (PNG)...",
        (Es, Text::ExportTruthTableSvg) => "Exportar tabla de verdad (SVG)...",
        (En, Text::ExportTruthTableSvg) => "Export Truth Table (SVG)...",
        (Es, Text::Exit) => "Salir",
        (En, Text::Exit) => "Exit",

        // Edit actions
        (Es, Text::Undo) => "Deshacer",
        (En, Text::Undo) => "Undo",
        (Es, Text::Redo) => "Rehacer",
        (En, Text::Redo) => "Redo",
        (Es, Text::Cut) => "Cortar",
        (En, Text::Cut) => "Cut",
        (Es, Text::Copy) => "Copiar",
        (En, Text::Copy) => "Copy",
        (Es, Text::Paste) => "Pegar",
        (En, Text::Paste) => "Paste",
        (Es, Text::Duplicate) => "Duplicar",
        (En, Text::Duplicate) => "Duplicate",
        (Es, Text::SelectAll) => "Seleccionar todo",
        (En, Text::SelectAll) => "Select All",
        (Es, Text::Rotate90) => "Rotar 90°",
        (En, Text::Rotate90) => "Rotate 90°",
        (Es, Text::Delete) => "Eliminar",
        (En, Text::Delete) => "Delete",
        (Es, Text::DeleteWire) => "Eliminar cable",
        (En, Text::DeleteWire) => "Delete Wire",

        // View actions
        (Es, Text::OpenOscilloscope) => "Abrir osciloscopio",
        (En, Text::OpenOscilloscope) => "Open Oscilloscope",
        (Es, Text::OpenMeters) => "Abrir medidores",
        (En, Text::OpenMeters) => "Open Meters",
        (Es, Text::SimulationReadings) => "Lecturas de simulación",
        (En, Text::SimulationReadings) => "Simulation Readings",
        (Es, Text::Voltage) => "Voltaje",
        (En, Text::Voltage) => "Voltage",
        (Es, Text::Current) => "Corriente",
        (En, Text::Current) => "Current",
        (Es, Text::CurrentDirection) => "Dirección de corriente",
        (En, Text::CurrentDirection) => "Current Direction",
        (Es, Text::ZoomIn) => "Acercar",
        (En, Text::ZoomIn) => "Zoom In",
        (Es, Text::ZoomOut) => "Alejar",
        (En, Text::ZoomOut) => "Zoom Out",
        (Es, Text::ResetView) => "Restablecer vista",
        (En, Text::ResetView) => "Reset View",
        (Es, Text::Theme) => "Tema",
        (En, Text::Theme) => "Theme",
        (Es, Text::LanguageLabel) => "Idioma",
        (En, Text::LanguageLabel) => "Language",
        (Es, Text::AppImage) => "Imagen de la aplicación",
        (En, Text::AppImage) => "Application Image",
        (Es, Text::SelectAppImage) => "Seleccionar imagen...",
        (En, Text::SelectAppImage) => "Select Image...",
        (Es, Text::ResetAppImage) => "Restablecer imagen predeterminada",
        (En, Text::ResetAppImage) => "Reset Default Image",

        // Grid
        (Es, Text::GridLines) => "Líneas",
        (En, Text::GridLines) => "Lines",
        (Es, Text::GridDots) => "Puntos",
        (En, Text::GridDots) => "Dots",
        (Es, Text::GridHidden) => "Oculta",
        (En, Text::GridHidden) => "Hidden",
        (Es, Text::GridSpacing) => "Espaciado de cuadrícula",
        (En, Text::GridSpacing) => "Grid Spacing",

        // Toolbar & Modes
        (Es, Text::PanView) => "Mover vista",
        (En, Text::PanView) => "Pan View",
        (Es, Text::PanViewTooltip) => "Arrastra el lienzo para desplazarte (o mantén Espacio)",
        (En, Text::PanViewTooltip) => "Drag the canvas to pan (or hold Space)",
        (Es, Text::ConnectTerminals) => "Conectar terminales",
        (En, Text::ConnectTerminals) => "Connect Terminals",
        (Es, Text::FinishWire) => "Terminar cable",
        (En, Text::FinishWire) => "Finish Wire",
        (Es, Text::WireHelp) => {
            "Haz clic en un terminal, añade esquinas en la cuadrícula y haz clic en el terminal destino (clic derecho para cancelar)."
        }
        (En, Text::WireHelp) => {
            "Click a terminal, add corners on the grid, and click the target terminal (right-click to cancel)."
        }
        (Es, Text::WireColor) => "Color de cable",
        (En, Text::WireColor) => "Wire Color",
        (Es, Text::ColorBlue) => "Azul",
        (En, Text::ColorBlue) => "Blue",
        (Es, Text::ColorOrange) => "Naranja",
        (En, Text::ColorOrange) => "Orange",
        (Es, Text::ColorGreen) => "Verde",
        (En, Text::ColorGreen) => "Green",
        (Es, Text::StartSimulation) => "Iniciar simulación",
        (En, Text::StartSimulation) => "Start Simulation",
        (Es, Text::UpdateSimulation) => "Actualizar simulación",
        (En, Text::UpdateSimulation) => "Update Simulation",
        (Es, Text::EditMode) => "Modo edición",
        (En, Text::EditMode) => "Edit Mode",
        (Es, Text::SimulationMode) => "Modo simulación",
        (En, Text::SimulationMode) => "Simulation Mode",
        (Es, Text::SimulationIndependentCopy) => {
            "La simulación se ejecuta sobre una copia independiente del circuito."
        }
        (En, Text::SimulationIndependentCopy) => {
            "Simulation runs on an independent copy of the circuit."
        }

        // Panels
        (Es, Text::Components) => "Componentes",
        (En, Text::Components) => "Components",
        (Es, Text::SearchCatalog) => "Buscar componentes...",
        (En, Text::SearchCatalog) => "Search components...",
        (Es, Text::Selected) => "Seleccionado",
        (En, Text::Selected) => "Selected",
        (Es, Text::Place) => "Colocar",
        (En, Text::Place) => "Place",
        (Es, Text::SelectToPlace) => "Selecciona un componente para colocarlo en la cuadrícula.",
        (En, Text::SelectToPlace) => "Select a component to place it on the grid.",
        (Es, Text::ClickOrDragHint) => {
            "Haz clic en la cuadrícula o arrastra desde el catálogo para colocar."
        }
        (En, Text::ClickOrDragHint) => {
            "Click on the grid or drag from the catalog to place."
        }
        (Es, Text::SimNoAddParts) => {
            "No se pueden añadir componentes durante la simulación. Vuelve a Esquemático."
        }
        (En, Text::SimNoAddParts) => {
            "Components cannot be added during simulation. Switch back to Schematic."
        }
        (Es, Text::SimNoEditParts) => {
            "La simulación es de solo lectura para edición. Solo puedes accionar interruptores."
        }
        (En, Text::SimNoEditParts) => {
            "Simulation is read-only for editing. You can only toggle switches."
        }
        (Es, Text::Oscilloscope) => "Osciloscopio",
        (En, Text::Oscilloscope) => "Oscilloscope",
        (Es, Text::Meters) => "Medidores",
        (En, Text::Meters) => "Meters",
        (Es, Text::NoMeterConnected) => "No hay ningún voltímetro o amperímetro conectado.",
        (En, Text::NoMeterConnected) => "No voltmeter or ammeter is connected.",
        (Es, Text::StartSimWithMeter) => {
            "Inicia la simulación con un medidor conectado para ver las lecturas."
        }
        (En, Text::StartSimWithMeter) => {
            "Start simulation with a connected meter to view live readings."
        }

        // Properties modal
        (Es, Text::PartProperties) => "Propiedades del componente",
        (En, Text::PartProperties) => "Component Properties",
        (Es, Text::Name) => "Nombre",
        (En, Text::Name) => "Name",
        (Es, Text::LedColor) => "Color del LED",
        (En, Text::LedColor) => "LED Color",
        (Es, Text::AmplitudePeak) => "Amplitud pico (V)",
        (En, Text::AmplitudePeak) => "Peak Amplitude (V)",
        (Es, Text::ActuationVoltage) => "Voltaje de activación (V)",
        (En, Text::ActuationVoltage) => "Actuation Voltage (V)",
        (Es, Text::Value) => "Valor",
        (En, Text::Value) => "Value",
        (Es, Text::FrequencyHz) => "Frecuencia (Hz)",
        (En, Text::FrequencyHz) => "Frequency (Hz)",
        (Es, Text::ControlResistance) => "Resistencia de control",
        (En, Text::ControlResistance) => "Control Resistance",
        (Es, Text::Sine) => "Senoidal",
        (En, Text::Sine) => "Sine",
        (Es, Text::Square) => "Cuadrada",
        (En, Text::Square) => "Square",
        (Es, Text::Triangle) => "Triangular",
        (En, Text::Triangle) => "Triangle",
        (Es, Text::Apply) => "Aplicar",
        (En, Text::Apply) => "Apply",
        (Es, Text::Cancel) => "Cancelar",
        (En, Text::Cancel) => "Cancel",
        (Es, Text::ValidationAc) => {
            "Introduce una amplitud y una frecuencia válidas mayores que cero."
        }
        (En, Text::ValidationAc) => {
            "Enter a valid amplitude and frequency greater than zero."
        }
        (Es, Text::ValidationGeneric) => "Introduce un valor numérico válido.",
        (En, Text::ValidationGeneric) => "Enter a valid numeric value.",

        // Logic editor
        (Es, Text::InputChannels) => "Canales de entrada",
        (En, Text::InputChannels) => "Input Channels",
        (Es, Text::AddChannel) => "Añadir canal",
        (En, Text::AddChannel) => "Add Channel",
        (Es, Text::RemoveLastChannel) => "Quitar último canal",
        (En, Text::RemoveLastChannel) => "Remove Last Channel",
        (Es, Text::Output) => "Salida",
        (En, Text::Output) => "Output",
        (Es, Text::RemoveLastGate) => "Quitar última compuerta",
        (En, Text::RemoveLastGate) => "Remove Last Gate",
        (Es, Text::ChipName) => "Nombre del chip",
        (En, Text::ChipName) => "Chip Name",
        (Es, Text::CreateChip) => "Crear chip",
        (En, Text::CreateChip) => "Create Chip",
        (Es, Text::ChipCreatedMsg) => "Chip creado y agregado al catálogo de componentes.",
        (En, Text::ChipCreatedMsg) => "Chip created and added to the component catalog.",
        (Es, Text::Signals) => "Señales",
        (En, Text::Signals) => "Signals",
        (Es, Text::ActiveGreenHint) => "Los cables y nodos en verde indican estado lógico alto (1).",
        (En, Text::ActiveGreenHint) => "Green wires and nodes indicate logic HIGH (1).",
        (Es, Text::NewEditableTable) => "Nueva tabla editable",
        (En, Text::NewEditableTable) => "New Editable Table",
        (Es, Text::GenerateTableFromCircuit) => "Generar tabla desde circuito",
        (En, Text::GenerateTableFromCircuit) => "Generate Table from Circuit",
        (Es, Text::ReplaceCircuitWithTable) => "Reemplazar circuito con tabla",
        (En, Text::ReplaceCircuitWithTable) => "Replace Circuit from Table",
        (Es, Text::ToggleBitHint) => "Haz clic en una celda de salida para alternar entre 0 y 1.",
        (En, Text::ToggleBitHint) => "Click an output cell to toggle between 0 and 1.",
        (Es, Text::AddCorner) => "Añadir esquina",
        (En, Text::AddCorner) => "Add Corner",
        (Es, Text::ResetPinZero) => "Restablecer pin a 0",
        (En, Text::ResetPinZero) => "Reset Pin to 0",
        (Es, Text::InputsCount) => "Entradas",
        (En, Text::InputsCount) => "Inputs",
        (Es, Text::Alu1Bit) => "ALU de 1 bit",
        (En, Text::Alu1Bit) => "1-bit ALU",
        (Es, Text::AluHint) => "Ejemplo combinacional con selección de operación lógica y aritmética.",
        (En, Text::AluHint) => "Combinational example with logic and arithmetic operation selection.",
        (Es, Text::ConnectEarlierGate) => "Conecta únicamente salidas de canales o compuertas previas.",
        (En, Text::ConnectEarlierGate) => "Connect only outputs from channels or earlier gates.",
        (Es, Text::PlacePartOnGrid) => "Coloca la compuerta en la cuadrícula lógica.",
        (En, Text::PlacePartOnGrid) => "Place the gate on the logic grid.",
        (Es, Text::SelectInputPin) => "Selecciona un pin de entrada para completar la conexión.",
        (En, Text::SelectInputPin) => "Select an input pin to complete the connection.",

        // Examples
        (Es, Text::ExampleAcScope) => "Generador CA y osciloscopio",
        (En, Text::ExampleAcScope) => "AC Generator & Oscilloscope",
        (Es, Text::ExampleBasicLed) => "Circuito LED básico",
        (En, Text::ExampleBasicLed) => "Basic LED Circuit",
        (Es, Text::ExampleTwoLeds) => "Dos LEDs con interruptor",
        (En, Text::ExampleTwoLeds) => "Two LEDs with Switch",
        (Es, Text::ExampleAlu) => "ALU de 1 bit (lógico)",
        (En, Text::ExampleAlu) => "1-bit ALU (Logic)",

        // Main menu & Home
        (Es, Text::Home) => "Inicio",
        (En, Text::Home) => "Home",
        (Es, Text::SavedCircuits) => "Circuitos guardados",
        (En, Text::SavedCircuits) => "Saved circuits",
        (Es, Text::ColumnName) => "Nombre",
        (En, Text::ColumnName) => "Name",
        (Es, Text::ColumnLocation) => "Ubicación",
        (En, Text::ColumnLocation) => "Location",
        (Es, Text::ColumnLastOpened) => "Última apertura",
        (En, Text::ColumnLastOpened) => "Last opened",
        (Es, Text::ColumnType) => "Tipo",
        (En, Text::ColumnType) => "Type",
        (Es, Text::NoSavedCircuits) => {
            "Aún no hay circuitos guardados. Crea o abre un circuito para verlo aquí."
        }
        (En, Text::NoSavedCircuits) => {
            "No saved circuits yet. Create or open a circuit to see it here."
        }
        (Es, Text::BtnNew) => "Nuevo",
        (En, Text::BtnNew) => "New",
        (Es, Text::BtnOpen) => "Abrir",
        (En, Text::BtnOpen) => "Open",
        (Es, Text::KindSchematic) => "Esquemático",
        (En, Text::KindSchematic) => "Schematic",
        (Es, Text::KindLogic) => "Lógico",
        (En, Text::KindLogic) => "Logic",
        (Es, Text::Subtitle) => "Simulación de circuitos analógicos, digitales y lógica combinacional",
        (En, Text::Subtitle) => "Analog, digital circuit simulation and combinational logic",
        (Es, Text::QuickStart) => "Inicio rápido",
        (En, Text::QuickStart) => "Quick Start",
        (Es, Text::WorkingFolder) => "Carpeta de trabajo",
        (En, Text::WorkingFolder) => "Working Folder",
        (Es, Text::ChooseFolder) => "Elegir carpeta...",
        (En, Text::ChooseFolder) => "Choose Folder...",
        (Es, Text::Appearance) => "Apariencia",
        (En, Text::Appearance) => "Appearance",
        (Es, Text::CheckForUpdatesNow) => "Buscar actualizaciones ahora",
        (En, Text::CheckForUpdatesNow) => "Check for Updates Now",
        (Es, Text::CheckingUpdates) => "Buscando actualizaciones...",
        (En, Text::CheckingUpdates) => "Checking for updates...",
        (Es, Text::UpToDate) => "Estás en la versión más reciente.",
        (En, Text::UpToDate) => "You are up to date.",
        (Es, Text::RunSetupWizard) => "Ejecutar asistente de configuración",
        (En, Text::RunSetupWizard) => "Run Setup Wizard",
        (Es, Text::CustomAppIconHint) => {
            "Personaliza la imagen o logotipo mostrado en el menú principal y la barra de título."
        }
        (En, Text::CustomAppIconHint) => {
            "Customize the image or logo displayed in the main menu and title bar."
        }

        // Settings & About modals / buttons
        (Es, Text::Settings) => "Ajustes",
        (En, Text::Settings) => "Settings",
        (Es, Text::About) => "Acerca de",
        (En, Text::About) => "About",
        (Es, Text::VersionLabel) => "Versión",
        (En, Text::VersionLabel) => "Version",
        (Es, Text::LicenseLabel) => "Licencia",
        (En, Text::LicenseLabel) => "License",
        (_, Text::LicenseGnuGplV3) => "GNU General Public License v3.0 (GNU GPLv3)",
        (Es, Text::AuthorLabel) => "Autor",
        (En, Text::AuthorLabel) => "Author",
        (Es, Text::RepositoryLabel) => "Repositorio",
        (En, Text::RepositoryLabel) => "Repository",
        (Es, Text::NoCustomIconSelected) => "Sin imagen configurada",
        (En, Text::NoCustomIconSelected) => "No image configured",
        (Es, Text::BackToMainMenu) => "Volver al menú principal",
        (En, Text::BackToMainMenu) => "Back to Main Menu",

        // Setup Wizard (Visual Installer)
        (Es, Text::WizardTitle) => "Bienvenido a Electronics Lab",
        (En, Text::WizardTitle) => "Welcome to Electronics Lab",
        (Es, Text::WizardSubtitle) => {
            "Configura tu idioma, tema visual y carpeta de trabajo antes de empezar."
        }
        (En, Text::WizardSubtitle) => {
            "Configure your language, color theme, and workspace folder before getting started."
        }
        (Es, Text::WizardStep1Title) => "1. Idioma",
        (En, Text::WizardStep1Title) => "1. Language",
        (Es, Text::WizardStep2Title) => "2. Tema visual",
        (En, Text::WizardStep2Title) => "2. Color Theme",
        (Es, Text::WizardStep3Title) => "3. Espacio de trabajo",
        (En, Text::WizardStep3Title) => "3. Workspace",
        (Es, Text::WizardChooseLanguage) => "Elige el idioma de la interfaz",
        (En, Text::WizardChooseLanguage) => "Choose the interface language",
        (Es, Text::WizardChooseTheme) => "Elige un tema de VS Code",
        (En, Text::WizardChooseTheme) => "Choose a VS Code color theme",
        (Es, Text::WizardWorkspacePrefs) => "Preferencias del espacio de trabajo",
        (En, Text::WizardWorkspacePrefs) => "Workspace preferences",
        (Es, Text::WizardAutoUpdates) => {
            "Comprobar actualizaciones automáticamente al iniciar"
        }
        (En, Text::WizardAutoUpdates) => {
            "Automatically check for updates on startup"
        }
        (Es, Text::WizardBack) => "Atrás",
        (En, Text::WizardBack) => "Back",
        (Es, Text::WizardNext) => "Siguiente",
        (En, Text::WizardNext) => "Next",
        (Es, Text::WizardFinish) => "Finalizar",
        (En, Text::WizardFinish) => "Finish",
        (Es, Text::WizardSkip) => "Omitir",
        (En, Text::WizardSkip) => "Skip",
        (Es, Text::WizardThemeDarkGroup) => "Temas oscuros",
        (En, Text::WizardThemeDarkGroup) => "Dark Themes",
        (Es, Text::WizardThemeLightGroup) => "Temas claros",
        (En, Text::WizardThemeLightGroup) => "Light Themes",
        (Es, Text::WizardThemeHcGroup) => "Alto contraste",
        (En, Text::WizardThemeHcGroup) => "High Contrast",

        // Update Notification (main / stable)
        (Es, Text::UpdateAvailableTitle) => "Actualización disponible",
        (En, Text::UpdateAvailableTitle) => "Update Available",
        (Es, Text::UpdateAvailableBody) => {
            "Hay una nueva versión disponible en GitHub para Electronics Lab."
        }
        (En, Text::UpdateAvailableBody) => {
            "A new version of Electronics Lab is available on GitHub."
        }
        (Es, Text::UpdateCurrentCommit) => "Commit actual",
        (En, Text::UpdateCurrentCommit) => "Current commit",
        (Es, Text::UpdateLatestCommit) => "Último commit",
        (En, Text::UpdateLatestCommit) => "Latest commit",
        (Es, Text::UpdateBranchLabel) => "Rama",
        (En, Text::UpdateBranchLabel) => "Branch",
        (Es, Text::UpdateOpenGitHub) => "Abrir en GitHub",
        (En, Text::UpdateOpenGitHub) => "Open on GitHub",
        (Es, Text::UpdateRemindLater) => "Recordar más tarde",
        (En, Text::UpdateRemindLater) => "Remind Me Later",
        (Es, Text::UpdateDismissCommit) => "Omitir esta versión",
        (En, Text::UpdateDismissCommit) => "Skip This Version",
        (Es, Text::UpdateCheckFailed) => "No se pudo comprobar si hay actualizaciones.",
        (En, Text::UpdateCheckFailed) => "Could not check for updates.",

        // Close Confirmation Dialog
        (Es, Text::CloseConfirmTitle) => "¿Guardar cambios antes de salir?",
        (En, Text::CloseConfirmTitle) => "Save changes before closing?",
        (Es, Text::CloseConfirmBody) => {
            "Tienes cambios sin guardar. Si cierras sin guardar, se perderán."
        }
        (En, Text::CloseConfirmBody) => {
            "You have unsaved changes. Closing without saving will discard them."
        }
        (Es, Text::CloseConfirmUnsavedSchematic) => {
            "El circuito esquemático tiene cambios sin guardar."
        }
        (En, Text::CloseConfirmUnsavedSchematic) => {
            "The schematic circuit has unsaved changes."
        }
        (Es, Text::CloseConfirmUnsavedLogic) => {
            "El circuito lógico tiene cambios sin guardar."
        }
        (En, Text::CloseConfirmUnsavedLogic) => {
            "The logic circuit has unsaved changes."
        }
        (Es, Text::CloseConfirmBothUnsaved) => {
            "Tanto el esquemático como el circuito lógico tienen cambios sin guardar."
        }
        (En, Text::CloseConfirmBothUnsaved) => {
            "Both the schematic and the logic circuit have unsaved changes."
        }
        (Es, Text::CloseYesSave) => "Guardar y salir",
        (En, Text::CloseYesSave) => "Save & Exit",
        (Es, Text::CloseNoDiscard) => "Descartar y salir",
        (En, Text::CloseNoDiscard) => "Discard & Exit",
        (Es, Text::CloseCancelReturn) => "Cancelar",
        (En, Text::CloseCancelReturn) => "Cancel",

        // Keyboard Shortcuts Modal
        (Es, Text::ShortcutsTitle) => "Atajos de teclado",
        (En, Text::ShortcutsTitle) => "Keyboard Shortcuts",
        (Es, Text::ShortcutsCategoryFile) => "Archivo",
        (En, Text::ShortcutsCategoryFile) => "File",
        (Es, Text::ShortcutsCategoryEdit) => "Edición",
        (En, Text::ShortcutsCategoryEdit) => "Editing",
        (Es, Text::ShortcutsCategoryCanvas) => "Lienzo y vista",
        (En, Text::ShortcutsCategoryCanvas) => "Canvas & View",
        (Es, Text::ShortcutsCategoryNavigation) => "Navegación",
        (En, Text::ShortcutsCategoryNavigation) => "Navigation",
        (Es, Text::ShortcutsClose) => "Cerrar",
        (En, Text::ShortcutsClose) => "Close",

        // Status messages
        (Es, Text::StatusReady) => "Listo.",
        (En, Text::StatusReady) => "Ready.",
        (Es, Text::StatusNewCircuit) => "Nuevo circuito creado.",
        (En, Text::StatusNewCircuit) => "New circuit created.",
        (Es, Text::StatusSaved) => "Circuito guardado correctamente.",
        (En, Text::StatusSaved) => "Circuit saved successfully.",
        (Es, Text::StatusOpened) => "Circuito abierto correctamente.",
        (En, Text::StatusOpened) => "Circuit opened successfully.",
        (Es, Text::StatusSaveFailed) => "No se pudo guardar el circuito.",
        (En, Text::StatusSaveFailed) => "Failed to save circuit.",
        (Es, Text::StatusOpenFailed) => "No se pudo abrir el circuito.",
        (En, Text::StatusOpenFailed) => "Failed to open circuit.",
        (Es, Text::StatusExportedPng) => "Imagen PNG exportada correctamente.",
        (En, Text::StatusExportedPng) => "PNG image exported successfully.",
        (Es, Text::StatusExportedSvg) => "Tabla de verdad SVG exportada correctamente.",
        (En, Text::StatusExportedSvg) => "Truth table SVG exported successfully.",
        (Es, Text::StatusExportFailed) => "No se pudo exportar el archivo.",
        (En, Text::StatusExportFailed) => "Failed to export file.",
        (Es, Text::StatusUndone) => "Acción deshecha.",
        (En, Text::StatusUndone) => "Action undone.",
        (Es, Text::StatusNothingToUndo) => "No hay nada que deshacer.",
        (En, Text::StatusNothingToUndo) => "Nothing to undo.",
        (Es, Text::StatusRedone) => "Acción rehecha.",
        (En, Text::StatusRedone) => "Action redone.",
        (Es, Text::StatusNothingToRedo) => "No hay nada que rehacer.",
        (En, Text::StatusNothingToRedo) => "Nothing to redo.",
        (Es, Text::StatusCopied) => "Selección copiada.",
        (En, Text::StatusCopied) => "Selection copied.",
        (Es, Text::StatusCut) => "Selección cortada.",
        (En, Text::StatusCut) => "Selection cut.",
        (Es, Text::StatusPasted) => "Selección pegada.",
        (En, Text::StatusPasted) => "Selection pasted.",
        (Es, Text::StatusNothingCopied) => "No hay nada en el portapapeles.",
        (En, Text::StatusNothingCopied) => "Clipboard is empty.",
        (Es, Text::StatusDeleted) => "Selección eliminada.",
        (En, Text::StatusDeleted) => "Selection deleted.",
        (Es, Text::StatusWireConnected) => "Cable conectado.",
        (En, Text::StatusWireConnected) => "Wire connected.",
        (Es, Text::StatusWireEndedRightClick) => "Trazo de cable finalizado con clic derecho.",
        (En, Text::StatusWireEndedRightClick) => "Wire routing cancelled via right-click.",
        (Es, Text::StatusFolderSelected) => "Carpeta de trabajo actualizada.",
        (En, Text::StatusFolderSelected) => "Working folder updated.",
        (Es, Text::StatusSimStarted) => "Simulación iniciada.",
        (En, Text::StatusSimStarted) => "Simulation started.",
        (Es, Text::NoComponentsSelected) => "Ningún componente seleccionado.",
        (En, Text::NoComponentsSelected) => "No components selected.",
        (Es, Text::OneComponentSelected) => "1 componente seleccionado.",
        (En, Text::OneComponentSelected) => "1 component selected.",
        (Es, Text::EmptyCanvasHint) => {
            "El lienzo está vacío. Selecciona un componente del panel izquierdo para comenzar."
        }
        (En, Text::EmptyCanvasHint) => {
            "Canvas is empty. Pick a component from the left panel to begin."
        }
        (Es, Text::EmptySimHint) => {
            "No hay componentes para simular. Agrega partes en la vista Esquemático primero."
        }
        (En, Text::EmptySimHint) => {
            "No components to simulate. Add parts in the Schematic view first."
        }
        (Es, Text::SimReadOnlyHint) => {
            "Vista de simulación: haz clic en interruptores o pulsadores para probar el circuito."
        }
        (En, Text::SimReadOnlyHint) => {
            "Simulation view: click switches or push buttons to test the circuit."
        }
        (Es, Text::EditWire) => "Editar cable",
        (En, Text::EditWire) => "Edit Wire",
        (Es, Text::EditProperties) => "Editar propiedades",
        (En, Text::EditProperties) => "Edit Properties",
        (Es, Text::SwitchInSimHint) => {
            "Los interruptores se accionan en la vista de Simulación."
        }
        (En, Text::SwitchInSimHint) => {
            "Switches are toggled in the Simulation view."
        }
        (Es, Text::ClosedOn) => "Cerrado (ON)",
        (En, Text::ClosedOn) => "Closed (ON)",
        (Es, Text::DeleteComponent) => "Eliminar componente",
        (En, Text::DeleteComponent) => "Delete Component",
    }
}

/// Translates a catalog section or subsection heading (preserving optional numeric prefixes like `"1. "` or `"1.1 "`).
pub fn translate_catalog_section(lang: Language, raw: &str) -> String {
    if lang == Language::Es {
        return raw.to_string();
    }

    let trimmed = raw.trim();
    let (prefix, body) = split_numeric_prefix(trimmed);
    let translated = match body.to_uppercase().as_str() {
        // Major sections (from lista_componentes_menu.txt and common catalog aliases)
        "FUENTES DE ENERGÍA" | "FUENTES DE ENERGIA" => Some("POWER SOURCES"),
        "FUENTES DE ALIMENTACIÓN" | "FUENTES DE ALIMENTACION" => Some("POWER SUPPLIES"),
        "COMPONENTES PASIVOS" => Some("PASSIVE COMPONENTS"),
        "SALIDAS" => Some("OUTPUTS"),
        "ENTRADAS" => Some("INPUTS"),
        "INTERRUPTORES Y CONTROLES" => Some("SWITCHES & CONTROLS"),
        "SEMICONDUCTORES" => Some("SEMICONDUCTORS"),
        "CHIPS Y CIRCUITOS INTEGRADOS" => Some("CHIPS & INTEGRATED CIRCUITS"),
        "COMPUERTAS LÓGICAS" | "COMPUERTAS LOGICAS" => Some("LOGIC GATES"),
        "RESISTENCIAS" => Some("RESISTORS"),
        "CAPACITORES" => Some("CAPACITORS"),
        "HERRAMIENTAS DE MEDICIÓN Y SEÑAL" | "HERRAMIENTAS DE MEDICION Y SENAL" => {
            Some("MEASUREMENT & SIGNAL TOOLS")
        }
        "INSTRUMENTOS DE MEDICIÓN" | "INSTRUMENTOS DE MEDICION" => {
            Some("MEASUREMENT INSTRUMENTS")
        }
        "MIS CHIPS" | "CHIPS CREADOS" | "CHIPS PERSONALIZADOS" => Some("MY CHIPS"),
        _ => translate_subsection_title(body),
    };

    match translated {
        Some(en) if !prefix.is_empty() => format!("{prefix}{en}"),
        Some(en) => en.to_string(),
        None => raw.to_string(),
    }
}

fn split_numeric_prefix(s: &str) -> (&str, &str) {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut saw_digit = false;
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
        if bytes[i].is_ascii_digit() {
            saw_digit = true;
        }
        i += 1;
    }
    if saw_digit && i < bytes.len() && bytes[i] == b' ' {
        while i < bytes.len() && bytes[i] == b' ' {
            i += 1;
        }
        (&s[..i], &s[i..])
    } else {
        ("", s)
    }
}

fn translate_subsection_title(body: &str) -> Option<&'static str> {
    match body.trim() {
        "Baterías" | "Baterias" => Some("Batteries"),
        "Alimentación y terminales" | "Alimentacion y terminales" => Some("Power & Terminals"),
        "Generadores" => Some("Generators"),
        "LED" => Some("LEDs"),
        "Motores" => Some("Motors"),
        "Servomotores" => Some("Servomotors"),
        "Displays" => Some("Displays"),
        "Interruptores" => Some("Switches"),
        "Pulsadores" => Some("Push Buttons"),
        "Relevadores" => Some("Relays"),
        "Diodos" => Some("Diodes"),
        "Transistores" => Some("Transistors"),
        "Compuertas lógicas" | "Compuertas logicas" => Some("Logic Gates"),
        "Flip-flops" => Some("Flip-Flops"),
        "Temporizador 555" => Some("555 Timer"),
        "Amplificadores" => Some("Amplifiers"),
        "Registros" => Some("Registers"),
        "Buffers" => Some("Buffers"),
        "Resistencias de valor fijo" => Some("Fixed Resistors"),
        "Resistencias variables" => Some("Variable Resistors"),
        "Resistencias dependientes del entorno" => Some("Environment-Dependent Resistors"),
        "Capacitores fijos" => Some("Fixed Capacitors"),
        "Capacitores variables" => Some("Variable Capacitors"),
        "Otros" => Some("Other"),
        "Instrumentos de medición" | "Instrumentos de medicion" => Some("Measurement Instruments"),
        "Generación de señales" | "Generacion de senales" => Some("Signal Generation"),
        "Componentes y equipo magnético" | "Componentes y equipo magnetico" => {
            Some("Magnetic Components & Equipment")
        }
        "Mis chips" | "Chips creados" | "Chips personalizados" => Some("My Chips"),
        _ => None,
    }
}

/// Translates a component family description into the active language.
pub fn translate_catalog_description(lang: Language, subsection: &str, raw_es: &str) -> String {
    if lang == Language::Es {
        return raw_es.to_string();
    }

    let (_, clean_sub) = split_numeric_prefix(subsection.trim());
    let en = match clean_sub {
        "Baterías" | "Baterias" => {
            "Maintains a constant DC potential difference between + and −."
        }
        "Alimentación y terminales" | "Alimentacion y terminales" => {
            "Identifies a power supply rail or ground reference node."
        }
        "Generadores" | "Generación de señales" | "Generacion de senales" => {
            "Generates a configurable electrical waveform to drive the circuit."
        }
        "LED" => "Emits light when current flows in the forward direction.",
        "Motores" => "Converts electrical energy into rotational motion.",
        "Servomotores" => "Controls shaft angle or rotation speed via a command signal.",
        "Displays" => "Displays characters or patterns using LED segments or dot matrices.",
        "Interruptores" | "Pulsadores" => {
            "Opens, closes, or switches contacts to control current flow."
        }
        "Relevadores" => "Uses a control signal to switch an isolated set of contacts.",
        "Diodos" => "Controls conduction between anode and cathode based on biasing.",
        "Transistores" => {
            "Regulates current between two terminals using a control terminal."
        }
        "Compuertas lógicas" | "Compuertas logicas" => {
            "Produces a binary output derived from its logic input signals."
        }
        "Flip-flops" | "Registros" => {
            "Stores binary state and updates it according to control signals."
        }
        "Temporizador 555" => "Generates timed pulses or periodic oscillations.",
        "Amplificadores" => "Amplifies an electrical signal using external power rails.",
        "Buffers" => "Drives and isolates a digital signal for the next stage.",
        "Instrumentos de medición" | "Instrumentos de medicion" => {
            "Measures an electrical quantity in the circuit."
        }
        "Componentes y equipo magnético" | "Componentes y equipo magnetico" => {
            "Transfers energy between windings via magnetic induction."
        }
        "Mis chips" | "Chips creados" | "Chips personalizados" => {
            "Custom combinational logic chip created in the Logic Circuits editor."
        }
        s if s.contains("Resistencias") => "Limits current flow and produces a voltage drop.",
        s if s.contains("Capacitores") || s == "Otros" => {
            "Stores electrical charge and energy in an electric field."
        }
        _ => "Generates or processes an electrical signal within the circuit.",
    };

    en.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_round_trip_and_toggle() {
        assert_eq!(Language::default(), Language::Es);
        assert_eq!(Language::Es.code(), "es");
        assert_eq!(Language::En.code(), "en");
        assert_eq!(Language::from_code("es"), Language::Es);
        assert_eq!(Language::from_code("en"), Language::En);
        assert_eq!(Language::from_code("en-US"), Language::En);
        assert_eq!(Language::from_code("unknown"), Language::Es);
        assert_eq!(Language::Es.native_name(), "Español");
        assert_eq!(Language::En.native_name(), "English");
        assert_eq!(Language::Es.toggle(), Language::En);
        assert_eq!(Language::En.toggle(), Language::Es);
    }

    #[test]
    fn all_text_variants_are_non_empty_in_both_languages() {
        for &key in Text::ALL {
            let es = t(Language::Es, key);
            let en = t(Language::En, key);
            assert!(
                !es.trim().is_empty(),
                "Spanish translation is empty for {key:?}"
            );
            assert!(
                !en.trim().is_empty(),
                "English translation is empty for {key:?}"
            );
            assert_eq!(Language::Es.tr(key), es);
            assert_eq!(Language::En.tr(key), en);
        }
    }

    #[test]
    fn catalog_section_and_description_translations_work() {
        assert_eq!(
            translate_catalog_section(Language::Es, "FUENTES DE ENERGÍA"),
            "FUENTES DE ENERGÍA"
        );
        assert_eq!(
            translate_catalog_section(Language::En, "FUENTES DE ENERGÍA"),
            "POWER SOURCES"
        );
        assert_eq!(
            translate_catalog_section(Language::En, "1. FUENTES DE ENERGÍA"),
            "1. POWER SOURCES"
        );
        assert_eq!(
            translate_catalog_section(Language::En, "FUENTES DE ALIMENTACIÓN"),
            "POWER SUPPLIES"
        );
        assert_eq!(
            translate_catalog_section(Language::En, "COMPONENTES PASIVOS"),
            "PASSIVE COMPONENTS"
        );
        assert_eq!(
            translate_catalog_section(Language::En, "MIS CHIPS"),
            "MY CHIPS"
        );
        assert_eq!(
            translate_catalog_section(Language::En, "1.1 Baterías"),
            "1.1 Batteries"
        );

        let desc_es = "Mantiene una diferencia de potencial continua entre + y −.";
        assert_eq!(
            translate_catalog_description(Language::Es, "Baterías", desc_es),
            desc_es
        );
        let desc_en = translate_catalog_description(Language::En, "Baterías", desc_es);
        assert!(desc_en.contains("DC potential difference"));
    }

    #[test]
    fn requested_menu_home_and_settings_labels_match() {
        assert_eq!(t(Language::Es, Text::MenuFile), "Archivo");
        assert_eq!(t(Language::En, Text::MenuFile), "File");
        assert_eq!(t(Language::Es, Text::MenuEdit), "Edición");
        assert_eq!(t(Language::En, Text::MenuEdit), "Edit");
        assert_eq!(t(Language::Es, Text::MenuView), "Vista");
        assert_eq!(t(Language::En, Text::MenuView), "View");
        assert_eq!(t(Language::Es, Text::MenuGrid), "Cuadrícula");
        assert_eq!(t(Language::En, Text::MenuGrid), "Grid");
        assert_eq!(t(Language::Es, Text::MenuPrebuilt), "Pre-hechos");
        assert_eq!(t(Language::En, Text::MenuPrebuilt), "Pre-built");

        assert_eq!(t(Language::Es, Text::Home), "Inicio");
        assert_eq!(t(Language::En, Text::Home), "Home");
        assert_eq!(t(Language::Es, Text::SavedCircuits), "Circuitos guardados");
        assert_eq!(t(Language::En, Text::SavedCircuits), "Saved circuits");
        assert_eq!(t(Language::Es, Text::ColumnName), "Nombre");
        assert_eq!(t(Language::En, Text::ColumnName), "Name");
        assert_eq!(t(Language::Es, Text::ColumnLocation), "Ubicación");
        assert_eq!(t(Language::En, Text::ColumnLocation), "Location");
        assert_eq!(t(Language::Es, Text::ColumnLastOpened), "Última apertura");
        assert_eq!(t(Language::En, Text::ColumnLastOpened), "Last opened");
        assert_eq!(t(Language::Es, Text::ColumnType), "Tipo");
        assert_eq!(t(Language::En, Text::ColumnType), "Type");
        assert_eq!(t(Language::Es, Text::BtnNew), "Nuevo");
        assert_eq!(t(Language::En, Text::BtnNew), "New");
        assert_eq!(t(Language::Es, Text::BtnOpen), "Abrir");
        assert_eq!(t(Language::En, Text::BtnOpen), "Open");
        assert_eq!(t(Language::Es, Text::KindSchematic), "Esquemático");
        assert_eq!(t(Language::En, Text::KindSchematic), "Schematic");
        assert_eq!(t(Language::Es, Text::KindLogic), "Lógico");
        assert_eq!(t(Language::En, Text::KindLogic), "Logic");

        assert_eq!(t(Language::Es, Text::Settings), "Ajustes");
        assert_eq!(t(Language::En, Text::Settings), "Settings");
        assert_eq!(t(Language::Es, Text::About), "Acerca de");
        assert_eq!(t(Language::En, Text::About), "About");
        assert_eq!(t(Language::Es, Text::VersionLabel), "Versión");
        assert_eq!(t(Language::En, Text::VersionLabel), "Version");
        assert_eq!(t(Language::Es, Text::LicenseLabel), "Licencia");
        assert_eq!(t(Language::En, Text::LicenseLabel), "License");
        assert_eq!(
            t(Language::Es, Text::LicenseGnuGplV3),
            "GNU General Public License v3.0 (GNU GPLv3)"
        );
        assert_eq!(
            t(Language::En, Text::LicenseGnuGplV3),
            "GNU General Public License v3.0 (GNU GPLv3)"
        );
        assert_eq!(t(Language::Es, Text::AuthorLabel), "Autor");
        assert_eq!(t(Language::En, Text::AuthorLabel), "Author");
        assert_eq!(t(Language::Es, Text::RepositoryLabel), "Repositorio");
        assert_eq!(t(Language::En, Text::RepositoryLabel), "Repository");
        assert_eq!(
            t(Language::Es, Text::NoCustomIconSelected),
            "Sin imagen configurada"
        );
        assert_eq!(
            t(Language::En, Text::NoCustomIconSelected),
            "No image configured"
        );
        assert_eq!(
            t(Language::Es, Text::BackToMainMenu),
            "Volver al menú principal"
        );
        assert_eq!(t(Language::En, Text::BackToMainMenu), "Back to Main Menu");
    }
}
