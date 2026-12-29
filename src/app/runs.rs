//! Run status checks: reads each open run's hook status and reports when one needs the user.

use super::AgentApp;
use crate::hooks::{self, RunState};
use crate::tab::Slot;
use eframe::egui;
use std::time::{Duration, Instant};

/// How often run status files are read.
const CHECK_EVERY: Duration = Duration::from_millis(500);

impl AgentApp {
    /// Checks every open run's status. Called each frame.
    pub(crate) fn poll_run_states(&mut self, ctx: &egui::Context) {
        let check_id = egui::Id::new("run-states-checked-at");
        let now = Instant::now();
        if let Some(last) = ctx.data(|d| d.get_temp::<Instant>(check_id)) {
            let wait = CHECK_EVERY.saturating_sub(now.duration_since(last));
            if !wait.is_zero() {
                ctx.request_repaint_after(wait);
                return;
            }
        }
        ctx.data_mut(|d| d.insert_temp(check_id, now));
        // Keeps the checks running when the agent prints nothing.
        ctx.request_repaint_after(CHECK_EVERY);

        let mut attention = false;
        for (tab, slot) in self.tabs.iter().zip(&self.slots) {
            if !matches!(slot, Slot::Live(_)) || tab.key.is_empty() {
                continue;
            }
            let Some(state) = hooks::read_status(&tab.key) else {
                continue;
            };
            if self.run_states.insert(tab.key.clone(), state) == Some(state) {
                continue;
            }
            let message = match state {
                RunState::Waiting => format!("{} needs you", tab.title),
                RunState::Done => format!("{} is done", tab.title),
                RunState::Starting | RunState::Working => continue,
            };
            self.status = message;
            attention = true;
        }

        let tabs = &self.tabs;
        self.run_states
            .retain(|key, _| tabs.iter().any(|tab| &tab.key == key));
        if attention && !ctx.input(|i| i.focused) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
        }
    }
}
