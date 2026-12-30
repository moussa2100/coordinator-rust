//! Live run status: a dot on tabs and session rows showing Working, Waiting or Done.

use crate::app::AgentApp;
use crate::hooks::RunState;
use crate::sessions::SessionInfo;
use crate::ui::theme::{self, Palette, LABEL};
use rune::{el, row, text, Color, El};

/// The colour for a run state. Working is the accent, waiting needs the user, done is green.
fn state_color(p: &Palette, state: RunState) -> Color {
    match state {
        RunState::Starting | RunState::Working => p.accent,
        RunState::Waiting => p.warning,
        RunState::Done => p.success,
    }
}

/// The status dot for the tab at `index`, when that tab's run has reported a state.
pub fn tab_badge(s: &AgentApp, p: &Palette, index: usize) -> Option<El> {
    let tab = s.tabs.get(index)?;
    s.run_states
        .get(&tab.key)
        .map(|state| theme::dot(state_color(p, *state)))
}

/// A hollow accent ring for a tab whose agent finished while the tab was not open.
pub fn unseen_ring(p: &Palette) -> El {
    el().size(8.0, 8.0).radius(4.0).border(1.5, p.accent)
}

/// The status dot for a session row, when one of the open tabs runs that session.
pub fn session_badge(s: &AgentApp, p: &Palette, session: &SessionInfo) -> Option<El> {
    let tab = s.tabs.iter().find(|tab| {
        tab.agent == session.agent && tab.session_id.as_deref() == Some(session.id.as_str())
    })?;
    s.run_states
        .get(&tab.key)
        .map(|state| theme::dot(state_color(p, *state)))
}

/// How many runs are working, waiting and done.
pub fn counts(s: &AgentApp) -> (usize, usize, usize) {
    let mut out = (0, 0, 0);
    for state in s.run_states.values() {
        match state {
            RunState::Starting | RunState::Working => out.0 += 1,
            RunState::Waiting => out.1 += 1,
            RunState::Done => out.2 += 1,
        }
    }
    out
}

/// A coloured dot, a count and a word, such as "2 working".
pub fn count_chip(p: &Palette, color: Color, n: usize, word: &str) -> El {
    row()
        .gap(6.0)
        .center_y()
        .child(theme::dot(color))
        .child(text(format!("{n} {word}")).font(LABEL).color(p.text_secondary))
}
