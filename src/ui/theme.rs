//! Fleet's look: Prism's "Obsidian" dark theme (app/src/design/tokens.css, dark theme, prism accent),
//! written as Rune colours, type styles, radii and small shared pieces.

use rune::{col, el, text, Color, El, Family, TextStyle};

/// Phosphor icon font, built into the exe. Each icon is one private-use glyph.
pub const ICON_FONT: &[u8] = include_bytes!("../../assets/Phosphor.ttf");
/// The name the icon font is registered under, used by `icon`.
pub const ICON_FAMILY: &str = "Phosphor";

/// Phosphor icon glyphs in use.
pub mod icon {
    pub const REFRESH: &str = "\u{E094}";
    pub const PLUS: &str = "\u{E3D4}";
    pub const CLOSE: &str = "\u{E4F6}";
    pub const CLEAR: &str = "\u{E26C}";
    pub const MOVE_LEFT: &str = "\u{E138}";
    pub const MOVE_RIGHT: &str = "\u{E13A}";
    pub const PLANNED: &str = "\u{E602}";
    pub const TODO: &str = "\u{E18A}";
    pub const IN_PROGRESS: &str = "\u{E2B8}";
    pub const CANCELED: &str = "\u{E3DE}";
    pub const DONE: &str = "\u{E184}";
}

/// Corner radii, in points.
pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;
pub const RADIUS_XL: f32 = 16.0;

/// Layout metrics, in points.
pub const SIDEBAR_W: f32 = 236.0;
pub const GUTTER: f32 = 8.0;
pub const TOOLBAR_H: f32 = 52.0;
pub const STATUSBAR_H: f32 = 30.0;
pub const CONTROL_H: f32 = 30.0;
pub const NAV_H: f32 = 32.0;

/// Type scale. Prism's UI is dense: 13 px is the default text size.
pub const LABEL: TextStyle = TextStyle::new(12.0, 500.0);
pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
pub const BODY_STRONG: TextStyle = TextStyle::new(13.0, 600.0);
pub const CAPTION: TextStyle = TextStyle { tracking: 0.66, ..TextStyle::new(11.0, 600.0) };
pub const TITLE: TextStyle = TextStyle::new(20.0, 600.0);
pub const MONO: TextStyle = TextStyle { family: Family::SystemMono, ..TextStyle::new(13.0, 400.0) };

/// The palette. Rune colours cannot be `const`, so the view builds one with `dark()`.
pub struct Palette {
    /// The window background behind the floating panels.
    pub canvas: Color,
    /// The floating sidebar.
    pub sidebar: Color,
    /// The content sheet that holds the board, terminal and session header.
    pub base: Color,
    /// Cards and raised panels.
    pub raised: Color,
    /// Menus and dialogs.
    pub overlay: Color,
    /// Columns and wells inside the content sheet.
    pub sunken: Color,
    pub text: Color,
    pub text_secondary: Color,
    pub text_tertiary: Color,
    pub border: Color,
    pub border_subtle: Color,
    pub control: Color,
    pub control_hover: Color,
    pub input: Color,
    pub scrim: Color,
    /// Accent for text and icons on the dark surfaces.
    pub accent: Color,
    /// Accent for filled buttons.
    pub accent_solid: Color,
    pub accent_soft: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
}

/// Prism's dark "Obsidian" palette with the default violet accent.
pub fn dark() -> Palette {
    let accent = Color::srgb(0x8e8cff);
    Palette {
        canvas: Color::srgb(0x07080b),
        sidebar: Color::srgb(0x0f1015),
        base: Color::srgb(0x0d0e13),
        raised: Color::srgb(0x14151c),
        overlay: Color::srgb(0x1a1b23),
        sunken: Color::srgb(0x090a0e),
        text: Color::srgb(0xeceef4),
        text_secondary: Color::srgb(0xa3a7b5),
        text_tertiary: Color::srgb(0x888da1),
        border: Color::WHITE.alpha(0.10),
        border_subtle: Color::WHITE.alpha(0.06),
        control: Color::WHITE.alpha(0.06),
        control_hover: Color::WHITE.alpha(0.09),
        input: Color::BLACK.alpha(0.28),
        scrim: Color::srgb(0x030408).alpha(0.55),
        accent,
        accent_solid: Color::srgb(0x6461f2),
        accent_soft: accent.alpha(0.14),
        success: Color::srgb(0x3dd68c),
        warning: Color::srgb(0xf5b544),
        danger: Color::srgb(0xff6b6b),
    }
}

/// Chip colours for tags, from Prism's spectrum. A tag's colour comes from its name, so it is stable.
const TAG_SPECTRUM: [u32; 8] = [0x8b7bff, 0x6a8cff, 0x46a8ff, 0x2fcbe6, 0x2ed3a9, 0x7ad66a, 0xf2c14e, 0xff7f8f];

/// The colour for a tag name. Case is ignored, so "Backend" and "backend" match.
pub fn tag_color(name: &str) -> Color {
    let hash = name
        .to_lowercase()
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    Color::srgb(TAG_SPECTRUM[hash as usize % TAG_SPECTRUM.len()])
}

/// A Phosphor icon, sized in points.
pub fn icon(glyph: &str, size: f32, color: Color) -> El {
    let style = TextStyle {
        family: Family::Named(ICON_FAMILY),
        ..TextStyle::new(size, 400.0)
    };
    text(glyph).font(style).color(color)
}

/// A solid accent button with a label, for the main action of a view. Add `on_press` at the call site.
pub fn primary(p: &Palette, label: impl Into<String>) -> El {
    let label: String = label.into();
    el().role("button").focusable(true).h(CONTROL_H).px(12.0).radius(RADIUS_MD).center_y()
        .fill(p.accent_solid)
        .hover_fill(p.accent_solid.alpha(0.85))
        .child(text(label).font(BODY_STRONG).color(Color::WHITE))
}

/// A quiet button: a control-tinted fill with a hairline border.
pub fn ghost(p: &Palette, label: impl Into<String>) -> El {
    let label: String = label.into();
    el().role("button").focusable(true).h(CONTROL_H).px(12.0).radius(RADIUS_MD).center_y()
        .fill(p.control).hover_fill(p.control_hover).border(1.0, p.border_subtle)
        .child(text(label).font(BODY).color(p.text))
}

/// A danger-coloured text button, for destructive actions such as delete and remove.
pub fn danger_text(p: &Palette, label: impl Into<String>) -> El {
    let label: String = label.into();
    el().role("button").focusable(true).h(CONTROL_H).px(10.0).radius(RADIUS_MD).center_y()
        .child(text(label).font(BODY).color(p.danger))
}

/// A square icon-only button.
pub fn icon_button(p: &Palette, glyph: &str) -> El {
    el().role("button").focusable(true).size(28.0, 28.0).radius(RADIUS_MD).center()
        .hover_fill(p.control_hover)
        .child(icon(glyph, 16.0, p.text_secondary))
}

/// A small pill that toggles: accent when active, control-tinted otherwise.
pub fn chip(p: &Palette, label: impl Into<String>, active: bool) -> El {
    let label: String = label.into();
    el().role("button").focusable(true).h(26.0).px(10.0).radius(RADIUS_SM).center_y()
        .fill(if active { p.accent_soft } else { p.control })
        .border(1.0, if active { p.accent.alpha(0.35) } else { p.border_subtle })
        .child(text(label).font(LABEL).color(if active { p.accent } else { p.text_secondary }))
}

/// A panel for one item: a task, a session, a project.
pub fn card(p: &Palette) -> El {
    col().w_full().radius(RADIUS_LG).fill(p.raised).border(1.0, p.border_subtle).padding(12.0).gap(6.0)
}

/// An uppercase section caption, such as AGENT or TASK.
pub fn caption(p: &Palette, label: &str) -> El {
    text(label.to_uppercase()).font(CAPTION).color(p.text_tertiary)
}

/// Secondary text: folders, ages and counts.
pub fn detail(p: &Palette, label: impl Into<String>) -> El {
    let label: String = label.into();
    text(label).font(LABEL).color(p.text_secondary)
}

/// A round status dot.
pub fn dot(color: Color) -> El {
    el().size(8.0, 8.0).radius(4.0).fill(color)
}

/// A one-line input well. The caller sets its width: `w_full()` in a column, `grow(1.0)` in a row.
pub fn input_line(p: &Palette, field: El) -> El {
    el().min_w(0.0).h(CONTROL_H).px(10.0).radius(RADIUS_MD).fill(p.input)
        .border(1.0, p.border_subtle).center_y()
        .child(field)
}

/// A multi-line input well, which grows with its text.
pub fn input_area(p: &Palette, field: El) -> El {
    el().w_full().min_w(0.0).px(10.0).py(8.0).radius(RADIUS_MD).fill(p.input)
        .border(1.0, p.border_subtle)
        .child(field)
}
