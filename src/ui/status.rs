//! Live run status: a dot on tabs and session rows showing Working, Waiting or Done.

use crate::app::AgentApp;
use crate::hooks::RunState;
use crate::sessions::SessionInfo;
use crate::ui::theme;
use eframe::egui;

/// The status dot for the tab at `index`.
pub fn tab_badge(ui: &mut egui::Ui, app: &AgentApp, index: usize) {
    let Some(tab) = app.tabs.get(index) else {
        return;
    };
    if let Some(state) = app.run_states.get(&tab.key) {
        dot(ui, *state);
    }
}

/// The status dot for a session row, when one of the open tabs runs that session.
pub fn session_badge(ui: &mut egui::Ui, app: &AgentApp, session: &SessionInfo) {
    let tab = app.tabs.iter().find(|tab| {
        tab.agent == session.agent && tab.session_id.as_deref() == Some(session.id.as_str())
    });
    if let Some(state) = tab.and_then(|tab| app.run_states.get(&tab.key)) {
        dot(ui, *state);
    }
}

/// A round dot in the state's colour. The hover text says what it means.
fn dot(ui: &mut egui::Ui, state: RunState) {
    let (color, meaning) = match state {
        RunState::Starting | RunState::Working => (theme::ACCENT, "Working"),
        RunState::Waiting => (theme::WARNING, "Waiting for you"),
        RunState::Done => (theme::SUCCESS, "Done"),
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), 4.0, color);
    response.on_hover_text(meaning);
}
