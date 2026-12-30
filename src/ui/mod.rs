//! Drawing code. Each module builds one part of the window from the app state; presses call `AgentApp::apply`.

pub mod board;
pub mod central;
pub mod close_confirm;
pub mod palette;
pub mod projects;
pub mod search;
pub mod sidebar;
pub mod status;
pub mod tag_field;
pub mod task_detail;
pub mod terminal_view;
pub mod theme;
pub mod toolbar;

use crate::app::{Action, AgentApp, Page};
use rune::{col, el, row, text, Cursor, Cx, Drag, El, KeyEvent, Phase, Tx};
use theme::{Palette, GUTTER, LABEL, RADIUS_LG, STATUSBAR_H};

/// Builds the whole window from the app state.
pub fn view(s: &AgentApp, _cx: &mut Cx<AgentApp>) -> El {
    let p = theme::dark();
    let mut root = col()
        .key("root")
        .w_full()
        .h_full()
        .fill(p.canvas)
        .padding(GUTTER)
        .gap(GUTTER)
        .on_paste(|s: &mut AgentApp, text: &str, _tx: &mut Tx| s.paste_into_terminal(text))
        .on_key_preview(|s: &mut AgentApp, ev: &KeyEvent, tx: &mut Tx| {
            palette::handle_key(s, ev, tx)
        })
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(0.0)
                .child(sidebar::view(s, &p))
                .child(resize_handle(s, &p))
                .child(sheet(s, &p)),
        )
        .child(statusbar(s, &p));
    if s.task_detail.is_some() {
        root = root.child(overlay(&p, task_detail::panel(s, &p), |s: &mut AgentApp| {
            s.apply(Action::CloseTaskDetail)
        }));
    }
    if s.palette_open {
        root = root.child(overlay(&p, palette::panel(s, &p), |s: &mut AgentApp| {
            s.apply(Action::PaletteClose)
        }));
    }
    if s.pending_close.is_some() {
        root = root.child(overlay(&p, close_confirm::panel(s, &p), |s: &mut AgentApp| {
            s.apply(Action::CancelClose)
        }));
    }
    root
}

/// The strip between the sidebar and the content. Dragging it sets the sidebar width.
/// Collapsed, the strip is only spacing.
fn resize_handle(s: &AgentApp, p: &Palette) -> El {
    let grip = el().w(2.0).h(48.0).radius(1.0).fill(p.border);
    let handle = el().w(GUTTER).h_full().center().hit().child(grip);
    if s.sidebar_collapsed {
        return handle;
    }
    handle.cursor(Cursor::ResizeEw).on_drag(|s: &mut AgentApp, d: &mut Drag, _tx: &mut Tx| {
        if d.phase == Phase::Down {
            d.data = s.sidebar_width;
        }
        s.sidebar_width = (d.data + d.dx).clamp(theme::SIDEBAR_MIN_W, theme::SIDEBAR_MAX_W);
    })
}

/// The main area: the toolbar over the open session, the board or the projects page.
fn sheet(s: &AgentApp, p: &Palette) -> El {
    let body = match s.page {
        Page::Sessions => central::view(s, p),
        Page::Board => board::view(s, p),
        Page::Projects => projects::view(s, p),
    };
    col()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .radius(RADIUS_LG)
        .fill(p.base)
        .border(1.0, p.border_subtle)
        .clip_rounded(RADIUS_LG)
        .child(toolbar::view(s, p))
        .child(body)
}

/// The line at the bottom: the status message, then how many runs are working, waiting or done.
fn statusbar(s: &AgentApp, p: &Palette) -> El {
    let (working, waiting, done) = status::counts(s);
    row()
        .w_full()
        .h(STATUSBAR_H)
        .px(12.0)
        .gap(14.0)
        .center_y()
        .child(
            el().grow(1.0).min_w(0.0).child(
                text(s.status.as_str())
                    .font(LABEL)
                    .color(p.text_secondary)
                    .truncate(),
            ),
        )
        .child(status::count_chip(p, p.accent, working, "working"))
        .child(status::count_chip(p, p.warning, waiting, "waiting"))
        .child(status::count_chip(p, p.success, done, "done"))
        .child(text(format!("{} open", s.tabs.len())).font(LABEL).color(p.text_tertiary))
}

/// A press handler that runs `action` on the app.
pub fn press(action: Action) -> impl Fn(&mut AgentApp, &mut Tx) + 'static {
    move |s: &mut AgentApp, _tx: &mut Tx| s.apply(action.clone())
}

/// A dialog over the window: a dimmed scrim that closes it on an outside click, with the panel centred on top.
pub fn overlay(p: &Palette, panel: El, dismiss: fn(&mut AgentApp)) -> El {
    el()
        .key("overlay")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .child(
            el()
                .key("scrim")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(p.scrim),
        )
        .child(panel.modal(true, dismiss))
}
