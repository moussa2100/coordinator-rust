//! Application state and the eframe loop. Behavior lives in the submodules; drawing lives in `ui`.

mod action;
mod launch;
mod projects;
mod runs;
mod tabs;
mod tasks;

pub use action::Action;
pub use tasks::{TaskDraft, TaskRow};

use crate::db::{Database, Project};
use crate::hooks::RunState;
use crate::paths::{app_dir, db_path, home_string, store_path};
use crate::search::SearchState;
use crate::sessions::{self, Agent, SessionInfo};
use crate::store;
use crate::tab::{Slot, Tab};
use crate::ui;
use eframe::egui;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How often the task list is re-read, so tasks changed by the command line appear on their own.
const DB_CHECK_EVERY: Duration = Duration::from_secs(2);

pub struct AgentApp {
    pub(crate) agent: Agent,
    pub(crate) sessions: Vec<SessionInfo>,
    pub(crate) tabs: Vec<Tab>,
    /// Parallel to `tabs`: slots[i] belongs to tabs[i].
    pub(crate) slots: Vec<Slot>,
    pub(crate) active: Option<usize>,
    pub(crate) new_cwd: String,
    pub(crate) status: String,
    pub(crate) tabs_path: PathBuf,
    pub(crate) db: Database,
    pub(crate) projects: Vec<Project>,
    /// The project opened last. None means the home folder.
    pub(crate) active_project: Option<Project>,
    pub(crate) show_projects: bool,
    pub(crate) new_project_name: String,
    pub(crate) new_project_path: String,
    pub(crate) project_error: Option<String>,
    pub(crate) task_rows: Vec<TaskRow>,
    pub(crate) show_tasks: bool,
    /// The task whose detail window is open. Its edits stay here until Save.
    pub(crate) task_detail: Option<TaskDraft>,
    /// Tags used by any task, for the tag autocomplete.
    pub(crate) known_tags: Vec<String>,
    /// The tag the board shows. None shows every task.
    pub(crate) tag_filter: Option<String>,
    pub(crate) task_error: Option<String>,
    /// Which sidebar session each task's "Attach" picker points at, keyed by task id.
    pub(crate) attach_pick: HashMap<i64, usize>,
    /// The task the sidebar is filtered to. None shows every session in the project folder.
    pub(crate) selected_task: Option<i64>,
    /// When pending new sessions were last checked for their transcript.
    pub(crate) last_link: Instant,
    /// Last state each open run reported, keyed by run key. Used to notice a run that needs the user.
    pub(crate) run_states: HashMap<String, RunState>,
    pub(crate) search: SearchState,
    /// When the task list was last re-read from the database.
    pub(crate) last_db_check: Instant,
}

impl AgentApp {
    pub fn new() -> Self {
        let _ = fs::create_dir_all(app_dir());
        let tabs_path = store_path();
        let mut saved = store::load(&tabs_path);
        // Tabs saved before run keys existed get one now. The key names the tab's run folder.
        let mut keyed = false;
        for tab in &mut saved.tabs {
            if tab.key.is_empty() {
                tab.key = crate::tab::new_run_key();
                keyed = true;
            }
        }
        let slots: Vec<Slot> = saved.tabs.iter().map(|_| Slot::Idle).collect();
        let active = saved.active.filter(|&i| i < saved.tabs.len());

        let (db, db_error) = match Database::open(&db_path()) {
            Ok(db) => (db, None),
            Err(e) => (
                Database::in_memory().expect("in-memory database"),
                Some(format!("Projects will not be saved: {e}")),
            ),
        };
        let projects = db.projects().unwrap_or_default();
        let last_id = db.last_project_id().ok().flatten();
        let active_project = last_id.and_then(|id| projects.iter().find(|p| p.id == id).cloned());
        let new_cwd = active_project
            .as_ref()
            .map(|p| p.path.clone())
            .unwrap_or_else(home_string);

        let status = db_error.unwrap_or_else(|| {
            if saved.tabs.is_empty() {
                "No open tabs.".to_string()
            } else {
                format!("Restored {} tab(s).", saved.tabs.len())
            }
        });

        let mut app = Self {
            agent: Agent::Claude,
            sessions: Vec::new(),
            tabs: saved.tabs,
            slots,
            active,
            new_cwd,
            status,
            tabs_path,
            db,
            projects,
            active_project,
            show_projects: false,
            new_project_name: String::new(),
            new_project_path: String::new(),
            project_error: None,
            task_rows: Vec::new(),
            show_tasks: false,
            task_detail: None,
            known_tags: Vec::new(),
            tag_filter: None,
            task_error: None,
            attach_pick: HashMap::new(),
            selected_task: None,
            last_link: Instant::now(),
            run_states: HashMap::new(),
            search: SearchState::default(),
            last_db_check: Instant::now(),
        };
        app.refresh();
        app.reload_tasks();
        if keyed {
            app.persist();
        }
        app
    }

    /// Reloads the session list for the agent and folder currently selected. Fleet names replace transcript names.
    pub(crate) fn refresh(&mut self) {
        let mut sessions = sessions::list_sessions(self.agent, &self.new_cwd);
        let names = self.db.session_names().unwrap_or_default();
        for s in &mut sessions {
            if let Some(name) = names.get(&(s.agent.key().to_string(), s.id.clone())) {
                s.name = name.clone();
            }
        }
        self.sessions = sessions;
    }

    /// Saves a Fleet name for a session. The transcript file is not changed.
    pub(crate) fn rename_session(&mut self, agent: Agent, session_id: &str, name: &str) {
        match self.db.set_session_name(agent.key(), session_id, name) {
            Ok(()) => {
                self.refresh();
                self.reload_tasks();
            }
            Err(e) => self.status = format!("Could not rename session: {e}"),
        }
    }
}

impl AgentApp {
    /// Re-reads the tasks every `DB_CHECK_EVERY`, so tasks the command line changes show up on their own.
    fn check_db_changes(&mut self, ctx: &egui::Context) {
        ctx.request_repaint_after(DB_CHECK_EVERY);
        if self.last_db_check.elapsed() >= DB_CHECK_EVERY {
            self.last_db_check = Instant::now();
            self.reload_tasks();
            self.poll_launch_requests();
        }
    }
}

impl eframe::App for AgentApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.start_active_tab();
        self.link_pending_sessions(ctx);
        self.poll_run_states(ctx);
        self.poll_search();
        self.check_db_changes(ctx);

        // Widgets only queue actions; they run after every panel has been drawn.
        let mut actions: Vec<Action> = Vec::new();
        ui::toolbar::show(ctx, self, &mut actions);
        ui::sidebar::show(ctx, self, &mut actions);
        ui::task_window::show(ctx, self, &mut actions);
        ui::task_detail::show(ctx, self, &mut actions);
        ui::project_window::show(ctx, self, &mut actions);
        ui::central::show(ctx, self, &mut actions);
        for action in actions {
            self.apply(action);
        }
    }
}
