//! Which page fills the content area beside the sidebar. Only one page shows at a time.

/// The page in the content area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    /// The open session's terminal, or the start view when no tab is open.
    Sessions,
    /// The Kanban board of the open project.
    Board,
    /// The saved projects, each with its counts, and an add form.
    Projects,
}
