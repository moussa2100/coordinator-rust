//! The terminal view: draws an agent's screen as a grid and routes the mouse, wheel and keys to it.

use crate::app::AgentApp;
use crate::terminal::{to_color, EmbeddedTerminal, Pos, Selection};
use crate::ui::theme::{self, Palette, MONO};
use rune::{col, el, grid, text, Color, Drag, El, GridRow, KeyEvent, Phase, PointerButton, Span, Tx};
use std::rc::Rc;

/// Height of one terminal cell, in points, for the 13 px monospace font.
pub const CELL_H: f32 = 17.0;

/// Width of one terminal cell, in points: the advance of the monospace font. Each row's text
/// advances by the font, not by the grid's cell width, so the caret, fills and mouse picks must use
/// this same width or they drift away from the text across a line.
pub fn cell_w() -> f32 {
    rune::text::advance("0", MONO)
}

/// The default text colour of the terminal, before the agent sets its own.
const DEFAULT_FG: u32 = 0xd6d8df;

/// The terminal of the active tab: draws the screen and takes the pointer and keys.
pub fn view(p: &Palette, term: &EmbeddedTerminal) -> El {
    let (cols, cursor) = term
        .with_screen(|s| {
            let cursor = (!s.hide_cursor() && term.scroll() == 0).then(|| s.cursor_position());
            (s.size().1, cursor)
        })
        .unwrap_or((80, None));
    let rows = term
        .with_screen(|screen| screen_rows(screen, term.selection(), p))
        .unwrap_or_default();

    let mut screen = grid(cols, cell_w(), CELL_H, rows).key("screen");
    if let Some((crow, ccol)) = cursor {
        screen = screen.grid_caret(ccol, crow).grid_caret_color(p.text.alpha(0.6));
    }

    let mut area = el()
        .key("terminal")
        .role("region")
        .label("Agent terminal")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .focusable(true)
        .pointer_buttons([PointerButton::Secondary])
        .on_layout(|s: &mut AgentApp, rect: [f32; 4]| s.term_area = (rect[2], rect[3]))
        .on_drag(drag_terminal)
        .on_wheel(|s: &mut AgentApp, wheel, _tx: &mut Tx| {
            if let Some(t) = s.active_terminal_mut() {
                t.wheel(wheel.dy, CELL_H);
            }
            true
        })
        .on_key(|s: &mut AgentApp, ev: &KeyEvent, _tx: &mut Tx| s.terminal_key(ev))
        .child(screen);
    if term.scroll() > 0 {
        area = area.child(
            el().pin(None, Some(6.0), Some(8.0), None).child(
                text(format!("scrolled back {} lines · type to return", term.scroll()))
                    .font(theme::LABEL)
                    .color(Color::srgb(0xf5c25a)),
            ),
        );
    }
    col().w_full().grow(1.0).min_h(0.0).fill(p.base).child(area)
}

/// Left-drag selects text. Right-click copies the selection, or pastes when nothing is selected.
fn drag_terminal(s: &mut AgentApp, drag: &mut Drag, tx: &mut Tx) {
    if matches!(tx.button(), PointerButton::Secondary) {
        if matches!(drag.phase, Phase::Down) {
            s.terminal_context_click(tx);
        }
        return;
    }
    let Some(t) = s.active_terminal_mut() else {
        return;
    };
    let pos = cell_at(drag.x, drag.y, t.size());
    match drag.phase {
        Phase::Down => t.select_start(pos),
        Phase::Move => t.select_to(pos),
        Phase::Up => {
            // A press with no drag is a plain click, not a selection.
            if t.selection().is_some_and(|(a, b)| a == b) {
                t.clear_selection();
            }
        }
    }
}

/// The visible rows as Rune grid rows: text, colours, backgrounds, and the selection.
fn screen_rows(screen: &vt100::Screen, selection: Option<Selection>, p: &Palette) -> Vec<Rc<GridRow>> {
    let (rows, cols) = screen.size();
    let default_fg = Color::srgb(DEFAULT_FG);
    let default_bg = p.base;
    let selected_bg = p.accent.alpha(0.32);
    (0..rows)
        .map(|row| {
            let mut line = String::new();
            let mut spans: Vec<Span> = Vec::new();
            let mut fills: Vec<(u16, u16, Color)> = Vec::new();
            for col in 0..cols {
                let Some(cell) = screen.cell(row, col) else {
                    line.push(' ');
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let mut fg = to_color(cell.fgcolor(), default_fg);
                let mut bg = to_color(cell.bgcolor(), default_bg);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }
                let picked = selection.is_some_and(|sel| in_selection(row, col, sel));
                if picked {
                    bg = selected_bg;
                }
                let contents = cell.contents();
                let start = line.len();
                if contents.is_empty() {
                    line.push(' ');
                } else {
                    line.push_str(&contents);
                }
                let end = line.len();
                if picked || cell.inverse() || cell.bgcolor() != vt100::Color::Default {
                    fills.push((col, col + 1, bg));
                }
                if fg != default_fg || cell.bold() || cell.italic() || cell.underline() {
                    let mut span = Span::new(start, end).color(fg);
                    if cell.bold() {
                        span = span.bold();
                    }
                    if cell.italic() {
                        span = span.italic();
                    }
                    if cell.underline() {
                        span = span.underline(fg);
                    }
                    spans.push(span);
                }
            }
            let mut row_el = GridRow::new(line, spans, MONO).color(default_fg);
            for (start, end, color) in merge_fills(&fills) {
                row_el = row_el.fill(start, end, color);
            }
            Rc::new(row_el)
        })
        .collect()
}

/// Joins neighbouring columns that share a colour into one run, so each row draws few rectangles.
fn merge_fills(fills: &[(u16, u16, Color)]) -> Vec<(u16, u16, Color)> {
    let mut runs: Vec<(u16, u16, Color)> = Vec::new();
    for &(start, end, color) in fills {
        match runs.last_mut() {
            Some(last) if last.1 == start && last.2 == color => last.1 = end,
            _ => runs.push((start, end, color)),
        }
    }
    runs
}

/// Whether a cell lies between the two ends of a selection, in reading order.
fn in_selection(row: u16, col: u16, (start, end): Selection) -> bool {
    (row, col) >= start && (row, col) <= end
}

/// The screen cell under a point inside the terminal, clamped to a screen of `size` (rows, cols).
pub fn cell_at(x: f32, y: f32, (rows, cols): (u16, u16)) -> Pos {
    let col = (x / cell_w()).floor().clamp(0.0, f32::from(cols.saturating_sub(1))) as u16;
    let row = (y / CELL_H).floor().clamp(0.0, f32::from(rows.saturating_sub(1))) as u16;
    (row, col)
}
