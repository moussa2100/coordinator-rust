//! Colors, spacing, type and shared widget helpers. A dark slate theme: `apply` runs once at
//! startup and sets the egui style that every panel uses.

use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, Stroke, TextStyle};

/// Background behind the panels and the central area.
pub const BG_WINDOW: Color32 = Color32::from_rgb(24, 27, 34);
/// Side and toolbar panels.
pub const BG_PANEL: Color32 = Color32::from_rgb(17, 19, 24);
/// Terminal background. Close to the panel tone so the agent view sits in the layout.
pub const BG_TERMINAL: Color32 = Color32::from_rgb(16, 18, 23);
/// Cards, tabs and buttons at rest.
pub const BG_CARD: Color32 = Color32::from_rgb(31, 35, 44);
/// Hovered controls.
pub const BG_HOVER: Color32 = Color32::from_rgb(41, 46, 58);
/// Pressed or active tabs and controls.
pub const BG_ACTIVE: Color32 = Color32::from_rgb(52, 60, 78);
/// Hairline borders.
pub const BORDER: Color32 = Color32::from_rgb(45, 51, 63);
pub const TEXT: Color32 = Color32::from_rgb(226, 229, 235);
pub const TEXT_WEAK: Color32 = Color32::from_rgb(134, 143, 160);
pub const ACCENT: Color32 = Color32::from_rgb(88, 139, 240);
pub const SUCCESS: Color32 = Color32::from_rgb(70, 184, 105);
pub const DANGER: Color32 = Color32::from_rgb(241, 92, 92);
/// Waiting for the user: a warning amber.
pub const WARNING: Color32 = Color32::from_rgb(222, 165, 60);

/// Width of borders and outlines, in points.
const HAIRLINE: f32 = 1.0;

/// Corner radius for buttons, fields and tabs.
const RADIUS: u8 = 6;

/// Phosphor icon glyphs (MIT, see assets/Phosphor-LICENSE.txt). Each is one private-use character.
pub mod icon {
    pub const PROJECTS: &str = "\u{E25A}";
    pub const TASKS: &str = "\u{EB54}";
    pub const REFRESH: &str = "\u{E094}";
    pub const PLUS: &str = "\u{E3D4}";
    pub const CLOSE: &str = "\u{E4F6}";
    pub const RENAME: &str = "\u{E3B4}";
    pub const OPEN: &str = "\u{E5DE}";
    pub const MOVE_LEFT: &str = "\u{E138}";
    pub const MOVE_RIGHT: &str = "\u{E13A}";
    pub const DELETE: &str = "\u{E4A6}";
    pub const SAVE: &str = "\u{E248}";
    pub const COPY: &str = "\u{E1CA}";
    pub const ATTACH: &str = "\u{E39A}";
    pub const UNLINK: &str = "\u{E2E4}";
    pub const NEW_SESSION: &str = "\u{EAE8}";
    pub const RESTART: &str = "\u{E038}";
    pub const DETAILS: &str = "\u{E34C}";
    pub const BROWSE: &str = "\u{E256}";
    pub const CLEAR: &str = "\u{E26C}";
    pub const PLANNED: &str = "\u{E602}";
    pub const TODO: &str = "\u{E18A}";
    pub const IN_PROGRESS: &str = "\u{E2B8}";
    pub const CANCELED: &str = "\u{E3DE}";
    pub const DONE: &str = "\u{E184}";
}

/// Phosphor Regular, built into the exe so the icons show on any machine.
const PHOSPHOR_FONT: &[u8] = include_bytes!("../../assets/Phosphor.ttf");

/// Sets the egui style and icon font for the whole app. Call once, when the window is created.
pub fn apply(ctx: &egui::Context) {
    // Icons are private-use characters the default text font lacks, so they fall back to Phosphor.
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("phosphor".into(), egui::FontData::from_static(PHOSPHOR_FONT).into());
    if let Some(families) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        families.push("phosphor".into());
    }
    ctx.set_fonts(fonts);

    let mut visuals = egui::Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = BG_PANEL;
    visuals.window_fill = BG_WINDOW;
    visuals.window_stroke = Stroke::new(HAIRLINE, BORDER);
    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.menu_corner_radius = CornerRadius::same(8);
    visuals.extreme_bg_color = Color32::from_rgb(12, 14, 18);
    visuals.hyperlink_color = ACCENT;
    visuals.error_fg_color = DANGER;
    visuals.warn_fg_color = WARNING;
    visuals.selection.bg_fill = Color32::from_rgb(45, 75, 130);
    visuals.selection.stroke = Stroke::new(HAIRLINE, ACCENT);

    let quiet = &mut visuals.widgets.noninteractive;
    quiet.bg_fill = BG_PANEL;
    quiet.weak_bg_fill = BG_PANEL;
    quiet.bg_stroke = Stroke::new(HAIRLINE, BORDER);
    quiet.fg_stroke = Stroke::new(HAIRLINE, TEXT);
    quiet.corner_radius = CornerRadius::same(RADIUS);
    style_widget(&mut visuals.widgets.inactive, BG_CARD, BORDER);
    style_widget(&mut visuals.widgets.hovered, BG_HOVER, ACCENT);
    style_widget(&mut visuals.widgets.active, BG_ACTIVE, ACCENT);
    style_widget(&mut visuals.widgets.open, BG_CARD, BORDER);

    ctx.style_mut(|style| {
        style.visuals = visuals;
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(10.0, 5.0);
        style.spacing.interact_size.y = 26.0;
        style.spacing.window_margin = Margin::same(12);
        style.spacing.menu_margin = Margin::same(8);
        style.text_styles = [
            (TextStyle::Heading, FontId::proportional(20.0)),
            (TextStyle::Body, FontId::proportional(14.0)),
            (TextStyle::Button, FontId::proportional(14.0)),
            (TextStyle::Small, FontId::proportional(12.0)),
            (TextStyle::Monospace, FontId::monospace(13.0)),
        ]
        .into();
    });
}

/// Fill, outline and text for one interactive state.
fn style_widget(w: &mut egui::style::WidgetVisuals, fill: Color32, outline: Color32) {
    w.bg_fill = fill;
    w.weak_bg_fill = fill;
    w.bg_stroke = Stroke::new(HAIRLINE, outline);
    w.fg_stroke = Stroke::new(HAIRLINE, TEXT);
    w.corner_radius = CornerRadius::same(RADIUS);
}

/// The main action of a panel: accent fill, white text.
pub fn primary_button(label: impl Into<String>) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(label).color(Color32::WHITE)).fill(ACCENT)
}

/// A bordered box around one item: a task, a session, a project.
pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(HAIRLINE, BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(10))
        .show(ui, add)
        .inner
}

/// Chip colors for tags. A tag's color comes from its name, so it stays the same between runs.
const TAG_COLORS: [Color32; 6] = [
    Color32::from_rgb(88, 139, 240),
    Color32::from_rgb(70, 184, 105),
    Color32::from_rgb(222, 165, 60),
    Color32::from_rgb(170, 120, 230),
    Color32::from_rgb(230, 110, 160),
    Color32::from_rgb(60, 185, 190),
];

/// The chip color for a tag name. Case is ignored, so "Backend" and "backend" match.
pub fn tag_color(name: &str) -> Color32 {
    let hash = name
        .to_lowercase()
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    TAG_COLORS[hash as usize % TAG_COLORS.len()]
}

/// A small colored label for one tag.
pub fn tag_chip(ui: &mut egui::Ui, tag: &str) {
    let color = tag_color(tag);
    egui::Frame::new()
        .fill(color.gamma_multiply(0.22))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(tag).small().color(color));
        });
}

/// Secondary text such as folders, ages and counts.
pub fn detail(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text).small().color(TEXT_WEAK)
}
