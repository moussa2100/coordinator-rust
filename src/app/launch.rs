//! Sessions the command line asked for: takes each queued request and opens its tab.

use super::AgentApp;
use crate::sessions::{self, Agent};
use crate::tab::{Slot, Tab};

impl AgentApp {
    /// Opens a tab for each queued launch request. Called every 2 seconds from `check_db_changes`.
    pub(crate) fn poll_launch_requests(&mut self) {
        let requests = match self.db.take_launch_requests() {
            Ok(requests) => requests,
            Err(e) => {
                self.status = format!("Could not read launch requests: {e}");
                return;
            }
        };
        let mut opened = false;
        for request in requests {
            let Some(agent) = Agent::from_key(&request.agent) else {
                continue;
            };
            let cwd = if request.cwd.trim().is_empty() {
                match self.db.task_project_folder(request.task_id) {
                    Ok(Some(folder)) => folder,
                    Ok(None) => continue,
                    Err(e) => {
                        self.status = format!("Could not read the task's project: {e}");
                        continue;
                    }
                }
            } else {
                request.cwd
            };
            let known_ids = sessions::list_sessions(agent, &cwd)
                .into_iter()
                .map(|s| s.id)
                .collect();
            let index = self.tabs.len();
            self.tabs
                .push(Tab::new_session(agent, cwd, Some(request.task_id), known_ids));
            self.slots.push(Slot::Idle);
            self.start(index);
            if !matches!(self.slots[index], Slot::Failed(_)) {
                self.status = format!(
                    "Started a session for task #{} from the command line.",
                    request.task_id
                );
            }
            opened = true;
        }
        if opened {
            self.persist();
            self.reload_tasks();
        }
    }
}
