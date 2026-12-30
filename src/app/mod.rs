//! Application state and the poll loop. Behavior lives in the submodules; drawing lives in `ui`.

mod action;
mod launch;
mod page;
mod projects;
mod runs;
mod sessions_load;
mod tabs;
mod tasks;

pub use action::Action;
pub use page::Page;
pub use tasks::{TaskDraft, TaskRow};
use tasks::PendingUndo;
use sessions_load::SessionLoad;

use crate::db::{Database, Project, ProjectSummary, PromptTemplate};
use crate::usage::UsageCache;
use crate::hooks::RunState;
use crate::paths::{app_dir, db_path, home_string, store_path};
use crate::search::SearchState;
use crate::sessions::{Agent, SessionInfo};
use crate::store;
use crate::tab::{Slot, Tab};
use crate::terminal::EmbeddedTerminal;
use crate::ui::terminal_view::{cell_w, CELL_H};
use rune::{KeyEvent, TextEdit, Tx};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Poll cadence while a terminal runs: output is read on its own thread and drawn on the next poll.
const TERMINAL_TICK: Duration = Duration::from_millis(33);
/// Poll cadence otherwise: run status, pending links, and the periodic database check.
const IDLE_TICK: Duration = Duration::from_millis(250);
/// How often the task list is re-read, so tasks changed by the command line appear on their own.
const DB_CHECK_EVERY: Duration = Duration::from_secs(2);

/// A session whose name is being edited in the sidebar.
pub struct Rename {
    pub agent: Agent,
    pub session_id: String,
    pub draft: TextEdit,
}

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
    /// Archived projects, shown under their own caption on the Projects page.
    pub(crate) archived_projects: Vec<Project>,
    /// Counts per project for the Projects page. Re-read when that page is shown.
    pub(crate) project_stats: HashMap<i64, ProjectSummary>,
    pub(crate) new_project_name: TextEdit,
    pub(crate) new_project_path: TextEdit,
    pub(crate) project_error: Option<String>,
    pub(crate) task_rows: Vec<TaskRow>,
    /// The page that fills the content area.
    pub(crate) page: Page,
    /// The task whose editor is open. Its edits stay here until Save.
    pub(crate) task_detail: Option<TaskDraft>,
    /// Tags used by any task, for the tag autocomplete.
    pub(crate) known_tags: Vec<String>,
    /// The tag the board shows. None shows every task.
    pub(crate) tag_filter: Option<String>,
    pub(crate) task_error: Option<String>,
    /// The task the sidebar is filtered to. None shows every session in the project folder.
    pub(crate) selected_task: Option<i64>,
    /// Whether the sidebar's task list is open.
    pub(crate) task_menu_open: bool,
    /// The session name being edited, if any.
    pub(crate) rename: Option<Rename>,
    pub(crate) search_text: TextEdit,
    pub(crate) search: SearchState,
    /// When pending new sessions were last checked for their transcript.
    pub(crate) last_link: Instant,
    /// Last state each open run reported, keyed by run key. Used to notice a run that needs the user.
    pub(crate) run_states: HashMap<String, RunState>,
    /// When run status files were last read.
    pub(crate) last_run_check: Instant,
    /// When the task list was last re-read from the database.
    pub(crate) last_db_check: Instant,
    /// Set when a tab opens or is shown, so the terminal takes the keyboard once it is live.
    pub(crate) focus_pending: bool,
    /// Width and height in points of the terminal area, from its last layout.
    pub(crate) term_area: (f32, f32),
    /// Run keys whose agent finished while its tab was not open. Cleared when the tab is opened.
    pub(crate) unseen: HashSet<String>,
    /// Context window use in percent, per run key, from the run's statusline. Missing when unknown.
    pub(crate) run_context: HashMap<String, u8>,
    /// The last task change the undo bar can reverse, if any.
    pub(crate) pending_undo: Option<PendingUndo>,
    /// The tab whose running agent is waiting for the user to confirm its close.
    pub(crate) pending_close: Option<usize>,
    /// Text in the board search box.
    pub(crate) board_search: TextEdit,
    /// Whether the command palette is open.
    pub(crate) palette_open: bool,
    /// Text typed into the command palette.
    pub(crate) palette_query: TextEdit,
    /// The row highlighted in the command palette.
    pub(crate) palette_index: usize,
    /// Saved prompt templates for task briefs. Re-read with the tasks.
    pub(crate) prompt_templates: Vec<PromptTemplate>,
    /// Token totals of transcripts, read in the background.
    pub(crate) usage: UsageCache,
    /// Width of the sidebar in points. The drag handle beside it changes this.
    pub(crate) sidebar_width: f32,
    /// True when the sidebar is collapsed to its icon rail.
    pub(crate) sidebar_collapsed: bool,
    /// The session list being read in the background, if a read is running.
    pub(crate) session_load: Option<SessionLoad>,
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
        let archived_projects = db.archived_projects().unwrap_or_default();
        let project_stats = db.project_summaries().unwrap_or_default();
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
            archived_projects,
            active_project,
            project_stats,
            new_project_name: TextEdit::new(""),
            new_project_path: TextEdit::new(""),
            project_error: None,
            task_rows: Vec::new(),
            page: Page::Sessions,
            task_detail: None,
            known_tags: Vec::new(),
            tag_filter: None,
            task_error: None,
            selected_task: None,
            task_menu_open: false,
            rename: None,
            search_text: TextEdit::new(""),
            search: SearchState::default(),
            last_link: Instant::now(),
            run_states: HashMap::new(),
            last_run_check: Instant::now(),
            last_db_check: Instant::now(),
            focus_pending: true,
            term_area: (0.0, 0.0),
            unseen: HashSet::new(),
            run_context: HashMap::new(),
            pending_undo: None,
            pending_close: None,
            board_search: TextEdit::new(""),
            palette_open: false,
            palette_query: TextEdit::new(""),
            palette_index: 0,
            prompt_templates: Vec::new(),
            usage: UsageCache::default(),
            sidebar_width: crate::ui::theme::SIDEBAR_W,
            sidebar_collapsed: false,
            session_load: None,
        };
        app.refresh();
        app.reload_tasks();
        if keyed {
            app.persist();
        }
        app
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

    /// Opens the name editor for a session, filled with its current name.
    pub(crate) fn start_rename(&mut self, agent: Agent, session_id: String, name: String) {
        self.rename = Some(Rename {
            agent,
            session_id,
            draft: TextEdit::new(name),
        });
    }

    /// Saves the name being edited and closes the editor.
    pub(crate) fn commit_rename(&mut self) {
        if let Some(r) = self.rename.take() {
            let name = r.draft.text.trim().to_string();
            self.rename_session(r.agent, &r.session_id, &name);
        }
    }

    /// Whether a dialog is over the window. Typed text and paste then go to the dialog, not the terminal.
    pub(crate) fn overlay_open(&self) -> bool {
        self.task_detail.is_some() || self.palette_open || self.pending_close.is_some()
    }

    /// The open tab's terminal, when its agent is running.
    pub(crate) fn active_terminal(&self) -> Option<&EmbeddedTerminal> {
        match self.active.and_then(|i| self.slots.get(i)) {
            Some(Slot::Live(term)) => Some(term),
            _ => None,
        }
    }

    pub(crate) fn active_terminal_mut(&mut self) -> Option<&mut EmbeddedTerminal> {
        match self.active.and_then(|i| self.slots.get_mut(i)) {
            Some(Slot::Live(term)) => Some(term),
            _ => None,
        }
    }

    /// Sends a key to the open agent. False when no agent runs or the key is not one it takes.
    pub(crate) fn terminal_key(&mut self, ev: &KeyEvent) -> bool {
        let ctrl_v = matches!(ev.key, rune::Key::Command('v')) && (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt;
        let Some(t) = self.active_terminal_mut() else {
            return false;
        };
        if ctrl_v {
            // An image on the clipboard is pasted here. Otherwise this returns false and the
            // window's paste sends the text.
            return match t.paste_clipboard_image() {
                Ok(pasted) => pasted,
                Err(e) => {
                    self.status = e;
                    false
                }
            };
        }
        t.key(&ev.key, ev.mods)
    }

    /// Right-click in the terminal: copies the selection if there is one, otherwise pastes the clipboard.
    pub(crate) fn terminal_context_click(&mut self, tx: &mut Tx) {
        let result = match self.active_terminal_mut() {
            Some(t) => match t.take_selection_text() {
                Some(text) => {
                    tx.copy(text);
                    Ok(())
                }
                None => t.paste_from_clipboard(),
            },
            None => Ok(()),
        };
        if let Err(e) = result {
            self.status = e;
        }
    }

    /// Pasted text goes to the agent, unless a dialog has the keyboard.
    pub(crate) fn paste_into_terminal(&mut self, text: &str) {
        if self.overlay_open() {
            return;
        }
        if let Some(t) = self.active_terminal_mut() {
            t.paste_text(text);
        }
    }

    /// Sizes the open agent's screen to the terminal area. Runs on every poll, so a terminal
    /// that starts or is shown later gets the same size. Returns true when the size changed.
    pub(crate) fn fit_terminal(&mut self) -> bool {
        let (width, height) = self.term_area;
        let rows = (height / CELL_H).floor().max(0.0) as u16;
        let cols = (width / cell_w()).floor().max(0.0) as u16;
        match self.active_terminal_mut() {
            Some(t) => {
                let before = t.size();
                t.resize(rows, cols);
                t.size() != before
            }
            None => false,
        }
    }

    fn any_live_terminal(&self) -> bool {
        self.slots.iter().any(|s| matches!(s, Slot::Live(_)))
    }

    /// Runs the periodic work and says whether anything visible changed, so the window redraws only then.
    /// Each call also schedules the next poll: fast while a terminal runs, slower otherwise.
    pub(crate) fn poll(&mut self, tx: &mut Tx) -> bool {
        let tick = if self.any_live_terminal() {
            TERMINAL_TICK
        } else {
            IDLE_TICK
        };
        tx.wake_after(tick);

        let mut changed = self.start_active_tab();
        changed |= self.fit_terminal();
        changed |= self.link_pending_sessions();
        changed |= self.poll_run_states();
        changed |= self.check_db_changes();
        changed |= self.tick_undo();
        changed |= self.poll_usage();
        changed |= self.poll_sessions();
        let searching = self.search.running;
        self.poll_search();
        changed |= searching;
        for slot in &self.slots {
            if let Slot::Live(term) = slot {
                changed |= term.take_dirty();
            }
        }
        if self.focus_pending && self.active_terminal().is_some() {
            tx.focus_when_shown("terminal", false);
            self.focus_pending = false;
        }
        changed
    }

    /// Re-reads the tasks every `DB_CHECK_EVERY`, so tasks the command line changes show up on their own.
    fn check_db_changes(&mut self) -> bool {
        if self.last_db_check.elapsed() < DB_CHECK_EVERY {
            return false;
        }
        self.last_db_check = Instant::now();
        self.reload_tasks();
        if self.page == Page::Projects {
            self.reload_project_stats();
        }
        self.poll_launch_requests();
        self.prompt_templates = self.db.prompt_templates().unwrap_or_default();
        true
    }
}

/// The poll hook the window runs. See `AgentApp::poll`.
pub fn poll(app: &mut AgentApp, _clock: f64, tx: &mut Tx) -> bool {
    app.poll(tx)
}
