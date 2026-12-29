//! Tasks of the open project: the board, the task detail editor, the sidebar filter, and task writes.

use super::AgentApp;
use crate::db::{Status, Task, TaskSession, TaskText};
use crate::sessions::Agent;

/// A task with the sessions linked to it, cached so the windows do not query the database every frame.
pub struct TaskRow {
    pub task: Task,
    pub sessions: Vec<TaskSession>,
}

/// The task editor's text. Written to the database only when the user presses Save.
#[derive(Clone, Debug)]
pub struct TaskDraft {
    /// None for a task that is not saved yet. Saving creates it in `status`.
    pub task_id: Option<i64>,
    pub status: Status,
    pub text: TaskText,
    /// Tags as typed, separated by commas.
    pub tags: String,
    /// Extra folders the task's sessions can read. Saved with the rest of the task.
    pub repos: Vec<String>,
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

    pub(crate) fn show_tasks_window(&mut self) {
        self.show_tasks = true;
        self.task_error = None;
        self.reload_tasks();
    }

    /// Opens the editor for a new task in the column `status`. Nothing is written until Create.
    pub(crate) fn open_new_task(&mut self, status: Status) {
        if self.active_project.is_none() {
            self.task_error = Some("Open a project before adding tasks.".to_string());
            return;
        }
        self.task_detail = Some(TaskDraft {
            task_id: None,
            status,
            text: TaskText::default(),
            tags: String::new(),
            repos: Vec::new(),
        });
        self.task_error = None;
    }

    /// Opens the detail editor for a task, filled from its saved values.
    pub(crate) fn open_task_detail(&mut self, task_id: i64) {
        let Some(row) = self.task_rows.iter().find(|r| r.task.id == task_id) else {
            return;
        };
        let t = &row.task;
        self.task_detail = Some(TaskDraft {
            task_id: Some(task_id),
            status: t.status,
            text: TaskText {
                title: t.title.clone(),
                description: t.description.clone(),
                prompt: t.prompt.clone(),
                jira_ticket: t.jira_ticket.clone(),
                notes: t.notes.clone(),
                brief: t.brief.clone(),
            },
            tags: t.tags.join(", "),
            repos: t.repos.clone(),
        });
        self.task_error = None;
    }

    /// Writes the open task's fields, tags and folders, creating the task if it is new. A blank title is refused and nothing is written.
    pub(crate) fn save_task_detail(&mut self) {
        let Some(draft) = self.task_detail.clone() else {
            return;
        };
        let mut text = draft.text;
        text.title = text.title.trim().to_string();
        if text.title.is_empty() {
            self.task_error = Some("A task needs a title.".to_string());
            return;
        }
        let tags: Vec<String> = draft.tags.split(',').map(str::to_string).collect();
        let project_id = self.active_project.as_ref().map(|p| p.id);
        let result = match (draft.task_id, project_id) {
            (Some(id), _) => self
                .db
                .update_task_text(id, &text)
                .and_then(|()| self.db.set_task_tags(id, &tags))
                .and_then(|()| self.db.set_task_repos(id, &draft.repos)),
            (None, Some(project_id)) => self
                .db
                .add_task(project_id, &text.title, draft.status)
                .and_then(|id| {
                    self.db.update_task_text(id, &text)?;
                    self.db.set_task_tags(id, &tags)?;
                    self.db.set_task_repos(id, &draft.repos)
                }),
            (None, None) => {
                self.task_error = Some("Open a project before adding tasks.".to_string());
                return;
            }
        };
        if result.is_ok() {
            match draft.task_id {
                Some(id) => self.status = format!("Saved task #{id}"),
                None => {
                    self.status = "Created task".to_string();
                    self.task_detail = None;
                }
            }
        }
        self.finish_task_write(result, "save task");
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

    pub(crate) fn set_status(&mut self, task_id: i64, status: Status) {
        let result = self.db.set_status(task_id, status);
        self.finish_task_write(result, "update task");
    }

    /// Deletes the task and its links. The sessions themselves are not deleted.
    pub(crate) fn delete_task(&mut self, task_id: i64) {
        self.attach_pick.remove(&task_id);
        if self.task_detail.as_ref().is_some_and(|d| d.task_id == Some(task_id)) {
            self.task_detail = None;
        }
        let result = self.db.delete_task(task_id);
        self.finish_task_write(result, "delete task");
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

    /// Shows a failed task write in the Tasks window, then reloads the tasks either way.
    fn finish_task_write(&mut self, result: rusqlite::Result<()>, what: &str) {
        if let Err(e) = result {
            self.task_error = Some(format!("Could not {what}: {e}"));
        }
        self.reload_tasks();
    }
}
