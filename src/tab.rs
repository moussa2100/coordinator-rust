//! A tab is one agent session shown in the app. Its terminal (`Slot`) exists only at runtime.

use crate::sessions::Agent;
use crate::terminal::EmbeddedTerminal;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tab {
    pub agent: Agent,
    /// None for a new session that has not been assigned an id yet.
    pub session_id: Option<String>,
    pub cwd: String,
    pub title: String,
    /// Task a new session belongs to. Cleared once its transcript is linked to that task.
    #[serde(default)]
    pub task_id: Option<i64>,
    /// Session ids that existed when a new session under a task started.
    #[serde(default)]
    pub known_ids: Vec<String>,
    /// Names this tab's run folder (`paths::run_dir`). Set when the tab is created.
    #[serde(default)]
    pub key: String,
    /// Task whose context brief and folders apply to this session. Kept after the session is linked.
    #[serde(default)]
    pub brief_task: Option<i64>,
}

impl Tab {
    /// A tab that resumes an existing session by id.
    pub fn resume(agent: Agent, session_id: &str, cwd: &str, title: &str) -> Self {
        Self {
            agent,
            session_id: Some(session_id.to_string()),
            cwd: cwd.to_string(),
            title: title.to_string(),
            task_id: None,
            known_ids: Vec::new(),
            key: new_run_key(),
            brief_task: None,
        }
    }

    /// A tab for a session not started yet. Under `task_id`, the session is linked to that task
    /// once its transcript appears as the only one not listed in `known_ids`.
    pub fn new_session(agent: Agent, cwd: String, task_id: Option<i64>, known_ids: Vec<String>) -> Self {
        Self {
            agent,
            session_id: None,
            cwd,
            title: format!("New {}", agent.label()),
            task_id,
            known_ids,
            key: new_run_key(),
            brief_task: task_id,
        }
    }
}

/// A new key for a tab's run folder. Unique across launches, so two runs never share files.
pub fn new_run_key() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{:x}{:x}{:x}", nanos, std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
}

/// The live agent behind a tab. Not saved: restored tabs start when they are activated.
pub enum Slot {
    Idle,
    Live(EmbeddedTerminal),
    Failed(String),
}
