use eframe::egui::{self, Color32, CornerRadius, Shadow, Stroke, Visuals};
use serde::{Deserialize, Serialize};

/// Built-in Visual Studio Code color themes supported across the entire application.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemeId {
    #[default]
    DarkModern,
    DarkPlus,
    LightModern,
    LightPlus,
    Monokai,
    MonokaiDimmed,
    SolarizedDark,
    SolarizedLight,
    QuietLight,
    TomorrowNightBlue,
    Abyss,
    KimbieDark,
    Red,
    HighContrastDark,
    HighContrastLight,
}

/// Complete semantic color palette derived from a VS Code theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThemePalette {
    pub is_dark: bool,
    pub title_bar_bg: Color32,
    pub title_bar_fg: Color32,
    pub menu_bar_bg: Color32,
    pub toolbar_bg: Color32,
    pub panel_bg: Color32,
    pub canvas_bg: Color32,
    pub surface_elevated: Color32,
    pub border: Color32,
    pub grid: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_secondary: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub status_bar_bg: Color32,
    pub status_bar_fg: Color32,
    pub symbol_stroke: Color32,
    pub pin_idle: Color32,
    pub chip_fill: Color32,
    pub table_header_bg: Color32,
    pub table_row_even: Color32,
    pub table_row_odd: Color32,
    pub table_output_bg: Color32,
    pub selection_fill: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb(
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
    )
}

fn rgba(rgb: u32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
        alpha,
    )
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 * (1.0 - t) + y as f32 * t).round() as u8 };
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

impl ThemeId {
    /// All 15 authentic built-in VS Code themes in display order.
    #[allow(dead_code)]
    pub const ALL: &'static [ThemeId] = &[
        ThemeId::DarkModern,
        ThemeId::DarkPlus,
        ThemeId::LightModern,
        ThemeId::LightPlus,
        ThemeId::Monokai,
        ThemeId::MonokaiDimmed,
        ThemeId::SolarizedDark,
        ThemeId::SolarizedLight,
        ThemeId::QuietLight,
        ThemeId::TomorrowNightBlue,
        ThemeId::Abyss,
        ThemeId::KimbieDark,
        ThemeId::Red,
        ThemeId::HighContrastDark,
        ThemeId::HighContrastLight,
    ];

    /// Dark non-high-contrast themes, useful for grouped theme pickers.
    pub const DARK_THEMES: &'static [ThemeId] = &[
        ThemeId::DarkModern,
        ThemeId::DarkPlus,
        ThemeId::Monokai,
        ThemeId::MonokaiDimmed,
        ThemeId::SolarizedDark,
        ThemeId::TomorrowNightBlue,
        ThemeId::Abyss,
        ThemeId::KimbieDark,
        ThemeId::Red,
    ];

    /// Light non-high-contrast themes, useful for grouped theme pickers.
    pub const LIGHT_THEMES: &'static [ThemeId] = &[
        ThemeId::LightModern,
        ThemeId::LightPlus,
        ThemeId::SolarizedLight,
        ThemeId::QuietLight,
    ];

    /// High contrast accessibility themes.
    pub const HIGH_CONTRAST_THEMES: &'static [ThemeId] =
        &[ThemeId::HighContrastDark, ThemeId::HighContrastLight];

    /// Stable serialized identifier matching VS Code theme slugs.
    pub fn id(self) -> &'static str {
        match self {
            Self::DarkModern => "dark-modern",
            Self::DarkPlus => "dark-plus",
            Self::LightModern => "light-modern",
            Self::LightPlus => "light-plus",
            Self::Monokai => "monokai",
            Self::MonokaiDimmed => "monokai-dimmed",
            Self::SolarizedDark => "solarized-dark",
            Self::SolarizedLight => "solarized-light",
            Self::QuietLight => "quiet-light",
            Self::TomorrowNightBlue => "tomorrow-night-blue",
            Self::Abyss => "abyss",
            Self::KimbieDark => "kimbie-dark",
            Self::Red => "red",
            Self::HighContrastDark => "hc-dark",
            Self::HighContrastLight => "hc-light",
        }
    }

    /// Parse a theme identifier, falling back to [`ThemeId::DarkModern`].
    pub fn from_id(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark-modern" => Self::DarkModern,
            "dark-plus" => Self::DarkPlus,
            "light-modern" => Self::LightModern,
            "light-plus" => Self::LightPlus,
            "monokai" => Self::Monokai,
            "monokai-dimmed" => Self::MonokaiDimmed,
            "solarized-dark" => Self::SolarizedDark,
            "solarized-light" => Self::SolarizedLight,
            "quiet-light" => Self::QuietLight,
            "tomorrow-night-blue" => Self::TomorrowNightBlue,
            "abyss" => Self::Abyss,
            "kimbie-dark" => Self::KimbieDark,
            "red" => Self::Red,
            "hc-dark" => Self::HighContrastDark,
            "hc-light" => Self::HighContrastLight,
            _ => Self::DarkModern,
        }
    }

    /// Official VS Code theme display name.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::DarkModern => "Dark Modern",
            Self::DarkPlus => "Dark+ (default dark)",
            Self::LightModern => "Light Modern",
            Self::LightPlus => "Light+ (default light)",
            Self::Monokai => "Monokai",
            Self::MonokaiDimmed => "Monokai Dimmed",
            Self::SolarizedDark => "Solarized Dark",
            Self::SolarizedLight => "Solarized Light",
            Self::QuietLight => "Quiet Light",
            Self::TomorrowNightBlue => "Tomorrow Night Blue",
            Self::Abyss => "Abyss",
            Self::KimbieDark => "Kimbie Dark",
            Self::Red => "Red",
            Self::HighContrastDark => "Dark High Contrast",
            Self::HighContrastLight => "Light High Contrast",
        }
    }

    /// Returns `true` for dark themes and `false` for light themes.
    #[allow(dead_code)]
    pub fn is_dark(self) -> bool {
        !matches!(
            self,
            Self::LightModern
                | Self::LightPlus
                | Self::SolarizedLight
                | Self::QuietLight
                | Self::HighContrastLight
        )
    }

    /// Returns `true` for high-contrast themes.
    #[allow(dead_code)]
    pub fn is_high_contrast(self) -> bool {
        matches!(self, Self::HighContrastDark | Self::HighContrastLight)
    }

    /// Builds the full semantic color palette for this VS Code theme.
    pub fn palette(self) -> ThemePalette {
        match self {
            Self::DarkModern => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x181818),
                title_bar_fg: hex(0xCCCCCC),
                menu_bar_bg: hex(0x181818),
                toolbar_bg: hex(0x202020),
                panel_bg: hex(0x181818),
                canvas_bg: hex(0x1F1F1F),
                surface_elevated: hex(0x2B2B2B),
                border: hex(0x313131),
                grid: hex(0x2C2C2C),
                text_primary: hex(0xCCCCCC),
                text_secondary: hex(0x9D9D9D),
                text_muted: hex(0x7A7A7A),
                accent: hex(0x0078D4),
                accent_secondary: hex(0xF26B1D),
                success: hex(0x2EA043),
                warning: hex(0xCCA700),
                danger: hex(0xF14C4C),
                status_bar_bg: hex(0x181818),
                status_bar_fg: hex(0xCCCCCC),
                symbol_stroke: hex(0xE2E8F0),
                pin_idle: hex(0x94A3B8),
                chip_fill: hex(0x252526),
                table_header_bg: hex(0x252526),
                table_row_even: hex(0x1F1F1F),
                table_row_odd: hex(0x262626),
                table_output_bg: hex(0x183024),
                selection_fill: rgba(0x0078D4, 72),
            },
            Self::DarkPlus => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x3C3C3C),
                title_bar_fg: hex(0xCCCCCC),
                menu_bar_bg: hex(0x323233),
                toolbar_bg: hex(0x2D2D2D),
                panel_bg: hex(0x252526),
                canvas_bg: hex(0x1E1E1E),
                surface_elevated: hex(0x333333),
                border: hex(0x3E3E42),
                grid: hex(0x2C2C2C),
                text_primary: hex(0xD4D4D4),
                text_secondary: hex(0xA6A6A6),
                text_muted: hex(0x808080),
                accent: hex(0x007ACC),
                accent_secondary: hex(0xF26B1D),
                success: hex(0x4EC9B0),
                warning: hex(0xCCA700),
                danger: hex(0xF44747),
                status_bar_bg: hex(0x007ACC),
                status_bar_fg: hex(0xFFFFFF),
                symbol_stroke: hex(0xE5E7EB),
                pin_idle: hex(0x9CA3AF),
                chip_fill: hex(0x2D2D30),
                table_header_bg: hex(0x2D2D30),
                table_row_even: hex(0x1E1E1E),
                table_row_odd: hex(0x262626),
                table_output_bg: hex(0x1A332B),
                selection_fill: rgba(0x264F78, 128),
            },
            Self::LightModern => ThemePalette {
                is_dark: false,
                title_bar_bg: hex(0xF8F8F8),
                title_bar_fg: hex(0x3B3B3B),
                menu_bar_bg: hex(0xF3F3F3),
                toolbar_bg: hex(0xF3F3F3),
                panel_bg: hex(0xF8F8F8),
                canvas_bg: hex(0xFFFFFF),
                surface_elevated: hex(0xEBEBEB),
                border: hex(0xD9D9D9),
                grid: hex(0xE8E8E8),
                text_primary: hex(0x1F1F1F),
                text_secondary: hex(0x525252),
                text_muted: hex(0x717171),
                accent: hex(0x005FB8),
                accent_secondary: hex(0xD45500),
                success: hex(0x1A7F37),
                warning: hex(0x9A6700),
                danger: hex(0xCF222E),
                status_bar_bg: hex(0xF8F8F8),
                status_bar_fg: hex(0x3B3B3B),
                symbol_stroke: hex(0x1F2937),
                pin_idle: hex(0x64748B),
                chip_fill: hex(0xF1F5F9),
                table_header_bg: hex(0xECECEC),
                table_row_even: hex(0xFFFFFF),
                table_row_odd: hex(0xF6F6F6),
                table_output_bg: hex(0xE6F4EA),
                selection_fill: rgba(0x005FB8, 48),
            },
            Self::LightPlus => ThemePalette {
                is_dark: false,
                title_bar_bg: hex(0xDDDDDD),
                title_bar_fg: hex(0x2B2B2B),
                menu_bar_bg: hex(0xE8E8E8),
                toolbar_bg: hex(0xECECEC),
                panel_bg: hex(0xF3F3F3),
                canvas_bg: hex(0xFFFFFF),
                surface_elevated: hex(0xE4E6F1),
                border: hex(0xCCCCCC),
                grid: hex(0xE6E6E6),
                text_primary: hex(0x1E1E1E),
                text_secondary: hex(0x4E4E4E),
                text_muted: hex(0x6E6E6E),
                accent: hex(0x007ACC),
                accent_secondary: hex(0xD45500),
                success: hex(0x16825D),
                warning: hex(0xBF8803),
                danger: hex(0xE51400),
                status_bar_bg: hex(0x007ACC),
                status_bar_fg: hex(0xFFFFFF),
                symbol_stroke: hex(0x1E293B),
                pin_idle: hex(0x64748B),
                chip_fill: hex(0xEFF2F7),
                table_header_bg: hex(0xE8E8E8),
                table_row_even: hex(0xFFFFFF),
                table_row_odd: hex(0xF5F5F5),
                table_output_bg: hex(0xE3F5EE),
                selection_fill: rgba(0xADD6FF, 120),
            },
            Self::Monokai => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x1E1F1C),
                title_bar_fg: hex(0xF8F8F2),
                menu_bar_bg: hex(0x22231E),
                toolbar_bg: hex(0x2D2E27),
                panel_bg: hex(0x1E1F1C),
                canvas_bg: hex(0x272822),
                surface_elevated: hex(0x3E3D32),
                border: hex(0x49483E),
                grid: hex(0x35362D),
                text_primary: hex(0xF8F8F2),
                text_secondary: hex(0xCFCFC2),
                text_muted: hex(0x90908A),
                accent: hex(0x66D9EF),
                accent_secondary: hex(0xFD971F),
                success: hex(0xA6E22E),
                warning: hex(0xE6DB74),
                danger: hex(0xF92672),
                status_bar_bg: hex(0x414339),
                status_bar_fg: hex(0xF8F8F2),
                symbol_stroke: hex(0xF8F8F2),
                pin_idle: hex(0xA59F85),
                chip_fill: hex(0x32332B),
                table_header_bg: hex(0x34352C),
                table_row_even: hex(0x272822),
                table_row_odd: hex(0x2F3029),
                table_output_bg: hex(0x303D1E),
                selection_fill: rgba(0x878B91, 90),
            },
            Self::MonokaiDimmed => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x454545),
                title_bar_fg: hex(0xF0F0F0),
                menu_bar_bg: hex(0x333333),
                toolbar_bg: hex(0x2B2B2B),
                panel_bg: hex(0x272727),
                canvas_bg: hex(0x1E1E1E),
                surface_elevated: hex(0x383838),
                border: hex(0x484848),
                grid: hex(0x2C2C2C),
                text_primary: hex(0xD0D3D0),
                text_secondary: hex(0xA2A3A0),
                text_muted: hex(0x7E807D),
                accent: hex(0x6089B4),
                accent_secondary: hex(0xCE6700),
                success: hex(0x9AA83A),
                warning: hex(0xD0B344),
                danger: hex(0xD04545),
                status_bar_bg: hex(0x4A4A4A),
                status_bar_fg: hex(0xF2F2F2),
                symbol_stroke: hex(0xD8DBD8),
                pin_idle: hex(0x9A9B99),
                chip_fill: hex(0x2D2D2D),
                table_header_bg: hex(0x323232),
                table_row_even: hex(0x1E1E1E),
                table_row_odd: hex(0x262626),
                table_output_bg: hex(0x2D331E),
                selection_fill: rgba(0x676B71, 110),
            },
            Self::SolarizedDark => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x002C39),
                title_bar_fg: hex(0xB9C7C7),
                menu_bar_bg: hex(0x002630),
                toolbar_bg: hex(0x073642),
                panel_bg: hex(0x00212B),
                canvas_bg: hex(0x002B36),
                surface_elevated: hex(0x094352),
                border: hex(0x165161),
                grid: hex(0x0A3B48),
                text_primary: hex(0xB9C7C7),
                text_secondary: hex(0x93A1A1),
                text_muted: hex(0x6E858C),
                accent: hex(0x268BD2),
                accent_secondary: hex(0xCB4B16),
                success: hex(0x859900),
                warning: hex(0xB58900),
                danger: hex(0xDC322F),
                status_bar_bg: hex(0x00212B),
                status_bar_fg: hex(0xB2C2C2),
                symbol_stroke: hex(0xD2DEDE),
                pin_idle: hex(0x839496),
                chip_fill: hex(0x073642),
                table_header_bg: hex(0x073642),
                table_row_even: hex(0x002B36),
                table_row_odd: hex(0x05323E),
                table_output_bg: hex(0x163B29),
                selection_fill: rgba(0x268BD2, 82),
            },
            Self::SolarizedLight => ThemePalette {
                is_dark: false,
                title_bar_bg: hex(0xEEE8D5),
                title_bar_fg: hex(0x3B4D54),
                menu_bar_bg: hex(0xE9E2CE),
                toolbar_bg: hex(0xF3EDD9),
                panel_bg: hex(0xEEE8D5),
                canvas_bg: hex(0xFDF6E3),
                surface_elevated: hex(0xE4DEC9),
                border: hex(0xCFC7B0),
                grid: hex(0xEBE4CF),
                text_primary: hex(0x35474E),
                text_secondary: hex(0x52676E),
                text_muted: hex(0x6E8085),
                accent: hex(0x268BD2),
                accent_secondary: hex(0xCB4B16),
                success: hex(0x637300),
                warning: hex(0x946F00),
                danger: hex(0xDC322F),
                status_bar_bg: hex(0xEEE8D5),
                status_bar_fg: hex(0x35474E),
                symbol_stroke: hex(0x073642),
                pin_idle: hex(0x657B83),
                chip_fill: hex(0xF4EEDB),
                table_header_bg: hex(0xE6DFCB),
                table_row_even: hex(0xFDF6E3),
                table_row_odd: hex(0xF5EEDB),
                table_output_bg: hex(0xE5EED4),
                selection_fill: rgba(0x268BD2, 54),
            },
            Self::QuietLight => ThemePalette {
                is_dark: false,
                title_bar_bg: hex(0xC4B7D7),
                title_bar_fg: hex(0x261F33),
                menu_bar_bg: hex(0xEAE6F2),
                toolbar_bg: hex(0xEFEBF6),
                panel_bg: hex(0xF2F2F2),
                canvas_bg: hex(0xF5F5F5),
                surface_elevated: hex(0xE6E0F0),
                border: hex(0xD2CAE0),
                grid: hex(0xE5E5E5),
                text_primary: hex(0x2B2B2B),
                text_secondary: hex(0x525252),
                text_muted: hex(0x6E6E6E),
                accent: hex(0x705697),
                accent_secondary: hex(0xD46A28),
                success: hex(0x448C27),
                warning: hex(0xAB6526),
                danger: hex(0xAA3731),
                status_bar_bg: hex(0x705697),
                status_bar_fg: hex(0xFFFFFF),
                symbol_stroke: hex(0x2A2238),
                pin_idle: hex(0x6E667D),
                chip_fill: hex(0xECE7F4),
                table_header_bg: hex(0xE8E2F2),
                table_row_even: hex(0xF5F5F5),
                table_row_odd: hex(0xECECEF),
                table_output_bg: hex(0xE2F0DC),
                selection_fill: rgba(0x705697, 56),
            },
            Self::TomorrowNightBlue => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x001126),
                title_bar_fg: hex(0xFFFFFF),
                menu_bar_bg: hex(0x001733),
                toolbar_bg: hex(0x00204A),
                panel_bg: hex(0x001C40),
                canvas_bg: hex(0x002451),
                surface_elevated: hex(0x00346E),
                border: hex(0x164C8C),
                grid: hex(0x0A3366),
                text_primary: hex(0xFFFFFF),
                text_secondary: hex(0xBBDAFF),
                text_muted: hex(0x7FA1D4),
                accent: hex(0x4E94CE),
                accent_secondary: hex(0xFFC58F),
                success: hex(0xD1F1A9),
                warning: hex(0xFFEEAD),
                danger: hex(0xFF9DA4),
                status_bar_bg: hex(0x001126),
                status_bar_fg: hex(0xFFFFFF),
                symbol_stroke: hex(0xFFFFFF),
                pin_idle: hex(0x9BB8E0),
                chip_fill: hex(0x002E66),
                table_header_bg: hex(0x002E66),
                table_row_even: hex(0x002451),
                table_row_odd: hex(0x002B5E),
                table_output_bg: hex(0x0E3D47),
                selection_fill: rgba(0x003F8E, 140),
            },
            Self::Abyss => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x10192C),
                title_bar_fg: hex(0xD6DEEB),
                menu_bar_bg: hex(0x0B1224),
                toolbar_bg: hex(0x0C152B),
                panel_bg: hex(0x060621),
                canvas_bg: hex(0x000C18),
                surface_elevated: hex(0x181F2F),
                border: hex(0x2B3B58),
                grid: hex(0x102036),
                text_primary: hex(0xD6DEEB),
                text_secondary: hex(0x93ACC9),
                text_muted: hex(0x6680A3),
                accent: hex(0x4D8CE8),
                accent_secondary: hex(0xF280D0),
                success: hex(0x22AA44),
                warning: hex(0xFFEEBB),
                danger: hex(0xF48771),
                status_bar_bg: hex(0x10192C),
                status_bar_fg: hex(0xD6DEEB),
                symbol_stroke: hex(0xE2EAF6),
                pin_idle: hex(0x889EBF),
                chip_fill: hex(0x0E182B),
                table_header_bg: hex(0x131E36),
                table_row_even: hex(0x000C18),
                table_row_odd: hex(0x081526),
                table_output_bg: hex(0x0B2B22),
                selection_fill: rgba(0x4D8CE8, 84),
            },
            Self::KimbieDark => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x423523),
                title_bar_fg: hex(0xEEDAC0),
                menu_bar_bg: hex(0x3A2C18),
                toolbar_bg: hex(0x2F2212),
                panel_bg: hex(0x362712),
                canvas_bg: hex(0x221A0F),
                surface_elevated: hex(0x4E3C24),
                border: hex(0x655035),
                grid: hex(0x352817),
                text_primary: hex(0xEEDAC0),
                text_secondary: hex(0xD3AF86),
                text_muted: hex(0xA57A4C),
                accent: hex(0x8AB1B0),
                accent_secondary: hex(0xF79A32),
                success: hex(0x889B4A),
                warning: hex(0xF06431),
                danger: hex(0xDC3958),
                status_bar_bg: hex(0x423523),
                status_bar_fg: hex(0xEEDAC0),
                symbol_stroke: hex(0xF3E2CA),
                pin_idle: hex(0xC29F78),
                chip_fill: hex(0x3B2C18),
                table_header_bg: hex(0x42321C),
                table_row_even: hex(0x221A0F),
                table_row_odd: hex(0x2C2214),
                table_output_bg: hex(0x31381C),
                selection_fill: rgba(0x84613D, 128),
            },
            Self::Red => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x770000),
                title_bar_fg: hex(0xF8F8F8),
                menu_bar_bg: hex(0x580000),
                toolbar_bg: hex(0x490000),
                panel_bg: hex(0x330000),
                canvas_bg: hex(0x390000),
                surface_elevated: hex(0x5C0A0A),
                border: hex(0x802020),
                grid: hex(0x4F0C0C),
                text_primary: hex(0xF8F8F8),
                text_secondary: hex(0xE7C0C0),
                text_muted: hex(0xC79292),
                accent: hex(0xE5484D),
                accent_secondary: hex(0xFEC758),
                success: hex(0x99C794),
                warning: hex(0xFFD479),
                danger: hex(0xFF6B6B),
                status_bar_bg: hex(0x700000),
                status_bar_fg: hex(0xF8F8F8),
                symbol_stroke: hex(0xFFFFFF),
                pin_idle: hex(0xE2B4B4),
                chip_fill: hex(0x4B0707),
                table_header_bg: hex(0x520808),
                table_row_even: hex(0x390000),
                table_row_odd: hex(0x450606),
                table_output_bg: hex(0x3B2D14),
                selection_fill: rgba(0x880000, 140),
            },
            Self::HighContrastDark => ThemePalette {
                is_dark: true,
                title_bar_bg: hex(0x000000),
                title_bar_fg: hex(0xFFFFFF),
                menu_bar_bg: hex(0x000000),
                toolbar_bg: hex(0x0A0A0A),
                panel_bg: hex(0x000000),
                canvas_bg: hex(0x000000),
                surface_elevated: hex(0x141414),
                border: hex(0x6FC3DF),
                grid: hex(0x2A2A2A),
                text_primary: hex(0xFFFFFF),
                text_secondary: hex(0xE6E6E6),
                text_muted: hex(0xC2C2C2),
                accent: hex(0x6FC3DF),
                accent_secondary: hex(0xF38518),
                success: hex(0x89D185),
                warning: hex(0xFFE600),
                danger: hex(0xF48771),
                status_bar_bg: hex(0x000000),
                status_bar_fg: hex(0xFFFFFF),
                symbol_stroke: hex(0xFFFFFF),
                pin_idle: hex(0xD4D4D4),
                chip_fill: hex(0x0D0D0D),
                table_header_bg: hex(0x141414),
                table_row_even: hex(0x000000),
                table_row_odd: hex(0x101010),
                table_output_bg: hex(0x0E2B14),
                selection_fill: rgba(0x6FC3DF, 110),
            },
            Self::HighContrastLight => ThemePalette {
                is_dark: false,
                title_bar_bg: hex(0xFFFFFF),
                title_bar_fg: hex(0x000000),
                menu_bar_bg: hex(0xF5F5F5),
                toolbar_bg: hex(0xF5F5F5),
                panel_bg: hex(0xFFFFFF),
                canvas_bg: hex(0xFFFFFF),
                surface_elevated: hex(0xEBEBEB),
                border: hex(0x0F4A85),
                grid: hex(0xD0D0D0),
                text_primary: hex(0x000000),
                text_secondary: hex(0x292929),
                text_muted: hex(0x4A4A4A),
                accent: hex(0x0F4A85),
                accent_secondary: hex(0xB5200D),
                success: hex(0x107C10),
                warning: hex(0x8A5600),
                danger: hex(0xB5200D),
                status_bar_bg: hex(0xFFFFFF),
                status_bar_fg: hex(0x000000),
                symbol_stroke: hex(0x000000),
                pin_idle: hex(0x333333),
                chip_fill: hex(0xF2F2F2),
                table_header_bg: hex(0xEAEAEA),
                table_row_even: hex(0xFFFFFF),
                table_row_odd: hex(0xF4F4F4),
                table_output_bg: hex(0xDDF3DD),
                selection_fill: rgba(0x0F4A85, 58),
            },
        }
    }

    /// Applies this VS Code theme's visuals to the given [`egui::Context`].
    pub fn apply(self, ctx: &egui::Context) {
        self.apply_to_context(ctx);
    }

    /// Applies this VS Code theme's visuals to the given [`egui::Context`].
    pub fn apply_to_context(self, ctx: &egui::Context) {
        ctx.set_visuals(self.palette().egui_visuals());
    }
}

impl ThemePalette {
    /// WCAG 2.1 relative luminance in `[0.0, 1.0]`.
    pub fn relative_luminance(c: Color32) -> f32 {
        fn channel(v: u8) -> f32 {
            let s = v as f32 / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    /// WCAG 2.1 contrast ratio between two opaque colors (ranges from `1.0` to `21.0`).
    pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
        let la = Self::relative_luminance(a);
        let lb = Self::relative_luminance(b);
        let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// Chooses crisp white or black foreground text for optimal contrast on `bg`.
    pub fn contrasting_text(bg: Color32) -> Color32 {
        let white_ratio = Self::contrast_ratio(bg, Color32::WHITE);
        let black_ratio = Self::contrast_ratio(bg, Color32::BLACK);
        if white_ratio >= black_ratio {
            Color32::WHITE
        } else {
            Color32::BLACK
        }
    }

    /// Converts this semantic palette into a complete, accessible [`egui::Visuals`] theme.
    pub fn egui_visuals(&self) -> Visuals {
        let mut v = if self.is_dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };

        let hovered_bg = blend(
            self.surface_elevated,
            self.accent,
            if self.is_dark { 0.22 } else { 0.14 },
        );
        let on_accent = Self::contrasting_text(self.accent);
        let corner = CornerRadius::same(4);

        v.dark_mode = self.is_dark;
        v.override_text_color = None;
        v.weak_text_color = Some(self.text_secondary);
        v.hyperlink_color = self.accent;
        v.faint_bg_color = self.table_row_odd;
        v.extreme_bg_color = self.canvas_bg;
        v.text_edit_bg_color = Some(self.canvas_bg);
        v.code_bg_color = self.surface_elevated;
        v.warn_fg_color = self.warning;
        v.error_fg_color = self.danger;

        v.window_fill = self.panel_bg;
        v.panel_fill = self.panel_bg;
        v.window_stroke = Stroke::new(1.0_f32, self.border);
        v.window_corner_radius = CornerRadius::same(6);
        v.menu_corner_radius = corner;

        let shadow_alpha = if self.is_dark { 110 } else { 36 };
        v.window_shadow = Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: Color32::from_black_alpha(shadow_alpha),
        };
        v.popup_shadow = Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha(shadow_alpha),
        };

        v.selection.bg_fill = self.selection_fill;
        v.selection.stroke = Stroke::new(1.0_f32, self.accent);

        v.widgets.noninteractive.bg_fill = self.panel_bg;
        v.widgets.noninteractive.weak_bg_fill = self.panel_bg;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.border);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        v.widgets.noninteractive.corner_radius = corner;

        v.widgets.inactive.bg_fill = self.surface_elevated;
        v.widgets.inactive.weak_bg_fill = self.surface_elevated;
        v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, self.border);
        v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        v.widgets.inactive.corner_radius = corner;

        v.widgets.hovered.bg_fill = hovered_bg;
        v.widgets.hovered.weak_bg_fill = hovered_bg;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.accent);
        v.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, self.text_primary);
        v.widgets.hovered.corner_radius = corner;
        v.widgets.hovered.expansion = 0.0;

        v.widgets.active.bg_fill = self.accent;
        v.widgets.active.weak_bg_fill = self.accent;
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, self.accent);
        v.widgets.active.fg_stroke = Stroke::new(1.5_f32, on_accent);
        v.widgets.active.corner_radius = corner;
        v.widgets.active.expansion = 0.0;

        v.widgets.open.bg_fill = self.surface_elevated;
        v.widgets.open.weak_bg_fill = self.surface_elevated;
        v.widgets.open.bg_stroke = Stroke::new(1.0_f32, self.accent);
        v.widgets.open.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
        v.widgets.open.corner_radius = corner;

        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn all_fifteen_themes_exist_and_round_trip() {
        assert_eq!(ThemeId::ALL.len(), 15);
        assert_eq!(ThemeId::default(), ThemeId::DarkModern);

        let mut ids = HashSet::new();
        for &theme in ThemeId::ALL {
            let slug = theme.id();
            assert!(!slug.is_empty());
            assert!(!theme.display_name().is_empty());
            assert!(ids.insert(slug), "duplicate theme id: {slug}");
            assert_eq!(ThemeId::from_id(slug), theme);
            assert_eq!(ThemeId::from_id(&slug.to_uppercase()), theme);
        }
        assert_eq!(ThemeId::from_id("unknown-theme"), ThemeId::DarkModern);
    }

    #[test]
    fn theme_groups_partition_all_themes() {
        let total = ThemeId::DARK_THEMES.len()
            + ThemeId::LIGHT_THEMES.len()
            + ThemeId::HIGH_CONTRAST_THEMES.len();
        assert_eq!(total, ThemeId::ALL.len());
    }

    #[test]
    fn dark_and_light_themes_meet_wcag_contrast() {
        for &theme in ThemeId::ALL {
            let p = theme.palette();
            assert_eq!(p.is_dark, theme.is_dark(), "is_dark mismatch for {theme:?}");

            let canvas_lum = ThemePalette::relative_luminance(p.canvas_bg);
            let text_lum = ThemePalette::relative_luminance(p.text_primary);
            if theme.is_dark() {
                assert!(
                    canvas_lum < 0.15,
                    "dark theme {theme:?} canvas should be dark (lum={canvas_lum})"
                );
                assert!(
                    text_lum > 0.45,
                    "dark theme {theme:?} text_primary should be light (lum={text_lum})"
                );
            } else {
                assert!(
                    canvas_lum > 0.5,
                    "light theme {theme:?} canvas should be light (lum={canvas_lum})"
                );
                assert!(
                    text_lum < 0.25,
                    "light theme {theme:?} text_primary should be dark (lum={text_lum})"
                );
            }

            let canvas_text_contrast = ThemePalette::contrast_ratio(p.canvas_bg, p.text_primary);
            let panel_text_contrast = ThemePalette::contrast_ratio(p.panel_bg, p.text_primary);
            let title_contrast = ThemePalette::contrast_ratio(p.title_bar_bg, p.title_bar_fg);
            let status_contrast = ThemePalette::contrast_ratio(p.status_bar_bg, p.status_bar_fg);
            let symbol_contrast = ThemePalette::contrast_ratio(p.canvas_bg, p.symbol_stroke);

            assert!(
                canvas_text_contrast >= 4.5,
                "{theme:?} canvas/text contrast too low: {canvas_text_contrast:.2}"
            );
            assert!(
                panel_text_contrast >= 4.5,
                "{theme:?} panel/text contrast too low: {panel_text_contrast:.2}"
            );
            assert!(
                title_contrast >= 4.5,
                "{theme:?} title bar contrast too low: {title_contrast:.2}"
            );
            assert!(
                status_contrast >= 4.5,
                "{theme:?} status bar contrast too low: {status_contrast:.2}"
            );
            assert!(
                symbol_contrast >= 4.5,
                "{theme:?} symbol stroke contrast too low: {symbol_contrast:.2}"
            );

            if theme.is_high_contrast() {
                assert!(
                    canvas_text_contrast >= 15.0,
                    "{theme:?} high contrast ratio too low: {canvas_text_contrast:.2}"
                );
            }

            let visuals = p.egui_visuals();
            assert_eq!(visuals.dark_mode, p.is_dark);
            assert_eq!(visuals.panel_fill, p.panel_bg);
            assert_eq!(visuals.window_fill, p.panel_bg);
            assert_eq!(visuals.extreme_bg_color, p.canvas_bg);
        }
    }
}
