use crate::i18n::{Language, Text};
use crate::shortcuts::{ShortcutCategory, all_shortcuts};
use crate::theme::{ThemeId, ThemePalette};
use crate::updater::{
    REPO_OWNER, REPO_WEB_URL, TRACKED_BRANCH, UpdateChecker, UpdateStatus, build_info,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Layout, Margin,
    Order, PointerButton, Pos2, Rect, ResizeDirection, RichText, ScrollArea, Sense, Stroke,
    StrokeKind, UiBuilder, Vec2, ViewportCommand,
};
use std::path::{Path, PathBuf};

/// Height of the custom frameless title bar in logical pixels.
pub const TITLE_BAR_HEIGHT: f32 = 36.0;

const RESIZE_EDGE_PX: f32 = 5.0;
const RESIZE_CORNER_PX: f32 = 10.0;

// ============================================================================
// Color & Painting Utilities (Theme-Agnostic, High Contrast Safe)
// ============================================================================

fn blend_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 * (1.0 - t) + y as f32 * t).round() as u8 };
    Color32::from_rgb(mix(a.r(), b.r()), mix(a.g(), b.g()), mix(a.b(), b.b()))
}

fn hover_tint(base: Color32, fg: Color32, is_dark: bool) -> Color32 {
    blend_color(base, fg, if is_dark { 0.12 } else { 0.08 })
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

fn strip_step_number(title: &str) -> &str {
    let trimmed = title.trim();
    if let Some(rest) = trimmed
        .strip_prefix("1.")
        .or_else(|| trimmed.strip_prefix("2."))
        .or_else(|| trimmed.strip_prefix("3."))
    {
        rest.trim()
    } else {
        trimmed
    }
}

fn paint_modal_backdrop(ctx: &egui::Context, id_salt: &str, palette: &ThemePalette) {
    let screen = ctx.content_rect();
    let alpha = if palette.is_dark { 145 } else { 95 };
    egui::Area::new(Id::new(id_salt))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .interactable(true)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter().rect_filled(
                rect,
                CornerRadius::ZERO,
                Color32::from_black_alpha(alpha),
            );
        });
}

fn modal_frame(palette: &ThemePalette) -> Frame {
    Frame::NONE
        .fill(palette.panel_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(8))
        .shadow(palette.egui_visuals().window_shadow)
        .inner_margin(Margin::same(20))
}

fn primary_button<'a>(label: &'a str, palette: &ThemePalette) -> egui::Button<'a> {
    let fg = ThemePalette::contrasting_text(palette.accent);
    egui::Button::new(RichText::new(label).color(fg).strong())
        .fill(palette.accent)
        .stroke(Stroke::new(1.0_f32, palette.accent))
        .corner_radius(CornerRadius::same(5))
}

fn secondary_button<'a>(label: &'a str, palette: &ThemePalette) -> egui::Button<'a> {
    egui::Button::new(RichText::new(label).color(palette.text_primary))
        .fill(palette.surface_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(5))
}

fn danger_button<'a>(label: &'a str, palette: &ThemePalette) -> egui::Button<'a> {
    let bg = blend_color(
        palette.surface_elevated,
        palette.danger,
        if palette.is_dark { 0.22 } else { 0.12 },
    );
    egui::Button::new(RichText::new(label).color(palette.danger).strong())
        .fill(bg)
        .stroke(Stroke::new(1.0_f32, palette.danger))
        .corner_radius(CornerRadius::same(5))
}

/// Paints the user-provided application logo texture with subtle rounded corners.
/// When `logo` is `None`, nothing is painted or allocated.
pub fn paint_app_logo(
    ui: &mut egui::Ui,
    logo: Option<&egui::TextureHandle>,
    size: f32,
    _palette: &ThemePalette,
) {
    let Some(tex) = logo else {
        return;
    };
    let radius = (size * 0.2).round().clamp(3.0, 12.0) as u8;
    ui.add(
        egui::Image::new((tex.id(), Vec2::splat(size))).corner_radius(CornerRadius::same(radius)),
    );
}

// ============================================================================
// Custom Vector Icons & Icon Action Button (Zero Emojis)
// ============================================================================

/// Vector icon identifiers used by [`icon_action_button`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromeIcon {
    Gear,
    Info,
}

/// Paints a crisp 8-tooth vector gear ring with a transparent inner hole.
pub fn paint_gear_icon(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let r = radius.max(3.0);
    let ring_r = r * 0.60;
    let ring_w = (r * 0.26).clamp(1.3, 4.0);
    let r_base = ring_r + ring_w * 0.20;
    let r_tip = r;
    let half_base = (r * 0.16).clamp(0.7, 3.0);
    let half_tip = (r * 0.115).clamp(0.55, 2.2);

    for i in 0..8 {
        let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
        let (sin_a, cos_a) = angle.sin_cos();
        let dir = Vec2::new(cos_a, sin_a);
        let perp = Vec2::new(-sin_a, cos_a);

        let p0 = center + dir * r_base - perp * half_base;
        let p1 = center + dir * r_tip - perp * half_tip;
        let p2 = center + dir * r_tip + perp * half_tip;
        let p3 = center + dir * r_base + perp * half_base;

        painter.add(egui::Shape::convex_polygon(
            vec![p0, p1, p2, p3],
            color,
            Stroke::NONE,
        ));
    }

    painter.circle_stroke(center, ring_r, Stroke::new(ring_w, color));
}

/// Paints a crisp vector circle containing a centered `i` stem and dot.
pub fn paint_info_icon(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
    let r = radius.max(3.0);
    let stroke_w = (r * 0.20).clamp(1.2, 2.4);
    painter.circle_stroke(center, r - stroke_w * 0.5, Stroke::new(stroke_w, color));

    let dot_r = (r * 0.145).clamp(0.95, 2.2);
    painter.circle_filled(Pos2::new(center.x, center.y - r * 0.34), dot_r, color);

    let stem_w = (r * 0.22).clamp(1.3, 2.6);
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - r * 0.05),
            Pos2::new(center.x, center.y + r * 0.44),
        ],
        Stroke::new(stem_w, color),
    );
}

/// Renders a bordered, hoverable button with a crisp vector icon on the left and a text label,
/// styled consistently with the active VS Code theme.
pub fn icon_action_button(
    ui: &mut egui::Ui,
    label: &str,
    icon: ChromeIcon,
    palette: &ThemePalette,
    min_width: f32,
) -> egui::Response {
    let font = FontId::proportional(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, palette.text_primary);

    let pad_l = 10.0;
    let icon_box = 15.0;
    let gap = 8.0;
    let pad_r = 12.0;
    let total_w = (pad_l + icon_box + gap + galley.size().x + pad_r).max(min_width);
    let total_h = 30.0;

    let (rect, response) = ui.allocate_exact_size(Vec2::new(total_w, total_h), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();

    let fill = if pressed {
        blend_color(
            palette.surface_elevated,
            palette.accent,
            if palette.is_dark { 0.28 } else { 0.18 },
        )
    } else if hovered {
        blend_color(
            palette.surface_elevated,
            palette.accent,
            if palette.is_dark { 0.16 } else { 0.10 },
        )
    } else {
        palette.surface_elevated
    };

    let border_col = if hovered || pressed {
        palette.accent
    } else {
        palette.border
    };

    let icon_col = if hovered || pressed {
        palette.accent
    } else {
        palette.text_primary
    };

    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(5),
        fill,
        Stroke::new(1.0_f32, border_col),
        StrokeKind::Inside,
    );

    let icon_center = Pos2::new(rect.left() + pad_l + icon_box * 0.5, rect.center().y);
    match icon {
        ChromeIcon::Gear => paint_gear_icon(painter, icon_center, 6.8, icon_col),
        ChromeIcon::Info => paint_info_icon(painter, icon_center, 6.8, icon_col),
    }

    let text_pos = Pos2::new(
        rect.left() + pad_l + icon_box + gap,
        rect.center().y - galley.size().y * 0.5,
    );
    painter.galley(text_pos, galley, palette.text_primary);

    response.on_hover_cursor(CursorIcon::PointingHand)
}

// ============================================================================
// 1. Frameless Window Edge Resize Handles
// ============================================================================

/// Pure edge/corner hit-test for frameless window resizing.
pub fn detect_resize_edge(rect: Rect, pos: Pos2) -> Option<ResizeDirection> {
    if !rect.contains(pos) {
        return None;
    }
    let near_left = pos.x - rect.left() <= RESIZE_EDGE_PX;
    let near_right = rect.right() - pos.x <= RESIZE_EDGE_PX;
    let near_top = pos.y - rect.top() <= RESIZE_EDGE_PX;
    let near_bottom = rect.bottom() - pos.y <= RESIZE_EDGE_PX;

    let corner_left = pos.x - rect.left() <= RESIZE_CORNER_PX;
    let corner_right = rect.right() - pos.x <= RESIZE_CORNER_PX;
    let corner_top = pos.y - rect.top() <= RESIZE_CORNER_PX;
    let corner_bottom = rect.bottom() - pos.y <= RESIZE_CORNER_PX;

    if (near_left && corner_top) || (near_top && corner_left) {
        Some(ResizeDirection::NorthWest)
    } else if (near_right && corner_top) || (near_top && corner_right) {
        Some(ResizeDirection::NorthEast)
    } else if (near_left && corner_bottom) || (near_bottom && corner_left) {
        Some(ResizeDirection::SouthWest)
    } else if (near_right && corner_bottom) || (near_bottom && corner_right) {
        Some(ResizeDirection::SouthEast)
    } else if near_top {
        Some(ResizeDirection::North)
    } else if near_bottom {
        Some(ResizeDirection::South)
    } else if near_left {
        Some(ResizeDirection::West)
    } else if near_right {
        Some(ResizeDirection::East)
    } else {
        None
    }
}

/// Detects pointer hover/press along the outer 5px edges and corners of a frameless
/// window, updates the cursor icon, and triggers [`ViewportCommand::BeginResize`].
pub fn handle_window_resize_edges(ctx: &egui::Context) {
    let (is_maximized, is_fullscreen, hover_pos, primary_pressed, any_down) = ctx.input(|i| {
        (
            i.viewport().maximized.unwrap_or(false),
            i.viewport().fullscreen.unwrap_or(false),
            i.pointer.hover_pos(),
            i.pointer.primary_pressed(),
            i.pointer.any_down(),
        )
    });

    if is_maximized || is_fullscreen {
        return;
    }

    let Some(pos) = hover_pos else {
        return;
    };

    let rect = ctx.content_rect();
    let Some(dir) = detect_resize_edge(rect, pos) else {
        return;
    };

    if !any_down || primary_pressed {
        let icon = match dir {
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::ResizeNwSe,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::ResizeNeSw,
            ResizeDirection::North | ResizeDirection::South => CursorIcon::ResizeVertical,
            ResizeDirection::West | ResizeDirection::East => CursorIcon::ResizeHorizontal,
        };
        ctx.set_cursor_icon(icon);
    }

    if primary_pressed {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}

// ============================================================================
// 2. Left-Aligned Custom Frameless Title Bar (VS Code Integrated Style)
// ============================================================================

/// High-level workspace view currently shown in the application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromeView {
    MainMenu,
    Schematic,
    Logic,
}

/// Read-only state passed into [`show_title_bar`].
pub struct TitleBarProps<'a> {
    pub active_view: ChromeView,
    pub document_name: &'a str,
    pub has_unsaved_changes: bool,
    pub lang: Language,
    pub palette: &'a ThemePalette,
    pub app_logo: Option<&'a egui::TextureHandle>,
    pub update_available: bool,
    pub update_short_sha: Option<&'a str>,
}

/// User actions emitted by [`show_title_bar`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleBarAction {
    None,
    OpenUpdateModal,
    RequestClose,
}

/// Renders the VS Code-inspired left-aligned custom frameless title bar (`36px` height).
///
/// - On [`ChromeView::MainMenu`], renders only the optional custom logo and `"Electronics Lab"` on the left.
/// - On [`ChromeView::Schematic`] and [`ChromeView::Logic`], renders the app title, integrated left menus
///   via `render_menus`, and a subtle document name with unsaved-changes indicator.
/// - The remaining middle region supports dragging and double-clicking to maximize/restore.
/// - The right edge shows only an optional update badge and crisp vector window controls.
pub fn show_title_bar<F>(
    ctx: &egui::Context,
    props: &TitleBarProps<'_>,
    render_menus: F,
) -> TitleBarAction
where
    F: FnOnce(&mut egui::Ui),
{
    let mut action = TitleBarAction::None;
    let palette = props.palette;
    let lang = props.lang;
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));

    let frame = Frame::NONE
        .fill(palette.title_bar_bg)
        .inner_margin(Margin::symmetric(0, 0));

    egui::TopBottomPanel::top("electronics_lab_title_bar")
        .exact_height(TITLE_BAR_HEIGHT)
        .frame(frame)
        .show(ctx, |ui| {
            let bar_rect = ui.max_rect();

            // Subtle 1px bottom border separating title bar from workspace.
            ui.painter().line_segment(
                [
                    Pos2::new(bar_rect.left(), bar_rect.bottom() - 0.5),
                    Pos2::new(bar_rect.right(), bar_rect.bottom() - 0.5),
                ],
                Stroke::new(1.0_f32, palette.border),
            );

            // Background drag & double-click maximize region (child widgets placed
            // afterwards automatically take pointer priority over this background sense).
            let drag_resp = ui.interact(
                bar_rect,
                Id::new("electronics_lab_title_bar_drag"),
                Sense::click_and_drag(),
            );
            if drag_resp.drag_started_by(PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            if drag_resp.double_clicked_by(PointerButton::Primary) {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
            }

            // ---- Right Region: Window Controls + Optional Update Badge ----
            let mut right_used_min_x = bar_rect.right();
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(bar_rect)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.add_space(4.0);

                    // 1. Close button (routes through Close Confirmation Dialog)
                    if paint_window_control_button(
                        ui,
                        WindowControlKind::Close,
                        palette,
                        lang.tr(Text::Close),
                    ) {
                        action = TitleBarAction::RequestClose;
                    }

                    // 2. Maximize / Restore button
                    let max_kind = if is_maximized {
                        WindowControlKind::Restore
                    } else {
                        WindowControlKind::Maximize
                    };
                    let max_tip = if is_maximized {
                        lang.tr(Text::Restore)
                    } else {
                        lang.tr(Text::Maximize)
                    };
                    if paint_window_control_button(ui, max_kind, palette, max_tip) {
                        ctx.send_viewport_cmd(ViewportCommand::Maximized(!is_maximized));
                    }

                    // 3. Minimize button
                    if paint_window_control_button(
                        ui,
                        WindowControlKind::Minimize,
                        palette,
                        lang.tr(Text::Minimize),
                    ) {
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                    }

                    // 4. Optional Update Available Pill Badge
                    if props.update_available {
                        ui.add_space(6.0);
                        let badge_bg = blend_color(
                            palette.title_bar_bg,
                            palette.accent,
                            if palette.is_dark { 0.30 } else { 0.16 },
                        );
                        let badge_fg = if palette.is_dark {
                            palette.title_bar_fg
                        } else {
                            palette.accent
                        };
                        let label = match props.update_short_sha {
                            Some(sha) if !sha.is_empty() => {
                                format!("{} ({})", lang.tr(Text::UpdateAvailableShort), sha)
                            }
                            _ => lang.tr(Text::UpdateAvailableShort).to_string(),
                        };
                        let badge_btn = egui::Button::new(
                            RichText::new(label).color(badge_fg).size(11.0).strong(),
                        )
                        .fill(badge_bg)
                        .stroke(Stroke::new(1.0_f32, palette.accent))
                        .corner_radius(CornerRadius::same(10))
                        .min_size(Vec2::new(0.0, 22.0));

                        if ui
                            .add(badge_btn)
                            .on_hover_text(lang.tr(Text::UpdateAvailableTitle))
                            .clicked()
                        {
                            action = TitleBarAction::OpenUpdateModal;
                        }
                    }

                    right_used_min_x = ui.min_rect().left();
                },
            );

            // ---- Left Region: Optional Logo + App Title + (Editor Menus + Document Name) ----
            let left_max_x = (right_used_min_x - 14.0).max(bar_rect.left() + 14.0);
            let left_rect = Rect::from_min_max(
                Pos2::new(bar_rect.left() + 14.0, bar_rect.top()),
                Pos2::new(left_max_x, bar_rect.bottom()),
            );
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(left_rect)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;

                    if props.app_logo.is_some() {
                        paint_app_logo(ui, props.app_logo, 18.0, palette);
                    }

                    ui.label(
                        RichText::new(lang.tr(Text::AppName))
                            .color(palette.title_bar_fg)
                            .size(13.0)
                            .strong(),
                    );

                    if matches!(
                        props.active_view,
                        ChromeView::Schematic | ChromeView::Logic
                    ) {
                        paint_title_bar_divider(ui, palette);

                        // Integrated VS Code-style menus on the left of the title bar with subtle light shading
                        ui.scope(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
                            let idle_bg = blend_color(
                                palette.title_bar_bg,
                                Color32::WHITE,
                                if palette.is_dark { 0.08 } else { 0.35 },
                            );
                            let hover_bg = blend_color(
                                palette.title_bar_bg,
                                Color32::WHITE,
                                if palette.is_dark { 0.16 } else { 0.58 },
                            );
                            let subtle_stroke = Stroke::new(
                                1.0_f32,
                                blend_color(
                                    palette.title_bar_bg,
                                    palette.title_bar_fg,
                                    if palette.is_dark { 0.14 } else { 0.12 },
                                ),
                            );
                            let vis = ui.visuals_mut();
                            vis.button_frame = true;
                            vis.widgets.inactive.bg_fill = idle_bg;
                            vis.widgets.inactive.weak_bg_fill = idle_bg;
                            vis.widgets.inactive.bg_stroke = subtle_stroke;
                            vis.widgets.inactive.corner_radius = CornerRadius::same(4);
                            vis.widgets.inactive.fg_stroke =
                                Stroke::new(1.0_f32, palette.title_bar_fg);
                            vis.widgets.hovered.bg_fill = hover_bg;
                            vis.widgets.hovered.weak_bg_fill = hover_bg;
                            vis.widgets.hovered.bg_stroke = subtle_stroke;
                            vis.widgets.hovered.corner_radius = CornerRadius::same(4);
                            vis.widgets.hovered.fg_stroke =
                                Stroke::new(1.0_f32, palette.title_bar_fg);
                            vis.widgets.open.bg_fill = hover_bg;
                            vis.widgets.open.weak_bg_fill = hover_bg;
                            vis.widgets.open.bg_stroke = subtle_stroke;
                            vis.widgets.open.corner_radius = CornerRadius::same(4);
                            vis.widgets.open.fg_stroke = Stroke::new(1.0_f32, palette.title_bar_fg);
                            render_menus(ui);
                        });

                        let doc_trimmed = props.document_name.trim();
                        if !doc_trimmed.is_empty() {
                            paint_title_bar_divider(ui, palette);

                            let muted_fg =
                                blend_color(palette.title_bar_fg, palette.title_bar_bg, 0.28);
                            let doc_display = truncate_chars(doc_trimmed, 30);
                            ui.label(RichText::new(doc_display).color(muted_fg).size(12.0));

                            if props.has_unsaved_changes {
                                let (dot_rect, dot_resp) =
                                    ui.allocate_exact_size(Vec2::new(10.0, 16.0), Sense::hover());
                                ui.painter().circle_filled(
                                    dot_rect.center(),
                                    3.2,
                                    palette.accent_secondary,
                                );
                                dot_resp.on_hover_text(lang.tr(Text::UnsavedChanges));
                                ui.label(
                                    RichText::new("*")
                                        .color(palette.accent_secondary)
                                        .size(13.0)
                                        .strong(),
                                )
                                .on_hover_text(lang.tr(Text::UnsavedChanges));
                            }
                        }
                    }
                },
            );
        });

    action
}

fn paint_title_bar_divider(ui: &mut egui::Ui, palette: &ThemePalette) {
    ui.add_space(6.0);
    let (div_rect, _) = ui.allocate_exact_size(Vec2::new(1.0, 14.0), Sense::hover());
    let div_col = blend_color(palette.title_bar_bg, palette.title_bar_fg, 0.22);
    ui.painter()
        .rect_filled(div_rect, CornerRadius::ZERO, div_col);
    ui.add_space(6.0);
}

#[derive(Clone, Copy)]
enum WindowControlKind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn paint_window_control_button(
    ui: &mut egui::Ui,
    kind: WindowControlKind,
    palette: &ThemePalette,
    tooltip: &str,
) -> bool {
    let size = Vec2::new(42.0, TITLE_BAR_HEIGHT - 1.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let hovered = response.hovered();

    let idle_bg = blend_color(
        palette.title_bar_bg,
        Color32::WHITE,
        if palette.is_dark { 0.08 } else { 0.35 },
    );
    let hover_bg = blend_color(
        palette.title_bar_bg,
        Color32::WHITE,
        if palette.is_dark { 0.16 } else { 0.58 },
    );
    let subtle_stroke = Stroke::new(
        1.0_f32,
        blend_color(
            palette.title_bar_bg,
            palette.title_bar_fg,
            if palette.is_dark { 0.14 } else { 0.12 },
        ),
    );

    let (bg, icon_color, stroke) = match kind {
        WindowControlKind::Close if hovered => (
            palette.danger,
            ThemePalette::contrasting_text(palette.danger),
            Stroke::NONE,
        ),
        _ if hovered => (hover_bg, palette.title_bar_fg, subtle_stroke),
        _ => (idle_bg, palette.title_bar_fg, subtle_stroke),
    };

    let btn_rect = rect.shrink2(Vec2::new(2.0, 5.0));
    ui.painter().rect(
        btn_rect,
        CornerRadius::same(4),
        bg,
        stroke,
        StrokeKind::Inside,
    );

    let c = rect.center();
    let painter = ui.painter();
    let stroke = Stroke::new(1.25_f32, icon_color);

    match kind {
        WindowControlKind::Minimize => {
            painter.line_segment(
                [Pos2::new(c.x - 5.0, c.y + 0.5), Pos2::new(c.x + 5.0, c.y + 0.5)],
                stroke,
            );
        }
        WindowControlKind::Maximize => {
            let box_rect = Rect::from_center_size(c, Vec2::splat(9.5));
            painter.rect_stroke(box_rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
        }
        WindowControlKind::Restore => {
            let front = Rect::from_min_size(Pos2::new(c.x - 5.0, c.y - 2.5), Vec2::splat(7.5));
            let back_top = Pos2::new(c.x - 2.5, c.y - 5.0);
            let back_tr = Pos2::new(c.x + 5.0, c.y - 5.0);
            let back_br = Pos2::new(c.x + 5.0, c.y + 2.5);
            painter.line_segment([back_top, back_tr], stroke);
            painter.line_segment([back_tr, back_br], stroke);
            painter.line_segment([back_top, Pos2::new(back_top.x, front.top())], stroke);
            painter.line_segment([Pos2::new(front.right(), back_br.y), back_br], stroke);
            painter.rect_stroke(front, CornerRadius::ZERO, stroke, StrokeKind::Inside);
        }
        WindowControlKind::Close => {
            let r = 4.5;
            painter.line_segment(
                [Pos2::new(c.x - r, c.y - r), Pos2::new(c.x + r, c.y + r)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + r, c.y - r), Pos2::new(c.x - r, c.y + r)],
                stroke,
            );
        }
    }

    let clicked = response.clicked();
    response.on_hover_text(tooltip);
    clicked
}

// ============================================================================
// 3. Visual Setup Wizard / Dedicated First-Run Installer (Vertical 1 -> 2 -> 3)
// ============================================================================

/// Persistent UI state for the 3-step Setup Wizard.
#[derive(Clone, Debug)]
pub struct SetupWizardState {
    pub open: bool,
    /// `0` = Language, `1` = Visual Theme, `2` = Workspace & Preferences.
    pub step: u8,
    pub language: Language,
    pub theme: ThemeId,
    pub working_dir: Option<PathBuf>,
    /// `0` = Lines, `1` = Dots, `2` = Hidden (matches `AppSettings::grid_style`).
    pub grid_style: u8,
    pub check_updates_on_startup: bool,
}

impl Default for SetupWizardState {
    fn default() -> Self {
        Self {
            open: false,
            step: 0,
            language: Language::default(),
            theme: ThemeId::default(),
            working_dir: None,
            grid_style: 0,
            check_updates_on_startup: true,
        }
    }
}

impl SetupWizardState {
    /// Creates a new wizard state pre-populated from the current application preferences.
    pub fn from_preferences(
        open: bool,
        language: Language,
        theme: ThemeId,
        working_dir: Option<PathBuf>,
        grid_style: u8,
        check_updates_on_startup: bool,
    ) -> Self {
        Self {
            open,
            step: 0,
            language,
            theme,
            working_dir,
            grid_style: grid_style.min(2),
            check_updates_on_startup,
        }
    }
}

/// Action emitted by [`show_setup_wizard`] so `SimulatorApp` can apply and persist changes live.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetupWizardAction {
    None,
    LanguageChanged(Language),
    ThemeChanged(ThemeId),
    ChooseWorkingDir,
    PreferencesChanged,
    Skip,
    Finish,
}

/// Renders the dedicated full-panel 3-step Visual Setup Wizard with vertical `1 -> 2 -> 3`
/// rounded bubble modules connected by vertical dotted lines inside `CentralPanel`.
pub fn show_setup_wizard(
    ctx: &egui::Context,
    state: &mut SetupWizardState,
    palette: &ThemePalette,
    app_logo: Option<&egui::TextureHandle>,
) -> SetupWizardAction {
    if !state.open {
        return SetupWizardAction::None;
    }

    let mut action = SetupWizardAction::None;
    let lang = state.language;

    let panel_frame = Frame::NONE
        .fill(palette.canvas_bg)
        .shadow(egui::Shadow::NONE)
        .inner_margin(Margin::symmetric(24, 18));

    egui::CentralPanel::default()
        .frame(panel_frame)
        .show(ctx, |ui| {
            ui.visuals_mut().window_shadow = egui::Shadow::NONE;
            ui.visuals_mut().popup_shadow = egui::Shadow::NONE;
            let avail = ui.available_rect_before_wrap();
            let container_w = avail.width().clamp(360.0, 740.0);
            let left_x = avail.center().x - container_w * 0.5;
            let container_rect = Rect::from_min_size(
                Pos2::new(left_x, avail.top()),
                Vec2::new(container_w, avail.height()),
            );

            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(container_rect)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    // ---- Header: Optional User Logo + Welcome Title ----
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.0;
                        if app_logo.is_some() {
                            paint_app_logo(ui, app_logo, 46.0, palette);
                        }
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(lang.tr(Text::WizardTitle))
                                    .color(palette.text_primary)
                                    .size(21.0)
                                    .strong(),
                            );
                            ui.add_space(2.0);
                            ui.label(
                                RichText::new(lang.tr(Text::WizardSubtitle))
                                    .color(palette.text_secondary)
                                    .size(12.5),
                            );
                        });
                    });

                    ui.add_space(14.0);

                    // ---- Vertical 1 -> 2 -> 3 Bubble Modules Connected by Dotted Lines ----
                    let timeline_h = (ui.available_height() - 56.0).max(200.0);
                    ScrollArea::vertical()
                        .id_salt("setup_wizard_vertical_timeline")
                        .max_height(timeline_h)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());

                            // Bubble 1: Language
                            let step1_summary = state.language.native_name().to_string();
                            if render_wizard_bubble(
                                ui,
                                0,
                                "1",
                                strip_step_number(lang.tr(Text::WizardStep1Title)),
                                &step1_summary,
                                state.step,
                                palette,
                                |ui| {
                                    if let Some(new_lang) =
                                        render_wizard_step_language(ui, state.language, palette)
                                    {
                                        state.language = new_lang;
                                        action = SetupWizardAction::LanguageChanged(new_lang);
                                    }
                                },
                            ) {
                                state.step = 0;
                            }

                            // Dotted vertical connector: 1 -> 2
                            paint_vertical_dotted_connector(
                                ui,
                                28.0,
                                26.0,
                                state.step > 0,
                                palette,
                            );

                            // Bubble 2: Visual Theme
                            let step2_summary = state.theme.display_name().to_string();
                            if render_wizard_bubble(
                                ui,
                                1,
                                "2",
                                strip_step_number(lang.tr(Text::WizardStep2Title)),
                                &step2_summary,
                                state.step,
                                palette,
                                |ui| {
                                    if let Some(new_theme) =
                                        render_wizard_step_theme(ui, state.theme, lang, palette)
                                    {
                                        state.theme = new_theme;
                                        action = SetupWizardAction::ThemeChanged(new_theme);
                                    }
                                },
                            ) {
                                state.step = 1;
                            }

                            // Dotted vertical connector: 2 -> 3
                            paint_vertical_dotted_connector(
                                ui,
                                28.0,
                                26.0,
                                state.step > 1,
                                palette,
                            );

                            // Bubble 3: Workspace & Preferences
                            let grid_label = match state.grid_style {
                                1 => lang.tr(Text::GridDots),
                                2 => lang.tr(Text::GridHidden),
                                _ => lang.tr(Text::GridLines),
                            };
                            let step3_summary = state
                                .working_dir
                                .as_ref()
                                .and_then(|p| p.file_name())
                                .and_then(|n| n.to_str())
                                .map(|folder| format!("{folder} · {grid_label}"))
                                .unwrap_or_else(|| grid_label.to_string());
                            if render_wizard_bubble(
                                ui,
                                2,
                                "3",
                                strip_step_number(lang.tr(Text::WizardStep3Title)),
                                &step3_summary,
                                state.step,
                                palette,
                                |ui| {
                                    let step_action =
                                        render_wizard_step_workspace(ui, state, lang, palette);
                                    if step_action != SetupWizardAction::None {
                                        action = step_action;
                                    }
                                },
                            ) {
                                state.step = 2;
                            }
                        });

                    ui.add_space(10.0);
                    ui.separator();
                    ui.add_space(10.0);

                    // ---- Footer Navigation Bar ----
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                secondary_button(lang.tr(Text::WizardSkip), palette)
                                    .min_size(Vec2::new(88.0, 32.0)),
                            )
                            .clicked()
                        {
                            state.open = false;
                            action = SetupWizardAction::Skip;
                        }

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            if state.step >= 2 {
                                if ui
                                    .add(
                                        primary_button(lang.tr(Text::WizardFinish), palette)
                                            .min_size(Vec2::new(112.0, 32.0)),
                                    )
                                    .clicked()
                                {
                                    state.open = false;
                                    action = SetupWizardAction::Finish;
                                }
                            } else if ui
                                .add(
                                    primary_button(lang.tr(Text::WizardNext), palette)
                                        .min_size(Vec2::new(112.0, 32.0)),
                                )
                                .clicked()
                            {
                                state.step = (state.step + 1).min(2);
                            }

                            if state.step > 0
                                && ui
                                    .add(
                                        secondary_button(lang.tr(Text::WizardBack), palette)
                                            .min_size(Vec2::new(92.0, 32.0)),
                                    )
                                    .clicked()
                            {
                                state.step = state.step.saturating_sub(1);
                            }
                        });
                    });
                },
            );
        });

    action
}

#[allow(clippy::too_many_arguments)]
fn render_wizard_bubble<FBody>(
    ui: &mut egui::Ui,
    step_idx: u8,
    number_label: &str,
    title: &str,
    summary: &str,
    active_step: u8,
    palette: &ThemePalette,
    render_body: FBody,
) -> bool
where
    FBody: FnOnce(&mut egui::Ui),
{
    let is_active = active_step == step_idx;
    let is_completed = active_step > step_idx;
    let mut jumped_back = false;

    let card_fill = if is_active {
        palette.panel_bg
    } else if is_completed {
        blend_color(
            palette.panel_bg,
            palette.accent,
            if palette.is_dark { 0.10 } else { 0.06 },
        )
    } else {
        blend_color(palette.canvas_bg, palette.panel_bg, 0.72)
    };

    let card_stroke = if is_active {
        Stroke::new(1.8_f32, palette.accent)
    } else if is_completed {
        Stroke::new(1.0_f32, blend_color(palette.border, palette.accent, 0.55))
    } else {
        Stroke::new(1.0_f32, palette.border)
    };

    Frame::NONE
        .fill(card_fill)
        .stroke(card_stroke)
        .shadow(egui::Shadow::NONE)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            // Header row: numbered circle badge + title + right summary pill
            let header_h = 30.0;
            let header_w = ui.available_width();
            let header_sense = if is_completed {
                Sense::click()
            } else {
                Sense::hover()
            };
            let (header_rect, header_resp) =
                ui.allocate_exact_size(Vec2::new(header_w, header_h), header_sense);

            if is_completed && header_resp.hovered() {
                ui.painter().rect_filled(
                    header_rect.expand2(Vec2::new(4.0, 2.0)),
                    CornerRadius::same(8),
                    hover_tint(card_fill, palette.accent, palette.is_dark),
                );
            }

            let painter = ui.painter();
            let circle_center = Pos2::new(header_rect.left() + 14.0, header_rect.center().y);
            let circle_r = 13.0;

            let (circle_fill, circle_border, circle_fg) = if is_active {
                (
                    palette.accent,
                    palette.accent,
                    ThemePalette::contrasting_text(palette.accent),
                )
            } else if is_completed {
                (
                    palette.success,
                    palette.success,
                    ThemePalette::contrasting_text(palette.success),
                )
            } else {
                (
                    palette.surface_elevated,
                    palette.border,
                    palette.text_secondary,
                )
            };

            painter.circle_filled(circle_center, circle_r, circle_fill);
            painter.circle_stroke(circle_center, circle_r, Stroke::new(1.0_f32, circle_border));
            painter.text(
                circle_center,
                Align2::CENTER_CENTER,
                number_label,
                FontId::proportional(13.0),
                circle_fg,
            );

            let title_col = if is_active || is_completed {
                palette.text_primary
            } else {
                palette.text_secondary
            };
            painter.text(
                Pos2::new(circle_center.x + circle_r + 12.0, header_rect.center().y),
                Align2::LEFT_CENTER,
                title,
                FontId::proportional(14.5),
                title_col,
            );

            // Right-side status summary pill for completed or inactive bubbles
            if !is_active && !summary.is_empty() {
                let summary_text = truncate_chars(summary, 30);
                let pill_col = if is_completed {
                    palette.accent
                } else {
                    palette.text_muted
                };
                painter.text(
                    Pos2::new(header_rect.right() - 6.0, header_rect.center().y),
                    Align2::RIGHT_CENTER,
                    summary_text,
                    FontId::proportional(12.0),
                    pill_col,
                );
            }

            if is_completed
                && header_resp
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
            {
                jumped_back = true;
            }

            // Expanded interactive body only for the active bubble
            if is_active {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(10.0);
                render_body(ui);
            }
        });

    jumped_back
}

fn paint_vertical_dotted_connector(
    ui: &mut egui::Ui,
    x_offset: f32,
    height: f32,
    completed: bool,
    palette: &ThemePalette,
) {
    let width = ui.available_width().max(x_offset * 2.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let x = rect.left() + x_offset;
    let color = if completed {
        palette.accent
    } else {
        blend_color(palette.border, palette.text_muted, 0.45)
    };

    let dot_count = 6usize;
    let top = rect.top() + 3.0;
    let bottom = rect.bottom() - 3.0;
    let step = (bottom - top) / (dot_count - 1) as f32;

    let painter = ui.painter();
    for i in 0..dot_count {
        let y = top + i as f32 * step;
        painter.circle_filled(Pos2::new(x, y), 1.85, color);
    }
}

/// Clean bilingual language selector cards with radio indicators (NO `ES`/`EN` circular badges).
fn render_language_cards(
    ui: &mut egui::Ui,
    current: Language,
    palette: &ThemePalette,
    card_height: f32,
) -> Option<Language> {
    let mut chosen = None;
    let cards = [
        (Language::Es, "Español", "Interfaz completa en español"),
        (Language::En, "English", "Complete English interface"),
    ];

    ui.columns(2, |cols| {
        for (i, (lang_opt, title, desc)) in cards.into_iter().enumerate() {
            let selected = current == lang_opt;
            let col_ui = &mut cols[i];
            let card_w = (col_ui.available_width() - 4.0).max(130.0);
            let (rect, resp) =
                col_ui.allocate_exact_size(Vec2::new(card_w, card_height), Sense::click());

            let fill = if selected {
                blend_color(
                    palette.surface_elevated,
                    palette.accent,
                    if palette.is_dark { 0.22 } else { 0.12 },
                )
            } else if resp.hovered() {
                hover_tint(
                    palette.surface_elevated,
                    palette.text_primary,
                    palette.is_dark,
                )
            } else {
                palette.surface_elevated
            };
            let stroke = if selected {
                Stroke::new(2.0_f32, palette.accent)
            } else if resp.hovered() {
                Stroke::new(1.2_f32, palette.accent)
            } else {
                Stroke::new(1.0_f32, palette.border)
            };

            let painter = col_ui.painter();
            painter.rect(
                rect,
                CornerRadius::same(8),
                fill,
                stroke,
                StrokeKind::Inside,
            );

            // Clean radio indicator on the left (zero ES/EN text bubbles)
            let radio_center = Pos2::new(rect.left() + 24.0, rect.center().y);
            let radio_border = if selected {
                palette.accent
            } else {
                palette.text_muted
            };
            painter.circle_stroke(radio_center, 8.5, Stroke::new(1.8_f32, radio_border));
            if selected {
                painter.circle_filled(radio_center, 4.5, palette.accent);
            }

            // Title & description text inside card
            let text_rect = Rect::from_min_max(
                Pos2::new(rect.left() + 44.0, rect.top() + 12.0),
                Pos2::new(rect.right() - 14.0, rect.bottom() - 10.0),
            );
            col_ui.scope_builder(UiBuilder::new().max_rect(text_rect), |ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(title)
                            .color(palette.text_primary)
                            .size(15.0)
                            .strong(),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(desc)
                            .color(palette.text_secondary)
                            .size(12.0),
                    );
                });
            });

            if resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
                && current != lang_opt
            {
                chosen = Some(lang_opt);
            }
        }
    });

    chosen
}

fn render_wizard_step_language(
    ui: &mut egui::Ui,
    current: Language,
    palette: &ThemePalette,
) -> Option<Language> {
    ui.label(
        RichText::new(current.tr(Text::WizardChooseLanguage))
            .color(palette.text_secondary)
            .size(12.5),
    );
    ui.add_space(10.0);
    render_language_cards(ui, current, palette, 76.0)
}

fn render_wizard_step_theme(
    ui: &mut egui::Ui,
    current: ThemeId,
    lang: Language,
    palette: &ThemePalette,
) -> Option<ThemeId> {
    let mut chosen = None;

    ui.label(
        RichText::new(lang.tr(Text::WizardChooseTheme))
            .color(palette.text_secondary)
            .size(12.5),
    );
    ui.add_space(6.0);

    ScrollArea::vertical()
        .id_salt("wizard_themes_scroll")
        .max_height(265.0)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let groups = [
                (lang.tr(Text::WizardThemeDarkGroup), ThemeId::DARK_THEMES),
                (lang.tr(Text::WizardThemeLightGroup), ThemeId::LIGHT_THEMES),
                (
                    lang.tr(Text::WizardThemeHcGroup),
                    ThemeId::HIGH_CONTRAST_THEMES,
                ),
            ];

            for (group_title, themes) in groups {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(group_title)
                        .color(palette.text_secondary)
                        .size(11.5)
                        .strong(),
                );
                ui.add_space(4.0);

                let cols_count = 3usize;
                for chunk in themes.chunks(cols_count) {
                    ui.columns(cols_count, |cols| {
                        for (idx, &theme_id) in chunk.iter().enumerate() {
                            if paint_theme_preview_card(
                                &mut cols[idx],
                                theme_id,
                                theme_id == current,
                                palette,
                            ) {
                                chosen = Some(theme_id);
                            }
                        }
                    });
                    ui.add_space(6.0);
                }
            }
        });

    chosen
}

fn paint_theme_preview_card(
    ui: &mut egui::Ui,
    theme_id: ThemeId,
    selected: bool,
    active_palette: &ThemePalette,
) -> bool {
    let width = (ui.available_width() - 4.0).max(110.0);
    let height = 92.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let tp = theme_id.palette();

    let outer_fill = if selected {
        blend_color(
            active_palette.surface_elevated,
            active_palette.accent,
            if active_palette.is_dark { 0.24 } else { 0.14 },
        )
    } else if resp.hovered() {
        hover_tint(
            active_palette.surface_elevated,
            active_palette.text_primary,
            active_palette.is_dark,
        )
    } else {
        active_palette.surface_elevated
    };

    let outer_stroke = if selected {
        Stroke::new(2.0_f32, active_palette.accent)
    } else if resp.hovered() {
        Stroke::new(1.2_f32, active_palette.accent)
    } else {
        Stroke::new(1.0_f32, active_palette.border)
    };

    let painter = ui.painter();
    painter.rect(
        rect,
        CornerRadius::same(6),
        outer_fill,
        outer_stroke,
        StrokeKind::Inside,
    );

    // Mini VS Code + Electronics Lab preview window
    let preview = Rect::from_min_max(
        Pos2::new(rect.left() + 7.0, rect.top() + 7.0),
        Pos2::new(rect.right() - 7.0, rect.bottom() - 24.0),
    );
    painter.rect_filled(preview, CornerRadius::same(4), tp.canvas_bg);

    // Mini title bar
    let title_h = 9.5;
    let title_bar = Rect::from_min_max(
        preview.min,
        Pos2::new(preview.right(), preview.top() + title_h),
    );
    painter.rect_filled(title_bar, CornerRadius::same(2), tp.title_bar_bg);
    for (i, col) in [tp.danger, tp.warning, tp.success].into_iter().enumerate() {
        painter.circle_filled(
            Pos2::new(title_bar.left() + 6.0 + i as f32 * 6.0, title_bar.center().y),
            1.7,
            col,
        );
    }

    // Mini status bar
    let status_h = 6.5;
    let status_bar = Rect::from_min_max(
        Pos2::new(preview.left(), preview.bottom() - status_h),
        preview.max,
    );
    painter.rect_filled(status_bar, CornerRadius::same(1), tp.status_bar_bg);

    // Mini sidebar
    let side_w = preview.width() * 0.26;
    let sidebar = Rect::from_min_max(
        Pos2::new(preview.left(), title_bar.bottom()),
        Pos2::new(preview.left() + side_w, status_bar.top()),
    );
    painter.rect_filled(sidebar, CornerRadius::ZERO, tp.panel_bg);
    for row in 0..3 {
        let y = sidebar.top() + 7.0 + row as f32 * 8.5;
        let line_w = side_w * if row == 1 { 0.72 } else { 0.56 };
        let col = if row == 0 { tp.accent } else { tp.text_muted };
        painter.line_segment(
            [
                Pos2::new(sidebar.left() + 4.0, y),
                Pos2::new(sidebar.left() + 4.0 + line_w, y),
            ],
            Stroke::new(2.0_f32, col),
        );
    }

    // Mini circuit canvas with grid lines, wire, and chip
    let canvas = Rect::from_min_max(
        Pos2::new(sidebar.right(), title_bar.bottom()),
        Pos2::new(preview.right(), status_bar.top()),
    );
    painter.line_segment(
        [
            Pos2::new(canvas.center().x, canvas.top() + 2.0),
            Pos2::new(canvas.center().x, canvas.bottom() - 2.0),
        ],
        Stroke::new(0.8_f32, tp.grid),
    );
    painter.line_segment(
        [
            Pos2::new(canvas.left() + 2.0, canvas.center().y),
            Pos2::new(canvas.right() - 2.0, canvas.center().y),
        ],
        Stroke::new(0.8_f32, tp.grid),
    );

    let cy = canvas.center().y;
    let left_node = Pos2::new(canvas.left() + 9.0, cy);
    let right_node = Pos2::new(canvas.right() - 9.0, cy);
    let chip = Rect::from_center_size(canvas.center(), Vec2::new(22.0, 14.0));
    painter.line_segment(
        [left_node, Pos2::new(chip.left(), cy)],
        Stroke::new(1.6_f32, tp.accent),
    );
    painter.line_segment(
        [Pos2::new(chip.right(), cy), right_node],
        Stroke::new(1.6_f32, tp.accent_secondary),
    );
    painter.rect(
        chip,
        CornerRadius::same(2),
        tp.chip_fill,
        Stroke::new(1.2_f32, tp.symbol_stroke),
        StrokeKind::Inside,
    );
    painter.circle_filled(left_node, 2.2, tp.success);
    painter.circle_filled(right_node, 2.2, tp.accent_secondary);

    painter.rect_stroke(
        preview,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, tp.border),
        StrokeKind::Inside,
    );

    let label_pos = Pos2::new(rect.left() + 8.0, rect.bottom() - 12.0);
    let short_name = truncate_chars(theme_id.display_name(), 20);
    painter.text(
        label_pos,
        Align2::LEFT_CENTER,
        short_name,
        FontId::proportional(11.0),
        if selected {
            active_palette.text_primary
        } else {
            active_palette.text_secondary
        },
    );

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn render_wizard_step_workspace(
    ui: &mut egui::Ui,
    state: &mut SetupWizardState,
    lang: Language,
    palette: &ThemePalette,
) -> SetupWizardAction {
    let mut action = SetupWizardAction::None;

    ui.label(
        RichText::new(lang.tr(Text::WizardWorkspacePrefs))
            .color(palette.text_secondary)
            .size(12.5),
    );
    ui.add_space(12.0);

    // 1. Working directory: label on left, path + location selector button at the far right (no shaded box)
    let full_path = state
        .working_dir
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| match lang {
            Language::Es => "Carpeta predeterminada del sistema".to_string(),
            Language::En => "Default system folder".to_string(),
        });
    let short_path = truncate_chars(&full_path, 38);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(lang.tr(Text::WorkingFolder))
                .color(palette.text_primary)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if ui
                .add(secondary_button(lang.tr(Text::ChooseFolder), palette))
                .clicked()
            {
                action = SetupWizardAction::ChooseWorkingDir;
            }
            ui.label(
                RichText::new(short_path)
                    .color(palette.text_secondary)
                    .monospace()
                    .size(11.5),
            )
            .on_hover_text(&full_path);
        });
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(10.0);

    // 2. Grid style: all options in ONE single horizontal line (no shaded box)
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(lang.tr(Text::MenuGrid))
                .color(palette.text_primary)
                .strong(),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            // Reversed inside right_to_left so visual left-to-right order is Lines | Dots | Hidden
            let options = [
                (2u8, lang.tr(Text::GridHidden)),
                (1u8, lang.tr(Text::GridDots)),
                (0u8, lang.tr(Text::GridLines)),
            ];
            for (val, label) in options {
                if ui.radio(state.grid_style == val, label).clicked() && state.grid_style != val {
                    state.grid_style = val;
                    action = SetupWizardAction::PreferencesChanged;
                }
            }
        });
    });

    ui.add_space(14.0);
    ui.separator();
    ui.add_space(12.0);

    // 3. Automatic updates on main (stable): centered at the very bottom (no shaded box)
    let update_label = format!(
        "{} ({TRACKED_BRANCH} / stable)",
        lang.tr(Text::WizardAutoUpdates)
    );
    let galley = ui.painter().layout_no_wrap(
        update_label.clone(),
        egui::TextStyle::Body.resolve(ui.style()),
        palette.text_primary,
    );
    let checkbox_total_w = galley.size().x + 26.0;
    let lead_pad = ((ui.available_width() - checkbox_total_w) * 0.5).max(0.0);
    ui.horizontal(|ui| {
        ui.add_space(lead_pad);
        if ui
            .checkbox(&mut state.check_updates_on_startup, update_label)
            .changed()
        {
            action = SetupWizardAction::PreferencesChanged;
        }
    });

    action
}

// ============================================================================
// 4. Settings Modal & About Modal (Main Menu Bottom-Left Buttons)
// ============================================================================

/// User action emitted by [`show_settings_modal`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsModalAction {
    None,
    LanguageChanged(Language),
    ThemeChanged(ThemeId),
    ChooseWorkingDir,
    CheckUpdatesNow,
    RunSetupWizard,
    PreferencesChanged,
}

/// Renders the centered Settings (`Ajustes` / `Settings`) modal with version & update controls,
/// bilingual language selector, grouped VS Code theme selector, workspace/grid preferences,
/// and Setup Wizard relaunch action.
#[allow(clippy::too_many_arguments)]
pub fn show_settings_modal(
    ctx: &egui::Context,
    open: &mut bool,
    lang: Language,
    theme: ThemeId,
    palette: &ThemePalette,
    working_dir: Option<&Path>,
    grid_style: &mut u8,
    check_updates_on_startup: &mut bool,
    update_status: &UpdateStatus,
) -> SettingsModalAction {
    if !*open {
        return SettingsModalAction::None;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
        return SettingsModalAction::None;
    }

    let mut action = SettingsModalAction::None;
    paint_modal_backdrop(ctx, "electronics_lab_settings_backdrop", palette);

    let screen = ctx.content_rect();
    let modal_w = (screen.width() - 32.0).clamp(400.0, 640.0);
    let modal_h = (screen.height() - 40.0).clamp(360.0, 580.0);

    egui::Window::new("electronics_lab_settings_modal")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(modal_w, modal_h))
        .frame(modal_frame(palette))
        .show(ctx, |ui| {
            // ---- Header ----
            ui.horizontal(|ui| {
                let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                paint_gear_icon(ui.painter(), icon_rect.center(), 9.0, palette.accent);
                ui.add_space(4.0);
                ui.label(
                    RichText::new(lang.tr(Text::Settings))
                        .color(palette.text_primary)
                        .size(18.0)
                        .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close_btn = egui::Button::new(
                        RichText::new("×")
                            .color(palette.text_secondary)
                            .size(16.0)
                            .strong(),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::splat(26.0));
                    if ui
                        .add(close_btn)
                        .on_hover_text(lang.tr(Text::Close))
                        .clicked()
                    {
                        *open = false;
                    }
                });
            });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(10.0);

            let section_frame = || {
                Frame::NONE
                    .fill(palette.surface_elevated)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::same(12))
            };

            let scroll_h = (ui.available_height() - 48.0).max(180.0);
            ScrollArea::vertical()
                .id_salt("settings_modal_scroll")
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    // 1. Version & Updates
                    section_frame().show(ui, |ui| {
                        let info = build_info();
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(lang.tr(Text::VersionLabel))
                                    .color(palette.text_primary)
                                    .size(13.5)
                                    .strong(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let checking = matches!(update_status, UpdateStatus::Checking);
                                if ui
                                    .add_enabled(
                                        !checking,
                                        secondary_button(lang.tr(Text::CheckForUpdatesNow), palette),
                                    )
                                    .clicked()
                                {
                                    action = SettingsModalAction::CheckUpdatesNow;
                                }
                            });
                        });

                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "v{} ({}) · {TRACKED_BRANCH} (stable)",
                                    info.version, info.short_sha
                                ))
                                .color(palette.text_secondary)
                                .monospace()
                                .size(12.0),
                            );
                        });

                        ui.add_space(4.0);
                        match update_status {
                            UpdateStatus::Idle => {}
                            UpdateStatus::Checking => {
                                ui.label(
                                    RichText::new(lang.tr(Text::CheckingUpdates))
                                        .color(palette.accent)
                                        .size(12.0),
                                );
                            }
                            UpdateStatus::UpToDate { .. } => {
                                ui.label(
                                    RichText::new(lang.tr(Text::UpToDate))
                                        .color(palette.success)
                                        .size(12.0)
                                        .strong(),
                                );
                            }
                            UpdateStatus::UpdateAvailable { remote, .. } => {
                                ui.label(
                                    RichText::new(format!(
                                        "{}: {} ({})",
                                        lang.tr(Text::UpdateAvailableShort),
                                        remote.short_sha,
                                        truncate_chars(&remote.message, 46)
                                    ))
                                    .color(palette.accent)
                                    .size(12.0)
                                    .strong(),
                                );
                            }
                            UpdateStatus::Error(err) => {
                                ui.label(
                                    RichText::new(format!(
                                        "{} ({})",
                                        lang.tr(Text::UpdateCheckFailed),
                                        truncate_chars(err, 64)
                                    ))
                                    .color(palette.danger)
                                    .size(11.5),
                                );
                            }
                        }

                        ui.add_space(6.0);
                        let auto_label = format!(
                            "{} ({TRACKED_BRANCH} / stable)",
                            lang.tr(Text::WizardAutoUpdates)
                        );
                        if ui.checkbox(check_updates_on_startup, auto_label).changed() {
                            action = SettingsModalAction::PreferencesChanged;
                        }
                    });

                    ui.add_space(10.0);

                    // 2. Language (Clean radio cards — NO ES/EN badges!)
                    section_frame().show(ui, |ui| {
                        ui.label(
                            RichText::new(lang.tr(Text::LanguageLabel))
                                .color(palette.text_primary)
                                .size(13.5)
                                .strong(),
                        );
                        ui.add_space(8.0);
                        if let Some(new_lang) = render_language_cards(ui, lang, palette, 66.0) {
                            action = SettingsModalAction::LanguageChanged(new_lang);
                        }
                    });

                    ui.add_space(10.0);

                    // 3. VS Code Themes (Grouped Dark / Light / High Contrast with swatches)
                    section_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(lang.tr(Text::Theme))
                                    .color(palette.text_primary)
                                    .size(13.5)
                                    .strong(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(theme.display_name())
                                        .color(palette.accent)
                                        .size(12.0)
                                        .strong(),
                                );
                                paint_theme_swatch(ui, theme, Vec2::new(18.0, 12.0));
                            });
                        });
                        ui.add_space(8.0);

                        let groups = [
                            (lang.tr(Text::WizardThemeDarkGroup), ThemeId::DARK_THEMES),
                            (lang.tr(Text::WizardThemeLightGroup), ThemeId::LIGHT_THEMES),
                            (
                                lang.tr(Text::WizardThemeHcGroup),
                                ThemeId::HIGH_CONTRAST_THEMES,
                            ),
                        ];

                        for (g_idx, (group_name, themes)) in groups.into_iter().enumerate() {
                            if g_idx > 0 {
                                ui.add_space(6.0);
                            }
                            ui.label(
                                RichText::new(group_name)
                                    .color(palette.text_muted)
                                    .size(11.0)
                                    .strong(),
                            );
                            ui.add_space(4.0);

                            for chunk in themes.chunks(3) {
                                ui.columns(3, |cols| {
                                    for (idx, &theme_id) in chunk.iter().enumerate() {
                                        if paint_compact_theme_option(
                                            &mut cols[idx],
                                            theme_id,
                                            theme_id == theme,
                                            palette,
                                        ) && theme_id != theme
                                        {
                                            action = SettingsModalAction::ThemeChanged(theme_id);
                                        }
                                    }
                                });
                                ui.add_space(4.0);
                            }
                        }
                    });

                    ui.add_space(10.0);

                    // 4. Workspace & Grid
                    section_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(lang.tr(Text::WorkingFolder))
                                    .color(palette.text_primary)
                                    .size(13.5)
                                    .strong(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(secondary_button(lang.tr(Text::ChooseFolder), palette))
                                    .clicked()
                                {
                                    action = SettingsModalAction::ChooseWorkingDir;
                                }
                            });
                        });
                        ui.add_space(4.0);
                        let dir_text = working_dir
                            .map(|p| p.display().to_string())
                            .unwrap_or_else(|| match lang {
                                Language::Es => "Carpeta predeterminada del sistema".to_string(),
                                Language::En => "Default system folder".to_string(),
                            });
                        ui.label(
                            RichText::new(dir_text)
                                .color(palette.text_secondary)
                                .monospace()
                                .size(11.5),
                        );

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(lang.tr(Text::MenuGrid))
                                .color(palette.text_primary)
                                .strong(),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            let options = [
                                (0u8, lang.tr(Text::GridLines)),
                                (1u8, lang.tr(Text::GridDots)),
                                (2u8, lang.tr(Text::GridHidden)),
                            ];
                            for (val, label) in options {
                                if ui.radio(*grid_style == val, label).clicked()
                                    && *grid_style != val
                                {
                                    *grid_style = val;
                                    action = SettingsModalAction::PreferencesChanged;
                                }
                            }
                        });
                    });
                });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            // ---- Footer ----
            ui.horizontal(|ui| {
                if ui
                    .add(secondary_button(lang.tr(Text::RunSetupWizard), palette))
                    .clicked()
                {
                    *open = false;
                    action = SettingsModalAction::RunSetupWizard;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            primary_button(lang.tr(Text::Close), palette)
                                .min_size(Vec2::new(96.0, 28.0)),
                        )
                        .clicked()
                    {
                        *open = false;
                    }
                });
            });
        });

    action
}

fn paint_compact_theme_option(
    ui: &mut egui::Ui,
    theme_id: ThemeId,
    selected: bool,
    palette: &ThemePalette,
) -> bool {
    let w = (ui.available_width() - 4.0).max(110.0);
    let h = 28.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());

    let fill = if selected {
        blend_color(
            palette.panel_bg,
            palette.accent,
            if palette.is_dark { 0.28 } else { 0.16 },
        )
    } else if resp.hovered() {
        hover_tint(palette.panel_bg, palette.text_primary, palette.is_dark)
    } else {
        palette.panel_bg
    };

    let stroke = if selected {
        Stroke::new(1.6_f32, palette.accent)
    } else if resp.hovered() {
        Stroke::new(1.0_f32, palette.accent)
    } else {
        Stroke::new(1.0_f32, palette.border)
    };

    let painter = ui.painter();
    painter.rect(rect, CornerRadius::same(5), fill, stroke, StrokeKind::Inside);

    let tp = theme_id.palette();
    let swatch_rect = Rect::from_min_size(
        Pos2::new(rect.left() + 6.0, rect.center().y - 6.0),
        Vec2::new(16.0, 12.0),
    );
    painter.rect_filled(swatch_rect, CornerRadius::same(2), tp.canvas_bg);
    let accent_bar = Rect::from_min_max(
        swatch_rect.min,
        Pos2::new(swatch_rect.left() + 5.0, swatch_rect.bottom()),
    );
    painter.rect_filled(accent_bar, CornerRadius::same(1), tp.accent);
    painter.rect_stroke(
        swatch_rect,
        CornerRadius::same(2),
        Stroke::new(1.0_f32, tp.border),
        StrokeKind::Inside,
    );

    let name = truncate_chars(theme_id.display_name(), 17);
    painter.text(
        Pos2::new(swatch_rect.right() + 7.0, rect.center().y),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(11.5),
        if selected {
            palette.text_primary
        } else {
            palette.text_secondary
        },
    );

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Renders the centered About (`Acerca de` / `About`) modal showing application identity,
/// version + short commit SHA, GNU GPLv3 license, author, and a validated repository link.
///
/// Returns `true` when the user clicks the validated GitHub repository link button.
pub fn show_about_modal(
    ctx: &egui::Context,
    open: &mut bool,
    lang: Language,
    palette: &ThemePalette,
    app_logo: Option<&egui::TextureHandle>,
) -> bool {
    if !*open {
        return false;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
        return false;
    }

    let mut open_repo_clicked = false;
    paint_modal_backdrop(ctx, "electronics_lab_about_backdrop", palette);

    let screen = ctx.content_rect();
    let modal_w = (screen.width() - 32.0).clamp(360.0, 480.0);

    egui::Window::new("electronics_lab_about_modal")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .min_width(modal_w)
        .max_width(modal_w)
        .frame(modal_frame(palette))
        .show(ctx, |ui| {
            // ---- Header ----
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                if app_logo.is_some() {
                    paint_app_logo(ui, app_logo, 46.0, palette);
                } else {
                    let (icon_rect, _) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::hover());
                    paint_info_icon(ui.painter(), icon_rect.center(), 13.0, palette.accent);
                }

                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(lang.tr(Text::AppName))
                            .color(palette.text_primary)
                            .size(18.5)
                            .strong(),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(lang.tr(Text::Subtitle))
                            .color(palette.text_secondary)
                            .size(12.0),
                    );
                });

                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    let close_btn = egui::Button::new(
                        RichText::new("×")
                            .color(palette.text_secondary)
                            .size(16.0)
                            .strong(),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::splat(26.0));
                    if ui
                        .add(close_btn)
                        .on_hover_text(lang.tr(Text::Close))
                        .clicked()
                    {
                        *open = false;
                    }
                });
            });

            ui.add_space(12.0);

            // ---- Application Metadata Grid ----
            let info = build_info();
            Frame::NONE
                .fill(palette.surface_elevated)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::Grid::new("about_modal_meta_grid")
                        .num_columns(2)
                        .spacing([14.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(lang.tr(Text::VersionLabel))
                                    .color(palette.text_secondary)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(format!("{} ({})", info.version, info.short_sha))
                                    .color(palette.text_primary)
                                    .monospace()
                                    .strong(),
                            );
                            ui.end_row();

                            ui.label(
                                RichText::new(lang.tr(Text::LicenseLabel))
                                    .color(palette.text_secondary)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(lang.tr(Text::LicenseGnuGplV3))
                                    .color(palette.text_primary),
                            );
                            ui.end_row();

                            ui.label(
                                RichText::new(lang.tr(Text::AuthorLabel))
                                    .color(palette.text_secondary)
                                    .strong(),
                            );
                            ui.label(RichText::new(REPO_OWNER).color(palette.text_primary).strong());
                            ui.end_row();

                            ui.label(
                                RichText::new(lang.tr(Text::RepositoryLabel))
                                    .color(palette.text_secondary)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(REPO_WEB_URL)
                                    .color(palette.accent)
                                    .monospace()
                                    .size(11.5),
                            );
                            ui.end_row();
                        });
                });

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(10.0);

            // ---- Footer ----
            ui.horizontal(|ui| {
                let safe_repo = UpdateChecker::is_safe_repo_url(REPO_WEB_URL);
                let repo_btn = ui.add_enabled(
                    safe_repo,
                    secondary_button(lang.tr(Text::UpdateOpenGitHub), palette),
                );
                if safe_repo && repo_btn.clicked() {
                    open_repo_clicked = true;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            primary_button(lang.tr(Text::Close), palette)
                                .min_size(Vec2::new(96.0, 28.0)),
                        )
                        .clicked()
                    {
                        *open = false;
                    }
                });
            });
        });

    open_repo_clicked
}

// ============================================================================
// 5. Update Notification Banner & Detail Modal
// ============================================================================

/// Action returned by [`show_update_banner`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateBannerAction {
    None,
    ViewDetails,
    OpenGitHub,
    Dismiss,
}

/// Action returned by [`show_update_modal`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateModalAction {
    None,
    OpenGitHub,
    RemindLater,
    IgnoreThisCommit,
}

/// Renders a non-intrusive accent-tinted top banner below the title bar whenever a new
/// commit is available on `main (stable)` and has not been dismissed.
pub fn show_update_banner(
    ctx: &egui::Context,
    status: &UpdateStatus,
    dismissed_sha: Option<&str>,
    lang: Language,
    palette: &ThemePalette,
) -> UpdateBannerAction {
    let UpdateStatus::UpdateAvailable { remote, .. } = status else {
        return UpdateBannerAction::None;
    };

    if dismissed_sha.is_some_and(|d| d.eq_ignore_ascii_case(&remote.sha)) {
        return UpdateBannerAction::None;
    }

    let mut action = UpdateBannerAction::None;
    let banner_bg = blend_color(
        palette.panel_bg,
        palette.accent,
        if palette.is_dark { 0.20 } else { 0.12 },
    );

    let frame = Frame::NONE
        .fill(banner_bg)
        .inner_margin(Margin::symmetric(12, 4));

    egui::TopBottomPanel::top("electronics_lab_update_banner")
        .exact_height(30.0)
        .frame(frame)
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            ui.painter().line_segment(
                [
                    Pos2::new(rect.left(), rect.bottom() - 0.5),
                    Pos2::new(rect.right(), rect.bottom() - 0.5),
                ],
                Stroke::new(1.0_f32, palette.accent),
            );

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                let (dot_rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter()
                    .circle_filled(dot_rect.center(), 4.0, palette.accent);

                ui.label(
                    RichText::new(lang.tr(Text::UpdateAvailableShort))
                        .color(palette.text_primary)
                        .size(12.0)
                        .strong(),
                );

                ui.label(
                    RichText::new(format!("{TRACKED_BRANCH} (stable) · {}", remote.short_sha))
                        .color(palette.accent)
                        .monospace()
                        .size(11.5)
                        .strong(),
                );

                let first_line = remote
                    .message
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim();
                if !first_line.is_empty() {
                    ui.label(
                        RichText::new(truncate_chars(first_line, 56))
                            .color(palette.text_secondary)
                            .size(11.5),
                    );
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;

                    let dismiss_btn = egui::Button::new(
                        RichText::new("×").color(palette.text_secondary).size(13.0),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(22.0, 20.0));
                    if ui
                        .add(dismiss_btn)
                        .on_hover_text(lang.tr(Text::UpdateDismissCommit))
                        .clicked()
                    {
                        action = UpdateBannerAction::Dismiss;
                    }

                    if UpdateChecker::is_safe_repo_url(&remote.html_url) {
                        let gh_btn = egui::Button::new(
                            RichText::new(lang.tr(Text::UpdateOpenGitHub))
                                .color(ThemePalette::contrasting_text(palette.accent))
                                .size(11.0)
                                .strong(),
                        )
                        .fill(palette.accent)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(4))
                        .min_size(Vec2::new(0.0, 21.0));
                        if ui.add(gh_btn).clicked() {
                            action = UpdateBannerAction::OpenGitHub;
                        }
                    }

                    let details_label = match lang {
                        Language::Es => "Ver detalles",
                        Language::En => "View Details",
                    };
                    let details_btn = egui::Button::new(
                        RichText::new(details_label)
                            .color(palette.text_primary)
                            .size(11.0),
                    )
                    .fill(palette.surface_elevated)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(0.0, 21.0));
                    if ui.add(details_btn).clicked() {
                        action = UpdateBannerAction::ViewDetails;
                    }
                });
            });
        });

    action
}

/// Renders the centered Update Details modal with branch, commit SHAs, author, date,
/// commit message, and URL-validated GitHub action.
pub fn show_update_modal(
    ctx: &egui::Context,
    open: &mut bool,
    status: &UpdateStatus,
    lang: Language,
    palette: &ThemePalette,
) -> UpdateModalAction {
    if !*open {
        return UpdateModalAction::None;
    }

    let UpdateStatus::UpdateAvailable { local_sha, remote } = status else {
        *open = false;
        return UpdateModalAction::None;
    };

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
        return UpdateModalAction::RemindLater;
    }

    let mut action = UpdateModalAction::None;
    paint_modal_backdrop(ctx, "electronics_lab_update_modal_backdrop", palette);

    let screen = ctx.content_rect();
    let modal_w = (screen.width() - 32.0).clamp(340.0, 490.0);

    egui::Window::new("electronics_lab_update_modal")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .min_width(modal_w)
        .max_width(modal_w)
        .frame(modal_frame(palette))
        .show(ctx, |ui| {
            ui.label(
                RichText::new(lang.tr(Text::UpdateAvailableTitle))
                    .color(palette.text_primary)
                    .size(17.5)
                    .strong(),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(lang.tr(Text::UpdateAvailableBody))
                    .color(palette.text_secondary)
                    .size(12.5),
            );
            ui.add_space(12.0);

            // Commit metadata grid
            Frame::NONE
                .fill(palette.surface_elevated)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    egui::Grid::new("update_commit_meta_grid")
                        .num_columns(2)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            let local_short = if local_sha.len() >= 7 && local_sha.is_ascii() {
                                &local_sha[..7]
                            } else {
                                local_sha.as_str()
                            };

                            ui.label(
                                RichText::new(lang.tr(Text::UpdateBranchLabel))
                                    .color(palette.text_secondary)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(format!("{TRACKED_BRANCH} (stable)"))
                                    .color(palette.text_primary)
                                    .monospace(),
                            );
                            ui.end_row();

                            ui.label(
                                RichText::new(lang.tr(Text::UpdateCurrentCommit))
                                    .color(palette.text_secondary)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(local_short)
                                    .color(palette.text_primary)
                                    .monospace(),
                            );
                            ui.end_row();

                            ui.label(
                                RichText::new(lang.tr(Text::UpdateLatestCommit))
                                    .color(palette.text_secondary)
                                    .strong(),
                            );
                            ui.label(
                                RichText::new(&remote.short_sha)
                                    .color(palette.accent)
                                    .monospace()
                                    .strong(),
                            );
                            ui.end_row();

                            ui.label(
                                RichText::new(lang.tr(Text::AuthorLabel))
                                    .color(palette.text_secondary)
                                    .strong(),
                            );
                            ui.label(RichText::new(&remote.author).color(palette.text_primary));
                            ui.end_row();

                            if !remote.date.is_empty() {
                                let date_label = match lang {
                                    Language::Es => "Fecha",
                                    Language::En => "Date",
                                };
                                ui.label(
                                    RichText::new(date_label)
                                        .color(palette.text_secondary)
                                        .strong(),
                                );
                                ui.label(
                                    RichText::new(&remote.date)
                                        .color(palette.text_secondary)
                                        .monospace(),
                                );
                                ui.end_row();
                            }
                        });
                });

            ui.add_space(10.0);

            // Commit message box
            Frame::NONE
                .fill(palette.canvas_bg)
                .stroke(Stroke::new(1.0_f32, palette.border))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::same(10))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new(&remote.message)
                            .color(palette.text_primary)
                            .size(12.5),
                    );
                });

            ui.add_space(14.0);
            ui.separator();
            ui.add_space(10.0);

            // Footer buttons
            ui.horizontal(|ui| {
                if ui
                    .add(secondary_button(lang.tr(Text::UpdateDismissCommit), palette))
                    .clicked()
                {
                    *open = false;
                    action = UpdateModalAction::IgnoreThisCommit;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    let safe_url = UpdateChecker::is_safe_repo_url(&remote.html_url);
                    let open_resp = ui.add_enabled(
                        safe_url,
                        primary_button(lang.tr(Text::UpdateOpenGitHub), palette),
                    );
                    if safe_url && open_resp.clicked() {
                        *open = false;
                        action = UpdateModalAction::OpenGitHub;
                    }

                    if ui
                        .add(secondary_button(lang.tr(Text::UpdateRemindLater), palette))
                        .clicked()
                    {
                        *open = false;
                        action = UpdateModalAction::RemindLater;
                    }
                });
            });
        });

    action
}

// ============================================================================
// 6. Close Confirmation Dialog
// ============================================================================

/// Result returned by [`show_close_confirm_modal`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseConfirmAction {
    None,
    SaveAndExit,
    DiscardAndExit,
    Cancel,
}

/// Renders a dimmed-backdrop centered modal whenever the user attempts to exit with
/// unsaved changes in the Schematic editor, Logic editor, or both.
pub fn show_close_confirm_modal(
    ctx: &egui::Context,
    schematic_dirty: bool,
    logic_dirty: bool,
    lang: Language,
    palette: &ThemePalette,
) -> CloseConfirmAction {
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        return CloseConfirmAction::Cancel;
    }

    let mut action = CloseConfirmAction::None;
    paint_modal_backdrop(ctx, "electronics_lab_close_confirm_backdrop", palette);

    let screen = ctx.content_rect();
    let modal_w = (screen.width() - 32.0).clamp(340.0, 450.0);

    egui::Window::new("electronics_lab_close_confirm_modal")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .min_width(modal_w)
        .max_width(modal_w)
        .frame(modal_frame(palette))
        .show(ctx, |ui| {
            // Header with painted vector warning emblem
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                paint_warning_badge(ui, palette);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(lang.tr(Text::CloseConfirmTitle))
                            .color(palette.text_primary)
                            .size(16.5)
                            .strong(),
                    );
                    ui.add_space(3.0);
                    ui.label(
                        RichText::new(lang.tr(Text::CloseConfirmBody))
                            .color(palette.text_secondary)
                            .size(12.5),
                    );
                });
            });

            ui.add_space(12.0);

            // Detail banner identifying which circuit(s) are unsaved
            let detail_key = match (schematic_dirty, logic_dirty) {
                (true, true) => Text::CloseConfirmBothUnsaved,
                (true, false) => Text::CloseConfirmUnsavedSchematic,
                (false, true) => Text::CloseConfirmUnsavedLogic,
                (false, false) => Text::CloseConfirmBody,
            };
            Frame::NONE
                .fill(blend_color(
                    palette.surface_elevated,
                    palette.warning,
                    if palette.is_dark { 0.16 } else { 0.12 },
                ))
                .stroke(Stroke::new(1.0_f32, palette.warning))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new(lang.tr(detail_key))
                            .color(palette.text_primary)
                            .size(12.5)
                            .strong(),
                    );
                });

            ui.add_space(16.0);
            ui.separator();
            ui.add_space(10.0);

            // Three accessible action buttons
            ui.horizontal(|ui| {
                if ui
                    .add(
                        secondary_button(lang.tr(Text::CloseCancelReturn), palette)
                            .min_size(Vec2::new(88.0, 30.0)),
                    )
                    .clicked()
                {
                    action = CloseConfirmAction::Cancel;
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;

                    if ui
                        .add(
                            primary_button(lang.tr(Text::CloseYesSave), palette)
                                .min_size(Vec2::new(112.0, 30.0)),
                        )
                        .clicked()
                    {
                        action = CloseConfirmAction::SaveAndExit;
                    }

                    if ui
                        .add(
                            danger_button(lang.tr(Text::CloseNoDiscard), palette)
                                .min_size(Vec2::new(112.0, 30.0)),
                        )
                        .clicked()
                    {
                        action = CloseConfirmAction::DiscardAndExit;
                    }
                });
            });
        });

    action
}

fn paint_warning_badge(ui: &mut egui::Ui, palette: &ThemePalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::hover());
    let bg = blend_color(
        palette.surface_elevated,
        palette.warning,
        if palette.is_dark { 0.25 } else { 0.18 },
    );
    let painter = ui.painter();
    painter.circle_filled(rect.center(), 16.0, bg);
    painter.circle_stroke(rect.center(), 16.0, Stroke::new(1.2_f32, palette.warning));

    let c = rect.center();
    painter.line_segment(
        [Pos2::new(c.x, c.y - 7.0), Pos2::new(c.x, c.y + 1.5)],
        Stroke::new(2.2_f32, palette.warning),
    );
    painter.circle_filled(Pos2::new(c.x, c.y + 6.0), 1.6, palette.warning);
}

// ============================================================================
// 7. Keyboard Shortcuts Cheat Sheet Modal
// ============================================================================

/// Renders a clean 2-column categorized keyboard shortcuts modal with styled keycap badges.
pub fn show_shortcuts_modal(
    ctx: &egui::Context,
    open: &mut bool,
    lang: Language,
    palette: &ThemePalette,
) {
    if !*open {
        return;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        *open = false;
        return;
    }

    paint_modal_backdrop(ctx, "electronics_lab_shortcuts_backdrop", palette);

    let screen = ctx.content_rect();
    let modal_w = (screen.width() - 32.0).clamp(420.0, 680.0);
    let modal_h = (screen.height() - 40.0).clamp(320.0, 520.0);

    egui::Window::new("electronics_lab_shortcuts_modal")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(modal_w, modal_h))
        .frame(modal_frame(palette))
        .show(ctx, |ui| {
            // Header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(lang.tr(Text::ShortcutsTitle))
                        .color(palette.text_primary)
                        .size(17.5)
                        .strong(),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close_btn = egui::Button::new(
                        RichText::new("×")
                            .color(palette.text_secondary)
                            .size(16.0)
                            .strong(),
                    )
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::splat(26.0));
                    if ui
                        .add(close_btn)
                        .on_hover_text(lang.tr(Text::ShortcutsClose))
                        .clicked()
                    {
                        *open = false;
                    }
                });
            });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);

            let scroll_h = (ui.available_height() - 44.0).max(160.0);
            ScrollArea::vertical()
                .id_salt("shortcuts_modal_scroll")
                .max_height(scroll_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.columns(2, |cols| {
                        render_shortcut_category(
                            &mut cols[0],
                            ShortcutCategory::File,
                            lang,
                            palette,
                        );
                        cols[0].add_space(12.0);
                        render_shortcut_category(
                            &mut cols[0],
                            ShortcutCategory::Edit,
                            lang,
                            palette,
                        );

                        render_shortcut_category(
                            &mut cols[1],
                            ShortcutCategory::Canvas,
                            lang,
                            palette,
                        );
                        cols[1].add_space(12.0);
                        render_shortcut_category(
                            &mut cols[1],
                            ShortcutCategory::Navigation,
                            lang,
                            palette,
                        );
                    });
                });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(8.0);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add(
                        primary_button(lang.tr(Text::ShortcutsClose), palette)
                            .min_size(Vec2::new(96.0, 28.0)),
                    )
                    .clicked()
                {
                    *open = false;
                }
            });
        });
}

fn render_shortcut_category(
    ui: &mut egui::Ui,
    category: ShortcutCategory,
    lang: Language,
    palette: &ThemePalette,
) {
    ui.label(
        RichText::new(lang.tr(category.title()).to_uppercase())
            .color(palette.accent)
            .size(11.5)
            .strong(),
    );
    ui.add_space(4.0);

    Frame::NONE
        .fill(palette.surface_elevated)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let entries: Vec<_> = all_shortcuts()
                .iter()
                .filter(|e| e.category == category)
                .collect();

            for (idx, entry) in entries.iter().enumerate() {
                if idx > 0 {
                    ui.add_space(4.0);
                    let (sep_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 1.0),
                        Sense::hover(),
                    );
                    ui.painter().rect_filled(
                        sep_rect,
                        CornerRadius::ZERO,
                        blend_color(palette.surface_elevated, palette.border, 0.65),
                    );
                    ui.add_space(4.0);
                }

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(lang.tr(entry.label))
                            .color(palette.text_primary)
                            .size(12.0),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        // Render alternatives ("Ctrl+Y / Ctrl+Shift+Z") as crisp separate keycaps.
                        let parts: Vec<&str> = entry.keys.split(" / ").collect();
                        for (p_idx, part) in parts.iter().rev().enumerate() {
                            if p_idx > 0 {
                                ui.label(
                                    RichText::new("/")
                                        .color(palette.text_muted)
                                        .size(10.5),
                                );
                            }
                            paint_keycap(ui, part, palette);
                        }
                    });
                });
            }
        });
}

fn paint_keycap(ui: &mut egui::Ui, key_text: &str, palette: &ThemePalette) {
    Frame::NONE
        .fill(palette.canvas_bg)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(
                RichText::new(key_text)
                    .color(palette.text_primary)
                    .monospace()
                    .size(11.0)
                    .strong(),
            );
        });
}

// ============================================================================
// 8. Shared Theme Swatch & Picker Menu Helper
// ============================================================================

/// Paints a compact two-tone color swatch (`canvas_bg` + `accent` bar + `border`)
/// representing any built-in VS Code [`ThemeId`].
pub fn paint_theme_swatch(ui: &mut egui::Ui, theme: ThemeId, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let tp = theme.palette();
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), tp.canvas_bg);

    let bar_w = (size.x * 0.36).clamp(4.0, 8.0);
    let accent_rect = Rect::from_min_max(rect.min, Pos2::new(rect.left() + bar_w, rect.bottom()));
    painter.rect_filled(accent_rect, CornerRadius::same(2), tp.accent);
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0_f32, tp.border),
        StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updater::RemoteCommit;

    #[test]
    fn detect_resize_edge_identifies_all_corners_edges_and_interior() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0));

        assert_eq!(
            detect_resize_edge(rect, Pos2::new(2.0, 2.0)),
            Some(ResizeDirection::NorthWest)
        );
        assert_eq!(
            detect_resize_edge(rect, Pos2::new(998.0, 2.0)),
            Some(ResizeDirection::NorthEast)
        );
        assert_eq!(
            detect_resize_edge(rect, Pos2::new(2.0, 698.0)),
            Some(ResizeDirection::SouthWest)
        );
        assert_eq!(
            detect_resize_edge(rect, Pos2::new(998.0, 698.0)),
            Some(ResizeDirection::SouthEast)
        );
        assert_eq!(
            detect_resize_edge(rect, Pos2::new(500.0, 2.0)),
            Some(ResizeDirection::North)
        );
        assert_eq!(
            detect_resize_edge(rect, Pos2::new(500.0, 698.0)),
            Some(ResizeDirection::South)
        );
        assert_eq!(
            detect_resize_edge(rect, Pos2::new(2.0, 350.0)),
            Some(ResizeDirection::West)
        );
        assert_eq!(
            detect_resize_edge(rect, Pos2::new(998.0, 350.0)),
            Some(ResizeDirection::East)
        );
        assert_eq!(detect_resize_edge(rect, Pos2::new(500.0, 350.0)), None);
        assert_eq!(detect_resize_edge(rect, Pos2::new(-5.0, 10.0)), None);
    }

    #[test]
    fn title_bar_renders_cleanly_for_main_menu_and_schematic_with_menus() {
        for theme in [ThemeId::DarkModern, ThemeId::LightModern] {
            let palette = theme.palette();
            let ctx = egui::Context::default();
            theme.apply_to_context(&ctx);

            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
                ..Default::default()
            };

            // MainMenu must NOT invoke render_menus closure
            let mut menu_called_on_main = false;
            let _ = ctx.run(raw.clone(), |c| {
                let action = show_title_bar(
                    c,
                    &TitleBarProps {
                        active_view: ChromeView::MainMenu,
                        document_name: "ignored.json",
                        has_unsaved_changes: true,
                        lang: Language::Es,
                        palette: &palette,
                        app_logo: None,
                        update_available: false,
                        update_short_sha: None,
                    },
                    |_ui| {
                        menu_called_on_main = true;
                    },
                );
                assert_eq!(action, TitleBarAction::None);
            });
            assert!(
                !menu_called_on_main,
                "MainMenu title bar must not render editor menus"
            );

            // Schematic MUST invoke render_menus closure on the left
            let mut menu_called_on_schematic = false;
            let _ = ctx.run(raw, |c| {
                let action = show_title_bar(
                    c,
                    &TitleBarProps {
                        active_view: ChromeView::Schematic,
                        document_name: "amplifier.json",
                        has_unsaved_changes: true,
                        lang: Language::Es,
                        palette: &palette,
                        app_logo: None,
                        update_available: true,
                        update_short_sha: Some("0123456"),
                    },
                    |ui| {
                        menu_called_on_schematic = true;
                        ui.menu_button(Language::Es.tr(Text::MenuFile), |_| {});
                        ui.menu_button(Language::Es.tr(Text::MenuEdit), |_| {});
                    },
                );
                assert_eq!(action, TitleBarAction::None);
            });
            assert!(
                menu_called_on_schematic,
                "Schematic title bar must render integrated menus"
            );
        }
    }

    #[test]
    fn vertical_setup_wizard_steps_render_across_dark_and_light_themes() {
        for theme in [
            ThemeId::DarkModern,
            ThemeId::LightModern,
            ThemeId::HighContrastDark,
            ThemeId::HighContrastLight,
        ] {
            let palette = theme.palette();
            let ctx = egui::Context::default();
            theme.apply_to_context(&ctx);

            for step in 0..=2u8 {
                let mut wizard = SetupWizardState::from_preferences(
                    true,
                    if step == 1 {
                        Language::En
                    } else {
                        Language::Es
                    },
                    theme,
                    None,
                    step,
                    true,
                );
                wizard.step = step;

                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(880.0, 660.0))),
                    ..Default::default()
                };

                let _ = ctx.run(raw, |c| {
                    let tb = show_title_bar(
                        c,
                        &TitleBarProps {
                            active_view: ChromeView::MainMenu,
                            document_name: "",
                            has_unsaved_changes: false,
                            lang: wizard.language,
                            palette: &palette,
                            app_logo: None,
                            update_available: false,
                            update_short_sha: None,
                        },
                        |_| {},
                    );
                    assert_eq!(tb, TitleBarAction::None);

                    let wiz_action = show_setup_wizard(c, &mut wizard, &palette, None);
                    assert_eq!(wiz_action, SetupWizardAction::None);
                });
            }
        }
    }

    #[test]
    fn settings_about_vector_icons_and_modals_render_cleanly_in_headless_egui() {
        let remote = RemoteCommit {
            sha: "0123456789abcdef0123456789abcdef01234567".to_string(),
            short_sha: "0123456".to_string(),
            message: "Improve circuit solver precision".to_string(),
            author: "RustyGalaxy734".to_string(),
            date: "2026-04-12T10:00:00Z".to_string(),
            html_url: "https://github.com/RustyGalaxy734/Electronics-Lab/commit/0123456789abcdef0123456789abcdef01234567".to_string(),
        };
        let status = UpdateStatus::UpdateAvailable {
            local_sha: "abcdef0123456789".to_string(),
            remote,
        };

        for theme in [
            ThemeId::DarkModern,
            ThemeId::LightModern,
            ThemeId::HighContrastDark,
            ThemeId::HighContrastLight,
        ] {
            let palette = theme.palette();
            let ctx = egui::Context::default();
            theme.apply_to_context(&ctx);

            let mut settings_open = true;
            let mut about_open = true;
            let mut update_modal_open = true;
            let mut shortcuts_open = true;
            let mut grid_style = 0u8;
            let mut auto_updates = true;

            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
                ..Default::default()
            };

            let _ = ctx.run(raw, |c| {
                handle_window_resize_edges(c);

                let banner_action =
                    show_update_banner(c, &status, None, Language::Es, &palette);
                assert_eq!(banner_action, UpdateBannerAction::None);

                egui::CentralPanel::default().show(c, |ui| {
                    // paint_app_logo with None must not allocate any width
                    let before_x = ui.cursor().left();
                    paint_app_logo(ui, None, 48.0, &palette);
                    assert_eq!(ui.cursor().left(), before_x);

                    // Vector icon painters & icon_action_button
                    let gear_resp = icon_action_button(
                        ui,
                        Language::Es.tr(Text::Settings),
                        ChromeIcon::Gear,
                        &palette,
                        110.0,
                    );
                    assert!(!gear_resp.clicked());
                    let info_resp = icon_action_button(
                        ui,
                        Language::En.tr(Text::About),
                        ChromeIcon::Info,
                        &palette,
                        110.0,
                    );
                    assert!(!info_resp.clicked());

                    let (icon_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
                    paint_gear_icon(ui.painter(), icon_rect.center(), 9.0, palette.accent);
                    paint_info_icon(ui.painter(), icon_rect.center(), 9.0, palette.text_primary);
                });

                let settings_action = show_settings_modal(
                    c,
                    &mut settings_open,
                    Language::Es,
                    theme,
                    &palette,
                    None,
                    &mut grid_style,
                    &mut auto_updates,
                    &status,
                );
                assert_eq!(settings_action, SettingsModalAction::None);

                let repo_clicked =
                    show_about_modal(c, &mut about_open, Language::Es, &palette, None);
                assert!(!repo_clicked);

                let modal_action = show_update_modal(
                    c,
                    &mut update_modal_open,
                    &status,
                    Language::En,
                    &palette,
                );
                assert_eq!(modal_action, UpdateModalAction::None);

                let close_action =
                    show_close_confirm_modal(c, true, true, Language::Es, &palette);
                assert_eq!(close_action, CloseConfirmAction::None);

                show_shortcuts_modal(c, &mut shortcuts_open, Language::En, &palette);
            });
        }
    }

    #[test]
    fn close_confirm_escape_returns_cancel() {
        let ctx = egui::Context::default();
        let palette = ThemeId::DarkModern.palette();
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: Some(egui::Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let mut action = CloseConfirmAction::None;
        let _ = ctx.run(raw, |c| {
            action = show_close_confirm_modal(c, true, false, Language::Es, &palette);
        });
        assert_eq!(action, CloseConfirmAction::Cancel);
    }

    #[test]
    fn dismissed_update_banner_stays_hidden() {
        let ctx = egui::Context::default();
        let palette = ThemeId::LightModern.palette();
        let sha = "0123456789abcdef0123456789abcdef01234567";
        let status = UpdateStatus::UpdateAvailable {
            local_sha: "aaaaaaa".to_string(),
            remote: RemoteCommit {
                sha: sha.to_string(),
                short_sha: "0123456".to_string(),
                message: "Fix".to_string(),
                author: "dev".to_string(),
                date: "2026-04-12".to_string(),
                html_url: format!("https://github.com/RustyGalaxy734/Electronics-Lab/commit/{sha}"),
            },
        };
        let mut action = UpdateBannerAction::ViewDetails;
        let _ = ctx.run(egui::RawInput::default(), |c| {
            action = show_update_banner(c, &status, Some(sha), Language::En, &palette);
        });
        assert_eq!(action, UpdateBannerAction::None);
    }
}
