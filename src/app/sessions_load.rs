//! The sidebar's session list. It is read on a background thread, so switching agent or folder
//! does not freeze the window. `poll_sessions` takes the result on a later tick.

use super::AgentApp;
use crate::sessions::{self, SessionInfo};
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// A session list being read in the background. Its result arrives on `rx`.
pub(crate) struct SessionLoad {
    rx: Receiver<Vec<SessionInfo>>,
}

impl AgentApp {
    /// Starts reading the session list for the selected agent and folder. The list stays empty until
    /// the read finishes. A read still running is replaced, and its result is never shown.
    pub(crate) fn refresh(&mut self) {
        let (tx, rx) = mpsc::channel();
        let (agent, folder) = (self.agent, self.new_cwd.clone());
        self.sessions.clear();
        self.session_load = Some(SessionLoad { rx });
        std::thread::spawn(move || {
            // When a newer read has replaced this one, the receiver is gone and the send fails. That is expected.
            let _ = tx.send(sessions::list_sessions(agent, &folder));
        });
    }

    /// Takes the session list once its background read has finished, and applies the Fleet names.
    /// Returns true when the list was replaced.
    pub(crate) fn poll_sessions(&mut self) -> bool {
        let Some(load) = &self.session_load else {
            return false;
        };
        let mut found = match load.rx.try_recv() {
            Ok(found) => found,
            Err(TryRecvError::Empty) => return false,
            // The read thread ended without a result. Show an empty list rather than wait forever.
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        self.session_load = None;
        let names = self.db.session_names().unwrap_or_default();
        for s in &mut found {
            if let Some(name) = names.get(&(s.agent.key().to_string(), s.id.clone())) {
                s.name = name.clone();
            }
        }
        self.sessions = found;
        true
    }
}
