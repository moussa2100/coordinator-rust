//! Claude Code hooks: per-run settings, live run status, and the context brief.

use crate::cli;
use crate::db::Task;
use crate::paths::run_dir;
use crate::sessions::{Agent, Launch};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Files in a run folder.
const BRIEF_FILE: &str = "brief.md";
const SETTINGS_FILE: &str = "settings.json";
const STATUS_FILE: &str = "status.json";

/// Claude Code hook events that Fleet listens to. Each one runs `fleet --hook`.
const EVENTS: [&str; 6] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "Notification",
    "Stop",
];

/// Tools that stop and wait for the user's answer.
const ASKING_TOOLS: [&str; 2] = ["AskUserQuestion", "ExitPlanMode"];

/// What a run is doing, as its hooks report it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunState {
    Starting,
    Working,
    Waiting,
    Done,
}

/// What a launch needs from this module.
pub struct RunSetup {
    pub launch: Launch,
    /// Environment variables for the agent process.
    pub env: Vec<(String, String)>,
}

/// Writes the files a run needs and says how to launch it. Called before every start.
pub fn prepare_run(key: &str, agent: Agent, task: Option<&Task>) -> Result<RunSetup, String> {
    let dir = run_dir(key);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    // A status left by an earlier start of this tab must not count as this run's state.
    match std::fs::remove_file(dir.join(STATUS_FILE)) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(format!("Could not clear the run status: {e}")),
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("Could not find the app program: {e}"))?
        .display()
        .to_string();
    write_file(&dir.join(BRIEF_FILE), &brief_text(&exe, task))?;

    let launch = if agent == Agent::Claude {
        let settings = dir.join(SETTINGS_FILE);
        write_file(&settings, &settings_text(&exe))?;
        Launch {
            settings: Some(settings),
            add_dirs: task.map_or_else(Vec::new, |task| task.repos.clone()),
        }
    } else {
        Launch::default()
    };
    let env = vec![("FLEET_RUN_DIR".to_string(), dir.display().to_string())];
    Ok(RunSetup { launch, env })
}

/// Writes a whole text file, naming the file in any error.
fn write_file(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

/// What the agent reads at start: how to use Fleet, then the task when there is one.
fn brief_text(exe: &str, task: Option<&Task>) -> String {
    let mut text = cli::usage_text(exe);
    if let Some(task) = task {
        text.push_str(&format!(
            "\n\n## Task #{}: {}\n\nStatus: {}\n",
            task.id,
            task.title,
            task.status.label()
        ));
        let description = task.description.trim();
        if !description.is_empty() {
            text.push_str(&format!("\n### Description\n\n{description}\n"));
        }
        let brief = task.brief.trim();
        if !brief.is_empty() {
            text.push_str(&format!("\n### Context brief\n\n{brief}\n"));
        }
        if !task.repos.is_empty() {
            text.push_str("\n### Extra folders\n\nYou may read these folders too:\n\n");
            for repo in &task.repos {
                text.push_str(&format!("- {repo}\n"));
            }
        }
    }
    text
}

/// Claude Code settings: every hook event runs this program with `--hook`.
fn settings_text(exe: &str) -> String {
    let command = format!("\"{}\" --hook", exe.replace('\\', "/"));
    let entry = json!([{ "hooks": [{ "type": "command", "command": command }] }]);
    let hooks: serde_json::Map<String, Value> = EVENTS
        .iter()
        .map(|event| (event.to_string(), entry.clone()))
        .collect();
    json!({ "hooks": hooks }).to_string()
}

/// Hook entry point, run as `fleet --hook` by Claude Code. Returns the process exit code.
/// Problems end quietly with 0, so a hook never stops the agent.
pub fn run_hook() -> i32 {
    let Some(dir) = std::env::var_os("FLEET_RUN_DIR").map(PathBuf::from) else {
        return 0;
    };
    let mut text = String::new();
    if std::io::stdin().read_to_string(&mut text).is_err() {
        return 0;
    }
    let Ok(input) = serde_json::from_str::<Value>(&text) else {
        return 0;
    };
    let Some(state) = event_state(&input) else {
        return 0;
    };
    let session_id = input["session_id"].as_str().unwrap_or_default();
    // A status that cannot be written must not stop the agent, so the error is dropped.
    let _ = write_status(&dir, state, session_id);
    if input["hook_event_name"].as_str() == Some("SessionStart") {
        print_brief(&dir);
    }
    0
}

/// The run state an event means. None for events Fleet does not track.
fn event_state(input: &Value) -> Option<RunState> {
    let state = match input["hook_event_name"].as_str()? {
        "SessionStart" => RunState::Starting,
        "UserPromptSubmit" | "PostToolUse" => RunState::Working,
        "PreToolUse" => {
            let tool = input["tool_name"].as_str().unwrap_or_default();
            if ASKING_TOOLS.contains(&tool) {
                RunState::Waiting
            } else {
                RunState::Working
            }
        }
        "Notification" => RunState::Waiting,
        "Stop" => RunState::Done,
        _ => return None,
    };
    Some(state)
}

/// Writes the run's state to status.json. A temp file is renamed into place,
/// so a reader never sees half of the file.
fn write_status(dir: &Path, state: RunState, session_id: &str) -> std::io::Result<()> {
    let updated_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    let text = json!({ "state": state, "session_id": session_id, "updated_ms": updated_ms });
    // The process id keeps two hook runs from sharing one temp file.
    let tmp = dir.join(format!("status.{}.tmp", std::process::id()));
    std::fs::write(&tmp, text.to_string())?;
    std::fs::rename(tmp, dir.join(STATUS_FILE))
}

/// Prints the context brief as the SessionStart output that Claude Code adds to the session.
fn print_brief(dir: &Path) {
    let Ok(brief) = std::fs::read_to_string(dir.join(BRIEF_FILE)) else {
        return;
    };
    if brief.trim().is_empty() {
        return;
    }
    let output = json!({
        "hookSpecificOutput": { "hookEventName": "SessionStart", "additionalContext": brief }
    });
    println!("{output}");
}

/// The last state a run's hooks reported, or None when they have reported nothing yet.
pub fn read_status(key: &str) -> Option<RunState> {
    let text = std::fs::read_to_string(run_dir(key).join(STATUS_FILE)).ok()?;
    let status: Value = serde_json::from_str(&text).ok()?;
    serde_json::from_value(status["state"].clone()).ok()
}
