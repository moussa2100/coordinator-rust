//! Everything the UI can ask the app to do. Widgets queue these; `apply` runs them after drawing.

use super::AgentApp;
use crate::db::Status;
use crate::sessions::Agent;
use crate::tab::Tab;

pub enum Action {
    SetAgent(Agent),
    Refresh,
    New,
    Open(usize),
    Activate(usize),
    Close(usize),
    Restart(usize),
    ShowProjects,
    AddProject,
    BrowseProjectFolder,
    OpenProject(usize),
    RemoveProject(usize),
    ShowTasks,
    /// Opens the editor for a new task in this column. Nothing is written until Create.
    NewTask(Status),
    SetStatus(i64, Status),
    DeleteTask(i64),
    OpenTaskDetail(i64),
    SaveTaskDetail,
    /// Starts a new session under the task. It is linked once its transcript appears.
    NewTaskSession(i64),
    /// Links the session at this index in the sidebar list to the task.
    Attach(i64, usize),
    Unlink(i64, Agent, String),
    RenameSession(Agent, String, String),
    OpenTab(Tab),
    SelectTask(Option<i64>),
    /// Shows only the tasks with this tag on the board. None shows every task.
    FilterTag(Option<String>),
    /// Opens the folder dialog and adds the folder to the task being edited.
    PickDraftRepo,
    /// Removes the folder at this index from the task being edited.
    RemoveDraftRepo(usize),
    /// Searches the agent's past sessions for this text.
    SearchStart(String),
    SearchClear,
}

impl AgentApp {
    pub(crate) fn apply(&mut self, action: Action) {
        match action {
            Action::SetAgent(agent) => {
                self.agent = agent;
                self.refresh();
            }
            Action::Refresh => {
                self.refresh();
                self.sync_new_sessions();
            }
            Action::New => self.new_session(),
            Action::Open(i) => self.open_session(i),
            Action::Activate(i) => self.activate_tab(i),
            Action::Close(i) => self.close_tab(i),
            Action::Restart(i) => self.restart_tab(i),
            Action::ShowProjects => self.show_projects_window(),
            Action::AddProject => self.add_project(),
            Action::BrowseProjectFolder => self.browse_project_folder(),
            Action::OpenProject(i) => self.open_project(i),
            Action::RemoveProject(i) => self.remove_project(i),
            Action::ShowTasks => self.show_tasks_window(),
            Action::NewTask(status) => self.open_new_task(status),
            Action::SetStatus(id, status) => self.set_status(id, status),
            Action::DeleteTask(id) => self.delete_task(id),
            Action::OpenTaskDetail(id) => self.open_task_detail(id),
            Action::SaveTaskDetail => self.save_task_detail(),
            Action::NewTaskSession(id) => self.new_task_session(id),
            Action::Attach(id, index) => self.attach_session(id, index),
            Action::Unlink(id, agent, session_id) => self.unlink_session(id, agent, &session_id),
            Action::RenameSession(agent, session_id, name) => {
                self.rename_session(agent, &session_id, &name)
            }
            Action::OpenTab(tab) => self.open_tab(tab),
            Action::SelectTask(id) => self.selected_task = id,
            Action::FilterTag(tag) => self.tag_filter = tag,
            Action::PickDraftRepo => self.pick_draft_repo(),
            Action::RemoveDraftRepo(index) => self.remove_draft_repo(index),
            Action::SearchStart(query) => self.start_search(query),
            Action::SearchClear => self.clear_search(),
        }
    }
}
