//! Projects: saved folders, and the one open at a time that sets the working folder.

use super::{AgentApp, Page};
use crate::paths::home_string;
use std::path::Path;

impl AgentApp {
    /// Re-reads the project list and the counts shown on the Projects page.
    pub(crate) fn reload_projects(&mut self) {
        self.projects = self.db.projects().unwrap_or_default();
        self.archived_projects = self.db.archived_projects().unwrap_or_default();
        self.reload_project_stats();
    }

    /// Re-reads the task and session counts of every project.
    pub(crate) fn reload_project_stats(&mut self) {
        self.project_stats = self.db.project_summaries().unwrap_or_default();
    }

    /// Label for the current folder: the open project, or the home folder when none is open.
    pub(crate) fn project_label(&self) -> String {
        match &self.active_project {
            Some(p) => format!("{} · {}", p.name, p.path),
            None => format!("Home · {}", home_string()),
        }
    }

    /// Opens the Projects page with the current list and counts.
    pub(crate) fn show_projects_page(&mut self) {
        self.page = Page::Projects;
        self.project_error = None;
        self.reload_projects();
    }

    /// Makes a project the open one. Its folder becomes the default for new sessions,
    /// and the choice is saved so the next launch opens it. The project's board opens.
    pub(crate) fn open_project(&mut self, index: usize) {
        let Some(project) = self.projects.get(index).cloned() else {
            return;
        };
        self.status = match self.db.set_last_project(project.id) {
            Ok(()) => format!("Opened project {}.", project.name),
            Err(e) => format!("Could not save project choice: {e}"),
        };
        self.new_cwd = project.path.clone();
        self.active_project = Some(project);
        self.page = Page::Board;
        self.reload_tasks();
        self.refresh();
    }

    pub(crate) fn add_project(&mut self) {
        let name = self.new_project_name.text.trim().to_string();
        let path = self.new_project_path.text.trim().to_string();
        if let Some(problem) = self.project_problem(&name, &path) {
            self.project_error = Some(problem);
            return;
        }
        match self.db.add_project(&name, &path) {
            Ok(_) => {
                self.reload_projects();
                self.new_project_name.clear();
                self.new_project_path.clear();
                self.project_error = None;
            }
            Err(e) => self.project_error = Some(format!("Could not save project: {e}")),
        }
    }

    /// Fills the folder field from the system folder dialog. Cancelling leaves it unchanged.
    pub(crate) fn browse_project_folder(&mut self) {
        if let Some(path) = crate::folder_dialog::pick_folder() {
            self.new_project_path.replace_text(path.display().to_string());
            self.project_error = None;
        }
    }

    /// Removes a project from the list. Files on disk are not touched.
    pub(crate) fn remove_project(&mut self, index: usize) {
        let Some(project) = self.projects.get(index).cloned() else {
            return;
        };
        match self.db.remove_project(project.id) {
            Ok(()) => {
                self.reload_projects();
                if self.active_project.as_ref().is_some_and(|a| a.id == project.id) {
                    self.active_project = None;
                    self.new_cwd = home_string();
                    self.refresh();
                }
                self.reload_tasks();
                self.status = format!("Removed project {}.", project.name);
            }
            Err(e) => self.project_error = Some(format!("Could not remove project: {e}")),
        }
    }

    /// Pins a project, or unpins it when it is already pinned. Then re-reads the list.
    pub(crate) fn toggle_pin(&mut self, id: i64) {
        let pinned = self.projects.iter().any(|p| p.id == id && p.pinned);
        match self.db.set_project_pinned(id, !pinned) {
            Ok(()) => self.reload_projects(),
            Err(e) => self.project_error = Some(format!("Could not pin project: {e}")),
        }
    }

    /// Archives a project, or restores it when `archived` is false. Archiving the open project closes it, like removing it.
    pub(crate) fn set_project_archived(&mut self, id: i64, archived: bool) {
        match self.db.set_project_archived(id, archived) {
            Ok(()) => {
                self.reload_projects();
                if archived && self.active_project.as_ref().is_some_and(|a| a.id == id) {
                    self.active_project = None;
                    self.new_cwd = home_string();
                    self.refresh();
                }
                self.reload_tasks();
            }
            Err(e) => self.project_error = Some(format!("Could not update project: {e}")),
        }
    }

    /// The reason a project cannot be added, or None when it can.
    fn project_problem(&self, name: &str, path: &str) -> Option<String> {
        if name.is_empty() {
            Some("Enter a project name.".to_string())
        } else if path.is_empty() {
            Some("Enter a folder path.".to_string())
        } else if !Path::new(path).is_dir() {
            Some(format!("That folder does not exist: {path}"))
        } else if self.projects.iter().any(|p| p.path == path) {
            Some("A project already uses that folder.".to_string())
        } else {
            None
        }
    }
}
