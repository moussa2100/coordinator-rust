//! Tasks of the open project: the board, the task editor, the sidebar filter, and task writes.

use super::AgentApp;
use crate::db::{Status, Task, TaskSession, TaskText};
use crate::sessions::Agent;
use crate::ui::tag_field;
use rune::TextEdit;
use std::time::{Duration, Instant};

/// How long the undo bar offers to reverse a task delete or move.
const UNDO_WINDOW: Duration = Duration::from_secs(5);

/// The last task change the undo bar can reverse. A delete reaches the database only when its window ends.
pub(crate) enum PendingUndo {
    /// The task is hidden from the board until the window ends, then it is deleted.
    Delete { task_id: i64, title: String, start: Instant },
    /// The task already has its new status. Undo moves it back to `from`.
    Move { task_id: i64, from: Status, to: Status, start: Instant },
}

impl PendingUndo {
    fn start(&self) -> Instant {
        match self {
            PendingUndo::Delete { start, .. } | PendingUndo::Move { start, .. } => *start,
        }
    }
}

/// A task with the sessions linked to it, cached so the views do not query the database every frame.
pub struct TaskRow {
    pub task: Task,
    pub sessions: Vec<TaskSession>,
}

/// The task editor's fields. Written to the database only when the user presses Save.
pub struct TaskDraft {
    /// None for a task that is not saved yet. Saving creates it in `status`.
    pub task_id: Option<i64>,
    pub status: Status,
    pub title: TextEdit,
    pub jira_ticket: TextEdit,
    /// Tags as typed, separated by commas.
    pub tags: TextEdit,
    pub description: TextEdit,
    pub brief: TextEdit,
    pub prompt: TextEdit,
    pub notes: TextEdit,
    /// Extra folders the task's sessions can read. Saved with the rest of the task.
    pub repos: Vec<String>,
}

impl TaskDraft {
    /// An empty editor for a task that is not saved yet.
    fn new_task(status: Status) -> Self {
        Self::from_parts(None, status, TaskText::default(), "", Vec::new())
    }

    fn from_parts(
        task_id: Option<i64>,
        status: Status,
        text: TaskText,
        tags: &str,
        repos: Vec<String>,
    ) -> Self {
        Self {
            task_id,
            status,
            title: TextEdit::new(text.title),
            jira_ticket: TextEdit::new(text.jira_ticket),
            tags: TextEdit::new(tags),
            description: TextEdit::new(text.description),
            brief: TextEdit::new(text.brief),
            prompt: TextEdit::new(text.prompt),
            notes: TextEdit::new(text.notes),
            repos,
        }
    }

    /// The text fields as the database stores them. The title is not trimmed here.
    fn text(&self) -> TaskText {
        TaskText {
            title: self.title.text.clone(),
            description: self.description.text.clone(),
            prompt: self.prompt.text.clone(),
            jira_ticket: self.jira_ticket.text.clone(),
            notes: self.notes.text.clone(),
            brief: self.brief.text.clone(),
        }
    }
}

impl AgentApp {
    /// Reloads the tasks of the open project, with the sessions linked to each. Fleet names replace link titles.
    pub(crate) fn reload_tasks(&mut self) {
        let Some(project_id) = self.active_project.as_ref().map(|p| p.id) else {
            self.task_rows.clear();
            self.selected_task = None;
            return;
        };
        let tasks = self.db.tasks(project_id).unwrap_or_default();
        let names = self.db.session_names().unwrap_or_default();
        self.known_tags = self.db.tag_names().unwrap_or_default();
        self.task_rows = tasks
            .into_iter()
            .map(|task| {
                let mut sessions = self.db.sessions_for_task(task.id).unwrap_or_default();
                for link in &mut sessions {
                    if let Some(name) = names.get(&(link.agent.clone(), link.session_id.clone())) {
                        link.title = name.clone();
                    }
                }
                TaskRow { task, sessions }
            })
            .collect();
        if self.selected_row().is_none() {
            self.selected_task = None;
        }
    }

    /// The task the sidebar is filtered to, if any.
    pub(crate) fn selected_row(&self) -> Option<&TaskRow> {
        let id = self.selected_task?;
        self.task_rows.iter().find(|r| r.task.id == id)
    }

    /// Opens the editor for a new task in the column `status`. Nothing is written until Create.
    pub(crate) fn open_new_task(&mut self, status: Status) {
        if self.active_project.is_none() {
            self.task_error = Some("Open a project before adding tasks.".to_string());
            return;
        }
        self.task_detail = Some(TaskDraft::new_task(status));
        self.task_error = None;
    }

    /// Opens the editor for a task, filled from its saved values.
    pub(crate) fn open_task_detail(&mut self, task_id: i64) {
        let Some(row) = self.task_rows.iter().find(|r| r.task.id == task_id) else {
            return;
        };
        let t = &row.task;
        let text = TaskText {
            title: t.title.clone(),
            description: t.description.clone(),
            prompt: t.prompt.clone(),
            jira_ticket: t.jira_ticket.clone(),
            notes: t.notes.clone(),
            brief: t.brief.clone(),
        };
        self.task_detail = Some(TaskDraft::from_parts(
            Some(task_id),
            t.status,
            text,
            &t.tags.join(", "),
            t.repos.clone(),
        ));
        self.task_error = None;
    }

    /// Writes the open task's fields, tags and folders, creating the task if it is new. A blank title is refused and nothing is written.
    pub(crate) fn save_task_detail(&mut self) {
        let Some(draft) = self.task_detail.as_ref() else {
            return;
        };
        let mut text = draft.text();
        text.title = text.title.trim().to_string();
        if text.title.is_empty() {
            self.task_error = Some("A task needs a title.".to_string());
            return;
        }
        let tags: Vec<String> = draft.tags.text.split(',').map(str::to_string).collect();
        let task_id = draft.task_id;
        let status = draft.status;
        let repos = draft.repos.clone();
        let project_id = self.active_project.as_ref().map(|p| p.id);
        let result = match (task_id, project_id) {
            (Some(id), _) => self
                .db
                .update_task_text(id, &text)
                .and_then(|()| self.db.set_task_tags(id, &tags))
                .and_then(|()| self.db.set_task_repos(id, &repos)),
            (None, Some(project_id)) => self
                .db
                .add_task(project_id, &text.title, status)
                .and_then(|id| {
                    self.db.update_task_text(id, &text)?;
                    self.db.set_task_tags(id, &tags)?;
                    self.db.set_task_repos(id, &repos)
                }),
            (None, None) => {
                self.task_error = Some("Open a project before adding tasks.".to_string());
                return;
            }
        };
        if result.is_ok() {
            match task_id {
                Some(id) => self.status = format!("Saved task #{id}"),
                None => {
                    self.status = "Created task".to_string();
                    self.task_detail = None;
                }
            }
        }
        self.finish_task_write(result, "save task");
    }

    /// Replaces the partly typed tag with `name` and starts the next tag.
    pub(crate) fn pick_tag(&mut self, name: &str) {
        let Some(draft) = self.task_detail.as_mut() else {
            return;
        };
        let next = tag_field::complete(&draft.tags.text, name);
        draft.tags.replace_text(next);
    }

    /// Enter in the tag field: completes the tag with the first matching known tag, if there is one.
    pub(crate) fn submit_tag(&mut self) {
        let Some(draft) = self.task_detail.as_ref() else {
            return;
        };
        let text = draft.tags.text.clone();
        let start = text.rfind(',').map_or(0, |i| i + 1);
        let typed = text[start..].trim().to_string();
        let found = tag_field::suggestions(&self.known_tags, &text[..start], &typed);
        if let Some(first) = found.first() {
            self.pick_tag(first);
        }
    }

    /// Links the sidebar session at `index` to a task. The same session can be linked to other tasks too.
    pub(crate) fn attach_session(&mut self, task_id: i64, index: usize) {
        let Some(s) = self.sessions.get(index).cloned() else {
            return;
        };
        match self
            .db
            .link_session(task_id, s.agent.key(), &s.id, &s.name, &s.cwd)
        {
            Ok(()) => {
                self.task_error = None;
                self.reload_tasks();
            }
            Err(e) => self.task_error = Some(format!("Could not attach session: {e}")),
        }
    }

    /// Moves the task to `status`. A move that changes the column can be undone for a few seconds.
    pub(crate) fn set_status(&mut self, task_id: i64, status: Status) {
        self.commit_pending();
        let from = self.task_rows.iter().find(|r| r.task.id == task_id).map(|r| r.task.status);
        let result = self.db.set_status(task_id, status);
        if result.is_ok() {
            if let Some(from) = from.filter(|from| *from != status) {
                self.pending_undo = Some(PendingUndo::Move {
                    task_id,
                    from,
                    to: status,
                    start: Instant::now(),
                });
            }
        }
        self.finish_task_write(result, "update task");
    }

    /// Hides the task and deletes it when the undo window ends. Its editor closes now. Its sessions are not deleted.
    pub(crate) fn delete_task(&mut self, task_id: i64) {
        self.commit_pending();
        if self.task_detail.as_ref().is_some_and(|d| d.task_id == Some(task_id)) {
            self.task_detail = None;
        }
        let title = self
            .task_rows
            .iter()
            .find(|r| r.task.id == task_id)
            .map(|r| r.task.title.clone())
            .unwrap_or_default();
        self.pending_undo = Some(PendingUndo::Delete { task_id, title, start: Instant::now() });
    }

    pub(crate) fn unlink_session(&mut self, task_id: i64, agent: Agent, session_id: &str) {
        let result = self.db.unlink_session(task_id, agent.key(), session_id);
        self.finish_task_write(result, "unlink session");
    }

    /// Opens the folder dialog and adds the chosen folder to the task being edited.
    pub(crate) fn pick_draft_repo(&mut self) {
        let Some(draft) = self.task_detail.as_mut() else {
            return;
        };
        let Some(path) = crate::folder_dialog::pick_folder() else {
            return;
        };
        let repo = path.display().to_string();
        if !draft.repos.iter().any(|r| r.trim() == repo.trim()) {
            draft.repos.push(repo);
        }
    }

    /// Removes the folder at `index` from the task being edited.
    pub(crate) fn remove_draft_repo(&mut self, index: usize) {
        let Some(draft) = self.task_detail.as_mut() else {
            return;
        };
        if index < draft.repos.len() {
            draft.repos.remove(index);
        }
    }

    /// The task whose delete is waiting for its undo window to end. The board hides it until then.
    pub(crate) fn pending_delete_id(&self) -> Option<i64> {
        match &self.pending_undo {
            Some(PendingUndo::Delete { task_id, .. }) => Some(*task_id),
            _ => None,
        }
    }

    /// The undo bar's text, or None when no change can be undone.
    pub(crate) fn undo_text(&self) -> Option<String> {
        match self.pending_undo.as_ref()? {
            PendingUndo::Delete { title, .. } => Some(format!("Deleted \"{title}\"")),
            PendingUndo::Move { to, .. } => Some(format!("Moved to {}", to.label())),
        }
    }

    /// Reverses the pending change. A move goes back to its old column. A delete is only cancelled, so the task stays.
    pub(crate) fn undo_pending(&mut self) {
        match self.pending_undo.take() {
            Some(PendingUndo::Move { task_id, from, .. }) => {
                let result = self.db.set_status(task_id, from);
                self.finish_task_write(result, "undo move");
            }
            Some(PendingUndo::Delete { .. }) | None => {}
        }
    }

    /// Ends the undo window once it has run out. Returns true when the undo bar changed.
    pub(crate) fn tick_undo(&mut self) -> bool {
        let expired = self
            .pending_undo
            .as_ref()
            .is_some_and(|p| p.start().elapsed() >= UNDO_WINDOW);
        if expired {
            self.commit_pending();
        }
        expired
    }

    /// Makes the pending change final. A pending delete is written to the database here.
    fn commit_pending(&mut self) {
        if let Some(PendingUndo::Delete { task_id, .. }) = self.pending_undo.take() {
            let result = self.db.delete_task(task_id);
            self.finish_task_write(result, "delete task");
        }
    }

    /// Shows a failed task write on the board or in the editor, then reloads the tasks either way.
    fn finish_task_write(&mut self, result: rusqlite::Result<()>, what: &str) {
        if let Err(e) = result {
            self.task_error = Some(format!("Could not {what}: {e}"));
        }
        self.reload_tasks();
    }
}
