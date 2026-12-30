//! Everything the UI can ask the app to do. Views attach these to presses; `apply` runs them.

use super::{AgentApp, Page};
use crate::db::Status;
use crate::sessions::Agent;
use crate::tab::Tab;

#[derive(Clone)]
pub enum Action {
    SetAgent(Agent),
    Refresh,
    New,
    Open(usize),
    Activate(usize),
    Close(usize),
    /// The user confirmed closing a running agent's tab.
    ConfirmClose(usize),
    /// The user backed out of closing a running agent's tab.
    CancelClose,
    Restart(usize),
    ShowSessions,
    ShowBoard,
    ShowProjects,
    AddProject,
    BrowseProjectFolder,
    OpenProject(usize),
    RemoveProject(usize),
    /// Pins a project, or unpins it when it is pinned.
    TogglePin(i64),
    /// Archives a project, or restores it when the flag is false.
    SetProjectArchived(i64, bool),
    /// Opens the editor for a new task in this column. Nothing is written until Create.
    NewTask(Status),
    SetStatus(i64, Status),
    /// Sets the status of the task being created. It is saved with the task.
    DraftStatus(Status),
    DeleteTask(i64),
    OpenTaskDetail(i64),
    CloseTaskDetail,
    SaveTaskDetail,
    /// Starts a new session under the task. It is linked once its transcript appears.
    NewTaskSession(i64),
    /// Links the session at this index in the sidebar list to the task.
    Attach(i64, usize),
    Unlink(i64, Agent, String),
    StartRename(Agent, String, String),
    CommitRename,
    CancelRename,
    OpenTab(Tab),
    SelectTask(Option<i64>),
    ToggleTaskMenu,
    /// Shows only the tasks with this tag on the board. None shows every task.
    FilterTag(Option<String>),
    /// Opens the folder dialog and adds the folder to the task being edited.
    PickDraftRepo,
    /// Removes the folder at this index from the task being edited.
    RemoveDraftRepo(usize),
    /// Completes the tag being typed with this name.
    PickTag(String),
    /// Enter in the tag field: completes the tag with the first suggestion, if any.
    SubmitTag,
    /// Searches the agent's past sessions for this text.
    SearchStart(String),
    SearchClear,
    /// Sends Esc to the agent in this tab. Declines a permission prompt or stops the current step.
    TabEscape(usize),
    /// Sends Ctrl+C to the agent in this tab, which interrupts its turn.
    TabInterrupt(usize),
    /// Reverses the last task delete or move while its undo bar shows.
    UndoPending,
    /// Clears the board search box.
    BoardSearchClear,
    /// Closes the command palette.
    PaletteClose,
    /// Shows the sidebar, or collapses it to its icon rail.
    ToggleSidebar,
    /// Runs the palette entry at this index of the current list.
    PalettePick(usize),
    /// Fills the task editor's brief from the template with this id.
    ApplyTemplate(i64),
    /// Saves the task editor's brief as a new template.
    SaveTemplate,
    /// Deletes the template with this id.
    DeleteTemplate(i64),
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
            Action::Close(i) => self.request_close(i),
            Action::ConfirmClose(i) => {
                self.pending_close = None;
                self.close_tab(i);
            }
            Action::CancelClose => self.pending_close = None,
            Action::Restart(i) => self.restart_tab(i),
            Action::ShowSessions => self.page = Page::Sessions,
            Action::ShowBoard => {
                self.page = Page::Board;
                self.task_error = None;
                self.reload_tasks();
            }
            Action::ShowProjects => self.show_projects_page(),
            Action::AddProject => self.add_project(),
            Action::BrowseProjectFolder => self.browse_project_folder(),
            Action::OpenProject(i) => self.open_project(i),
            Action::RemoveProject(i) => self.remove_project(i),
            Action::TogglePin(id) => self.toggle_pin(id),
            Action::SetProjectArchived(id, archived) => self.set_project_archived(id, archived),
            Action::NewTask(status) => self.open_new_task(status),
            Action::SetStatus(id, status) => self.set_status(id, status),
            Action::DraftStatus(status) => {
                if let Some(draft) = self.task_detail.as_mut() {
                    draft.status = status;
                }
            }
            Action::DeleteTask(id) => self.delete_task(id),
            Action::OpenTaskDetail(id) => self.open_task_detail(id),
            Action::CloseTaskDetail => self.task_detail = None,
            Action::SaveTaskDetail => self.save_task_detail(),
            Action::NewTaskSession(id) => self.new_task_session(id),
            Action::Attach(id, index) => self.attach_session(id, index),
            Action::Unlink(id, agent, session_id) => self.unlink_session(id, agent, &session_id),
            Action::StartRename(agent, session_id, name) => self.start_rename(agent, session_id, name),
            Action::CommitRename => self.commit_rename(),
            Action::CancelRename => self.rename = None,
            Action::OpenTab(tab) => self.open_tab(tab),
            Action::SelectTask(id) => {
                self.selected_task = id;
                self.task_menu_open = false;
            }
            Action::ToggleTaskMenu => self.task_menu_open = !self.task_menu_open,
            Action::FilterTag(tag) => self.tag_filter = tag,
            Action::PickDraftRepo => self.pick_draft_repo(),
            Action::RemoveDraftRepo(index) => self.remove_draft_repo(index),
            Action::PickTag(name) => self.pick_tag(&name),
            Action::SubmitTag => self.submit_tag(),
            Action::SearchStart(query) => self.start_search(query),
            Action::SearchClear => {
                self.search_text.clear();
                self.clear_search();
            }
            Action::TabEscape(i) => self.tab_escape(i),
            Action::TabInterrupt(i) => self.tab_interrupt(i),
            Action::UndoPending => self.undo_pending(),
            Action::BoardSearchClear => self.board_search.clear(),
            Action::PaletteClose => self.palette_open = false,
            Action::ToggleSidebar => self.sidebar_collapsed = !self.sidebar_collapsed,
            Action::PalettePick(i) => self.palette_pick(i),
            Action::ApplyTemplate(id) => self.apply_template(id),
            Action::SaveTemplate => self.save_template(),
            Action::DeleteTemplate(id) => self.delete_template(id),
        }
    }
}
