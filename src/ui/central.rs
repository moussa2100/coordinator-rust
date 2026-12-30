//! The open session: the tab strip, the session's header, and its terminal (or its start-up state).

use crate::app::{Action, AgentApp};
use crate::hooks::RunState;
use crate::tab::{Slot, Tab};
use crate::ui::theme::{self, Palette, BODY_STRONG, LABEL, RADIUS_SM, TITLE};
use crate::ui::{press, status, terminal_view};
use rune::{col, row, text, Color, El};

pub fn view(s: &AgentApp, p: &Palette) -> El {
    let Some(i) = s.active.filter(|&i| i < s.tabs.len()) else {
        return empty_state(s, p);
    };
    let tab = &s.tabs[i];
    let header = theme::card(p).child(
        row()
            .w_full()
            .gap(10.0)
            .center_y()
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(text(tab.title.as_str()).font(BODY_STRONG).color(p.text).truncate())
                    .child(
                        text(format!("{} · {}", tab.agent.label(), tab.cwd))
                            .font(LABEL)
                            .color(p.text_tertiary)
                            .truncate(),
                    ),
            )
            .children(run_controls(s, p, i, tab)),
    );
    col()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .child(tab_strip(s, p))
        .child(header)
        .child(host(s, p, i).grow(1.0).min_h(0.0))
}

/// One chip per open tab: status dot, title, and a close button. The active tab is highlighted.
fn tab_strip(s: &AgentApp, p: &Palette) -> El {
    let chips: Vec<El> = s
        .tabs
        .iter()
        .enumerate()
        .map(|(i, tab)| tab_chip(s, p, i, tab))
        .collect();
    row().w_full().gap(6.0).scroll_x().children(chips)
}

fn tab_chip(s: &AgentApp, p: &Palette, index: usize, tab: &Tab) -> El {
    let active = s.active == Some(index);
    let mut chip = row()
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(RADIUS_SM)
        .fill(if active { p.accent_soft } else { p.control })
        .border(1.0, if active { p.accent.alpha(0.35) } else { p.border_subtle })
        .focusable(true)
        .role("tab")
        .on_press(press(Action::Activate(index)));
    if let Some(dot) = status::tab_badge(s, p, index) {
        chip = chip.child(dot);
    }
    if s.unseen.contains(&tab.key) {
        chip = chip.child(status::unseen_ring(p));
    }
    chip = chip.child(
        text(tab.title.as_str())
            .font(LABEL)
            .color(if active { p.text } else { p.text_secondary }),
    );
    if let Some(pct) = s.run_context.get(&tab.key) {
        chip = chip.child(
            text(format!("{pct}%"))
                .font(LABEL)
                .color(if *pct >= 80 { p.warning } else { p.text_secondary }),
        );
    }
    chip.child(theme::icon_button(p, theme::icon::CLOSE).on_press(press(Action::Close(index))))
}

/// Esc and Interrupt for the active tab while its agent is waiting or working. Empty otherwise.
fn run_controls(s: &AgentApp, p: &Palette, index: usize, tab: &Tab) -> Vec<El> {
    let busy = matches!(s.run_states.get(&tab.key), Some(RunState::Working | RunState::Waiting));
    if !busy {
        return Vec::new();
    }
    vec![
        theme::ghost(p, "Esc").on_press(press(Action::TabEscape(index))),
        theme::ghost(p, "Interrupt").on_press(press(Action::TabInterrupt(index))),
    ]
}

/// What the terminal area shows: the agent, or a message with the action that fixes it.
fn host(s: &AgentApp, p: &Palette, index: usize) -> El {
    match s.slots.get(index) {
        Some(Slot::Live(term)) if term.exited() => message(
            "The agent has exited.",
            p.text_secondary,
            Some(theme::primary(p, "Restart").on_press(press(Action::Restart(index)))),
        ),
        Some(Slot::Live(term)) => terminal_view::view(p, term),
        Some(Slot::Failed(msg)) => message(
            msg.as_str(),
            p.danger,
            Some(theme::primary(p, "Retry").on_press(press(Action::Restart(index)))),
        ),
        Some(Slot::Idle) | None => message("Starting…", p.text_tertiary, None),
    }
}

fn message(body: &str, color: Color, action: Option<El>) -> El {
    let mut out = col()
        .w_full()
        .h_full()
        .center()
        .gap(12.0)
        .child(text(body).font(BODY_STRONG).color(color).wrap());
    if let Some(action) = action {
        out = out.child(action);
    }
    out
}

/// Shown when no session is open: a short hint and the button to start one.
fn empty_state(s: &AgentApp, p: &Palette) -> El {
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .gap(10.0)
        .child(text("No session open").font(TITLE).color(p.text))
        .child(theme::detail(p, "Pick a session on the left, or start a new one."))
        .child(
            theme::primary(p, format!("New {} session", s.agent.label()))
                .on_press(press(Action::New)),
        )
}
