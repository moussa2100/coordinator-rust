//! Fleet's look: Prism's "Obsidian" dark theme (app/src/design/tokens.css, dark theme, prism accent),
//! written as Rune colours, type styles, radii and small shared pieces.

use rune::{col, el, text, Color, El, Family, Icon, TextStyle};

/// Phosphor icons (regular weight), drawn as SVG by Rune. Phosphor is MIT licensed: see assets/Phosphor-LICENSE.txt.
pub mod icon {
    use super::Icon;

    pub static REFRESH: &Icon = &Icon {
        name: "phosphor-arrowclockwise",
        view: 256.0,
        body: r#"<path d="M240,56v48a8,8,0,0,1-8,8H184a8,8,0,0,1,0-16H211.4L184.81,71.64l-.25-.24a80,80,0,1,0-1.67,114.78,8,8,0,0,1,11,11.63A95.44,95.44,0,0,1,128,224h-1.32A96,96,0,1,1,195.75,60L224,85.8V56a8,8,0,1,1,16,0Z" fill="currentColor"/>"#,
    };

    pub static PLUS: &Icon = &Icon {
        name: "phosphor-plus",
        view: 256.0,
        body: r#"<path d="M224,128a8,8,0,0,1-8,8H136v80a8,8,0,0,1-16,0V136H40a8,8,0,0,1,0-16h80V40a8,8,0,0,1,16,0v80h80A8,8,0,0,1,224,128Z" fill="currentColor"/>"#,
    };

    pub static CLOSE: &Icon = &Icon {
        name: "phosphor-x",
        view: 256.0,
        body: r#"<path d="M205.66,194.34a8,8,0,0,1-11.32,11.32L128,139.31,61.66,205.66a8,8,0,0,1-11.32-11.32L116.69,128,50.34,61.66A8,8,0,0,1,61.66,50.34L128,116.69l66.34-66.35a8,8,0,0,1,11.32,11.32L139.31,128Z" fill="currentColor"/>"#,
    };

    pub static MOVE_LEFT: &Icon = &Icon {
        name: "phosphor-arrowleft",
        view: 256.0,
        body: r#"<path d="M224,128a8,8,0,0,1-8,8H59.31l58.35,58.34a8,8,0,0,1-11.32,11.32l-72-72a8,8,0,0,1,0-11.32l72-72a8,8,0,0,1,11.32,11.32L59.31,120H216A8,8,0,0,1,224,128Z" fill="currentColor"/>"#,
    };

    pub static MOVE_RIGHT: &Icon = &Icon {
        name: "phosphor-arrowright",
        view: 256.0,
        body: r#"<path d="M221.66,133.66l-72,72a8,8,0,0,1-11.32-11.32L196.69,136H40a8,8,0,0,1,0-16H196.69L138.34,61.66a8,8,0,0,1,11.32-11.32l72,72A8,8,0,0,1,221.66,133.66Z" fill="currentColor"/>"#,
    };

    pub static PLANNED: &Icon = &Icon {
        name: "phosphor-calendarblank",
        view: 256.0,
        body: r#"<path d="M208,32H184V24a8,8,0,0,0-16,0v8H88V24a8,8,0,0,0-16,0v8H48A16,16,0,0,0,32,48V208a16,16,0,0,0,16,16H208a16,16,0,0,0,16-16V48A16,16,0,0,0,208,32ZM72,48v8a8,8,0,0,0,16,0V48h80v8a8,8,0,0,0,16,0V48h24V80H48V48ZM208,208H48V96H208V208Z" fill="currentColor"/>"#,
    };

    pub static TODO: &Icon = &Icon {
        name: "phosphor-circle",
        view: 256.0,
        body: r#"<path d="M128,24A104,104,0,1,0,232,128,104.11,104.11,0,0,0,128,24Zm0,192a88,88,0,1,1,88-88A88.1,88.1,0,0,1,128,216Z" fill="currentColor"/>"#,
    };

    pub static IN_PROGRESS: &Icon = &Icon {
        name: "phosphor-circlehalf",
        view: 256.0,
        body: r#"<path d="M128,24A104,104,0,1,0,232,128,104.11,104.11,0,0,0,128,24Zm8,16.37a86.4,86.4,0,0,1,16,3V212.67a86.4,86.4,0,0,1-16,3Zm32,9.26a87.81,87.81,0,0,1,16,10.54V195.83a87.81,87.81,0,0,1-16,10.54ZM40,128a88.11,88.11,0,0,1,80-87.63V215.63A88.11,88.11,0,0,1,40,128Zm160,50.54V77.46a87.82,87.82,0,0,1,0,101.08Z" fill="currentColor"/>"#,
    };

    pub static CANCELED: &Icon = &Icon {
        name: "phosphor-xcircle",
        view: 256.0,
        body: r#"<path d="M165.66,101.66,139.31,128l26.35,26.34a8,8,0,0,1-11.32,11.32L128,139.31l-26.34,26.35a8,8,0,0,1-11.32-11.32L116.69,128,90.34,101.66a8,8,0,0,1,11.32-11.32L128,116.69l26.34-26.35a8,8,0,0,1,11.32,11.32ZM232,128A104,104,0,1,1,128,24,104.11,104.11,0,0,1,232,128Zm-16,0a88,88,0,1,0-88,88A88.1,88.1,0,0,0,216,128Z" fill="currentColor"/>"#,
    };

    pub static DONE: &Icon = &Icon {
        name: "phosphor-checkcircle",
        view: 256.0,
        body: r#"<path d="M173.66,98.34a8,8,0,0,1,0,11.32l-56,56a8,8,0,0,1-11.32,0l-24-24a8,8,0,0,1,11.32-11.32L112,148.69l50.34-50.35A8,8,0,0,1,173.66,98.34ZM232,128A104,104,0,1,1,128,24,104.11,104.11,0,0,1,232,128Zm-16,0a88,88,0,1,0-88,88A88.1,88.1,0,0,0,216,128Z" fill="currentColor"/>"#,
    };

    pub static TERMINAL: &Icon = &Icon {
        name: "phosphor-terminalwindow",
        view: 256.0,
        body: r#"<path d="M128,128a8,8,0,0,1-3,6.25l-40,32a8,8,0,1,1-10-12.5L107.19,128,75,102.25a8,8,0,1,1,10-12.5l40,32A8,8,0,0,1,128,128Zm48,24H136a8,8,0,0,0,0,16h40a8,8,0,0,0,0-16Zm56-96V200a16,16,0,0,1-16,16H40a16,16,0,0,1-16-16V56A16,16,0,0,1,40,40H216A16,16,0,0,1,232,56ZM216,200V56H40V200H216Z" fill="currentColor"/>"#,
    };

    pub static KANBAN: &Icon = &Icon {
        name: "phosphor-kanban",
        view: 256.0,
        body: r#"<path d="M216,48H40a8,8,0,0,0-8,8V208a16,16,0,0,0,16,16H88a16,16,0,0,0,16-16V160h48v16a16,16,0,0,0,16,16h40a16,16,0,0,0,16-16V56A8,8,0,0,0,216,48ZM88,208H48V128H88Zm0-96H48V64H88Zm64,32H104V64h48Zm56,32H168V128h40Zm0-64H168V64h40Z" fill="currentColor"/>"#,
    };

    pub static FOLDER: &Icon = &Icon {
        name: "phosphor-foldersimple",
        view: 256.0,
        body: r#"<path d="M216,72H130.67L102.93,51.2a16.12,16.12,0,0,0-9.6-3.2H40A16,16,0,0,0,24,64V200a16,16,0,0,0,16,16H216.89A15.13,15.13,0,0,0,232,200.89V88A16,16,0,0,0,216,72Zm0,128H40V64H93.33L123.2,86.4A8,8,0,0,0,128,88h88Z" fill="currentColor"/>"#,
    };

    pub static SIDEBAR: &Icon = &Icon {
        name: "phosphor-sidebarsimple",
        view: 256.0,
        body: r#"<path d="M216,40H40A16,16,0,0,0,24,56V200a16,16,0,0,0,16,16H216a16,16,0,0,0,16-16V56A16,16,0,0,0,216,40ZM40,56H80V200H40ZM216,200H96V56H216V200Z" fill="currentColor"/>"#,
    };

    pub static CARET_DOWN: &Icon = &Icon {
        name: "phosphor-caretdown",
        view: 256.0,
        body: r#"<path d="M213.66,101.66l-80,80a8,8,0,0,1-11.32,0l-80-80A8,8,0,0,1,53.66,90.34L128,164.69l74.34-74.35a8,8,0,0,1,11.32,11.32Z" fill="currentColor"/>"#,
    };

    pub static SEARCH: &Icon = &Icon {
        name: "phosphor-magnifyingglass",
        view: 256.0,
        body: r#"<path d="M229.66,218.34l-50.07-50.06a88.11,88.11,0,1,0-11.31,11.31l50.06,50.07a8,8,0,0,0,11.32-11.32ZM40,112a72,72,0,1,1,72,72A72.08,72.08,0,0,1,40,112Z" fill="currentColor"/>"#,
    };
}

/// Corner radii, in points.
pub const RADIUS_SM: f32 = 6.0;
pub const RADIUS_MD: f32 = 8.0;
pub const RADIUS_LG: f32 = 12.0;
pub const RADIUS_XL: f32 = 16.0;

/// Layout metrics, in points.
/// Sidebar width when the app opens. The drag handle keeps it between the min and max.
pub const SIDEBAR_W: f32 = 300.0;
pub const SIDEBAR_MIN_W: f32 = 200.0;
pub const SIDEBAR_MAX_W: f32 = 460.0;
/// Sidebar width when it is collapsed to its icon rail.
pub const SIDEBAR_RAIL_W: f32 = 56.0;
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

/// A Phosphor icon, sized in points and tinted with `color`.
pub fn icon(glyph: &'static Icon, size: f32, color: Color) -> El {
    rune::icon(glyph, size).color(color)
}

/// A solid accent button with a label, for the main action of a view. Add `on_press` at the call site.
pub fn primary(p: &Palette, label: impl Into<String>) -> El {
    let label: String = label.into();
    el().role("button").focusable(true).h(CONTROL_H).px(12.0).radius(RADIUS_MD).center_y()
        .fill(p.accent_solid)
        .hover_fill(p.accent_solid.alpha(0.85))
        .child(text(label).font(BODY_STRONG).color(Color::WHITE))
}

/// A square accent button with one icon, for a main action. `label` is the tooltip.
pub fn primary_icon(p: &Palette, glyph: &'static Icon, label: &str) -> El {
    el().role("button").focusable(true).size(CONTROL_H, CONTROL_H).radius(RADIUS_MD).center()
        .fill(p.accent_solid)
        .hover_fill(p.accent_solid.alpha(0.85))
        .help(label.to_owned())
        .child(icon(glyph, 16.0, Color::WHITE))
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
pub fn icon_button(p: &Palette, glyph: &'static Icon) -> El {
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
