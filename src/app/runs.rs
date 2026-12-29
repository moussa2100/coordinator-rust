//! Run status checks: reads each open run's hook status and reports when one needs the user.

use super::AgentApp;
use crate::hooks::{self, RunState};
use crate::notify::{self, AlertKind};
use crate::tab::Slot;
use std::time::{Duration, Instant};

/// How often run status files are read.
const CHECK_EVERY: Duration = Duration::from_millis(500);

impl AgentApp {
    /// Reads every open run's status and context use. Returns true when a state, a context value
    /// or the status line changed.
    pub(crate) fn poll_run_states(&mut self) -> bool {
        if self.last_run_check.elapsed() < CHECK_EVERY {
            return false;
        }
        self.last_run_check = Instant::now();

        let focused = notify::app_focused();
        let mut changed = false;
        for (index, (tab, slot)) in self.tabs.iter().zip(&self.slots).enumerate() {
            if !matches!(slot, Slot::Live(_)) || tab.key.is_empty() {
                continue;
            }
            match hooks::read_context(&tab.key) {
                Some(percent) => {
                    changed |= self.run_context.insert(tab.key.clone(), percent) != Some(percent);
                }
                None => changed |= self.run_context.remove(&tab.key).is_some(),
            }
            let Some(state) = hooks::read_status(&tab.key) else {
                continue;
            };
            if self.run_states.insert(tab.key.clone(), state) == Some(state) {
                continue;
            }
            changed = true;
            let is_active = self.active == Some(index);
            // Quiet while the window is in front and this tab is the one shown.
            let alert_wanted = !(focused && is_active);
            match state {
                RunState::Waiting => {
                    self.status = format!("{} needs you", tab.title);
                    if alert_wanted {
                        notify::alert(&tab.title, "Needs your input.", AlertKind::NeedsInput);
                    }
                }
                RunState::Done => {
                    self.status = format!("{} is done", tab.title);
                    if !is_active {
                        self.unseen.insert(tab.key.clone());
                    }
                    if alert_wanted {
                        notify::alert(&tab.title, "The run is done.", AlertKind::Done);
                    }
                }
                RunState::Starting | RunState::Working => {}
            }
        }

        let tabs = &self.tabs;
        self.run_states
            .retain(|key, _| tabs.iter().any(|tab| &tab.key == key));
        self.run_context
            .retain(|key, _| tabs.iter().any(|tab| &tab.key == key));
        self.unseen.retain(|key| tabs.iter().any(|tab| &tab.key == key));
        changed
    }

    /// Clears the "new reply" mark of the tab at `index`. Called when that tab is opened or shown.
    pub(crate) fn mark_tab_seen(&mut self, index: usize) {
        if let Some(tab) = self.tabs.get(index) {
            self.unseen.remove(&tab.key);
        }
    }
}
