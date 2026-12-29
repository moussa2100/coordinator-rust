//! Run status checks: reads each open run's hook status and reports when one needs the user.

use super::AgentApp;
use crate::hooks::{self, RunState};
use crate::tab::Slot;
use std::time::{Duration, Instant};

/// How often run status files are read.
const CHECK_EVERY: Duration = Duration::from_millis(500);

impl AgentApp {
    /// Reads every open run's status. Returns true when a state or the status line changed.
    pub(crate) fn poll_run_states(&mut self) -> bool {
        if self.last_run_check.elapsed() < CHECK_EVERY {
            return false;
        }
        self.last_run_check = Instant::now();

        let mut changed = false;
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
            changed = true;
            self.status = match state {
                RunState::Waiting => format!("{} needs you", tab.title),
                RunState::Done => format!("{} is done", tab.title),
                RunState::Starting | RunState::Working => continue,
            };
        }

        let tabs = &self.tabs;
        self.run_states
            .retain(|key, _| tabs.iter().any(|tab| &tab.key == key));
        changed
    }
}
