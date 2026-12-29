use crate::app::{Action, AgentApp};
use crate::db::Status;
use crate::ui::press;
use crate::ui::theme::{self, Palette, BODY, CONTROL_H, LABEL, RADIUS_MD, RADIUS_XL, TITLE};
use rune::{col, el, row, text, text_input, El, Key, KeyEvent, ScrollSpec, Tx};

/// Every entry the app allows now, with its label. The panel and `palette_pick` both read this
/// list, so an index means the same entry in both.
fn entries(s: &AgentApp) -> Vec<(String, Action)> {
    let mut list = vec![
        ("New session".to_string(), Action::New),
        ("Show board".to_string(), Action::ShowBoard),
        ("Show sessions".to_string(), Action::ShowSessions),
        ("Projects".to_string(), Action::ShowProjects),
        ("Add project".to_string(), Action::AddProject),
        ("Refresh".to_string(), Action::Refresh),
        ("Clear board search".to_string(), Action::BoardSearchClear),
    ];
    if s.pending_undo.is_some() {
        list.push(("Undo last change".to_string(), Action::UndoPending));
    }
    if s.active_project.is_some() {
        list.push(("New task".to_string(), Action::NewTask(Status::Todo)));
    }
    list.extend(
        s.tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| (format!("Switch to {}", tab.title), Action::Activate(i))),
    );
    list
}

/// The entries whose label contains the query, ignoring case. An empty query keeps them all.
fn filtered(s: &AgentApp) -> Vec<(String, Action)> {
    let query = s.palette_query.text.trim().to_lowercase();
    entries(s)
        .into_iter()
        .filter(|(label, _)| label.to_lowercase().contains(&query))
        .collect()
}

/// The row Enter runs: the highlighted index, kept inside a list of `len` rows.
fn selected(s: &AgentApp, len: usize) -> usize {
    s.palette_index.min(len.saturating_sub(1))
}

impl AgentApp {
    /// Opens the palette with an empty query and the first row highlighted.
    pub(crate) fn open_palette(&mut self) {
        self.palette_open = true;
        self.palette_query.clear();
        self.palette_index = 0;
    }

    /// Closes the palette, then runs the entry at `index` of the filtered list. No entry there only closes it.
    pub(crate) fn palette_pick(&mut self, index: usize) {
        let picked = filtered(self).into_iter().nth(index).map(|(_, action)| action);
        self.palette_open = false;
        self.palette_query.clear();
        if let Some(action) = picked {
            self.apply(action);
        }
    }
}

/// Keys for the palette. Ctrl+K (Cmd+K on macOS) opens or closes it. While it is open, Up and Down
/// move the highlight and Enter runs the highlighted entry. Other keys reach the text box.
pub(crate) fn handle_key(s: &mut AgentApp, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.is_command('k') {
        if !tx.key_repeat() {
            if s.palette_open {
                s.apply(Action::PaletteClose);
            } else {
                s.open_palette();
            }
        }
        return true;
    }
    if !s.palette_open {
        return false;
    }
    let len = filtered(s).len();
    match ev.key {
        Key::Up => s.palette_index = selected(s, len).saturating_sub(1),
        Key::Down => s.palette_index = (selected(s, len) + 1).min(len.saturating_sub(1)),
        Key::Enter => s.palette_pick(selected(s, len)),
        _ => return false,
    }
    true
}

/// The palette panel: a text box over the entries it leaves. The window wraps it in a dialog overlay.
pub fn panel(s: &AgentApp, p: &Palette) -> El {
    let list = filtered(s);
    let highlighted = selected(s, list.len());
    let mut rows: Vec<El> = list
        .iter()
        .enumerate()
        .map(|(i, (label, _))| entry_row(p, label, i, i == highlighted))
        .collect();
    if rows.is_empty() {
        rows.push(text("No matching commands.").font(LABEL).color(p.text_tertiary));
    }
    let field = text_input(&s.palette_query, BODY)
        .key("palette_query")
        .label("Command palette")
        .single_line()
        .w_full()
        .color(p.text)
        .placeholder("Type a command", p.text_tertiary)
        .autofocus()
        .on_edit(|s: &mut AgentApp| &mut s.palette_query);
    let search = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .on_key_preview(|s: &mut AgentApp, ev: &KeyEvent, tx: &mut Tx| handle_key(s, ev, tx))
        .child(theme::input_line(p, field).w_full())
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(2.0)
                .scroll(ScrollSpec::default())
                .children(rows),
        );
    col()
        .w(560.0)
        .h(420.0)
        .radius(RADIUS_XL)
        .fill(p.overlay)
        .border(1.0, p.border)
        .padding(20.0)
        .gap(12.0)
        .focus_return("terminal")
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text("Command palette").font(TITLE).color(p.text).grow(1.0))
                .child(theme::icon_button(p, theme::icon::CLOSE).on_press(press(Action::PaletteClose))),
        )
        .child(search)
}

/// One entry row. The highlighted row takes the accent colour. A click runs that row.
fn entry_row(p: &Palette, label: &str, index: usize, highlighted: bool) -> El {
    let (fill, ink) = if highlighted {
        (p.accent_soft, p.accent)
    } else {
        (p.overlay, p.text)
    };
    el()
        .role("button")
        .w_full()
        .h(CONTROL_H)
        .px(10.0)
        .radius(RADIUS_MD)
        .center_y()
        .fill(fill)
        .hover_fill(p.control_hover)
        .on_press(press(Action::PalettePick(index)))
        .child(text(label).font(BODY).color(ink).truncate())
}
