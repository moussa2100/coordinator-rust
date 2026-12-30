//! SQLite storage for projects, tasks, tags, task-session links, and the last opened project.

use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub path: String,
    /// Pinned projects are listed first.
    pub pinned: bool,
    /// Archived projects leave the main list but keep their tasks.
    pub archived: bool,
}

/// Counts for one project: its tasks by status, and the sessions linked to them.
/// Built by `Database::project_summaries`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProjectSummary {
    /// Task counts, in the order of `Status::ALL`.
    tasks: [usize; 5],
    /// Sessions linked to the project's tasks. A session linked to two tasks counts once.
    pub sessions: usize,
}

impl ProjectSummary {
    /// The position of a status in `tasks`.
    fn slot(status: Status) -> usize {
        Status::ALL.iter().position(|s| *s == status).unwrap_or(0)
    }

    /// How many of the project's tasks have this status.
    pub fn count(&self, status: Status) -> usize {
        self.tasks[Self::slot(status)]
    }

    /// How many tasks the project has, whatever their status.
    pub fn total(&self) -> usize {
        self.tasks.iter().sum()
    }
}

/// Task status. It changes only when the user moves a task, never from session activity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Planned,
    Todo,
    InProgress,
    Canceled,
    Done,
}

impl Status {
    /// Board columns, left to right.
    pub const ALL: [Status; 5] = [
        Status::Planned,
        Status::Todo,
        Status::InProgress,
        Status::Canceled,
        Status::Done,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Status::Planned => "Planned",
            Status::Todo => "To do",
            Status::InProgress => "In progress",
            Status::Canceled => "Canceled",
            Status::Done => "Done",
        }
    }

    /// The status `delta` columns away, stopping at the first and last column.
    pub fn shift(self, delta: i32) -> Status {
        let last = Status::ALL.len() as i32 - 1;
        let i = Status::ALL.iter().position(|s| *s == self).unwrap_or(0) as i32;
        Status::ALL[(i + delta).clamp(0, last) as usize]
    }

    pub(crate) fn as_db(self) -> &'static str {
        match self {
            Status::Planned => "planned",
            Status::Todo => "todo",
            Status::InProgress => "in_progress",
            Status::Canceled => "canceled",
            Status::Done => "done",
        }
    }

    /// Unknown values read as To do. "doing" is the name the first version used for In progress.
    fn from_db(value: &str) -> Status {
        match value {
            "planned" => Status::Planned,
            "in_progress" | "doing" => Status::InProgress,
            "canceled" => Status::Canceled,
            "done" => Status::Done,
            _ => Status::Todo,
        }
    }

    /// The status with this stored key ("todo", "in_progress", ...). None for any other text.
    pub fn from_key(value: &str) -> Option<Status> {
        Status::ALL.into_iter().find(|s| s.as_db() == value)
    }
}

/// A task. `id` is the number shown as #id.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub status: Status,
    pub description: String,
    pub prompt: String,
    pub jira_ticket: String,
    pub notes: String,
    /// Context brief sent to every session started under this task.
    pub brief: String,
    /// Folders the task's sessions can read, besides the project folder. In the order added.
    pub repos: Vec<String>,
    /// Tag names, alphabetical.
    pub tags: Vec<String>,
}

/// The text fields of a task. Status, tags and sessions have their own writes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaskText {
    pub title: String,
    pub description: String,
    pub prompt: String,
    pub jira_ticket: String,
    pub notes: String,
    pub brief: String,
}

/// A session linked to a task. `agent` is the stored key: "omp", "pi", or "claude".
#[derive(Clone, Debug, PartialEq)]
pub struct TaskSession {
    pub agent: String,
    pub session_id: String,
    pub title: String,
    pub cwd: String,
}

/// A brief the user saved to reuse. Applying it copies its body into a task's brief.
#[derive(Clone, Debug)]
pub struct PromptTemplate {
    pub id: i64,
    pub name: String,
    pub body: String,
}

/// A session the command line asked for under a task. The app takes it and opens the tab.
#[derive(Clone, Debug, PartialEq)]
pub struct LaunchRequest {
    pub task_id: i64,
    /// Stored agent key, such as "claude".
    pub agent: String,
    pub cwd: String,
}

pub struct Database {
    conn: Connection,
}

const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS projects (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        path TEXT NOT NULL UNIQUE,
        created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
    );
    CREATE TABLE IF NOT EXISTS app_state (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS tasks (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        title TEXT NOT NULL,
        status TEXT NOT NULL DEFAULT 'todo',
        created_at INTEGER NOT NULL DEFAULT (strftime('%s', 'now'))
    );
    CREATE INDEX IF NOT EXISTS tasks_by_project ON tasks(project_id);
    -- One row per (task, session). A session can appear under several tasks.
    CREATE TABLE IF NOT EXISTS task_sessions (
        task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        agent TEXT NOT NULL,
        session_id TEXT NOT NULL,
        title TEXT NOT NULL,
        cwd TEXT NOT NULL,
        PRIMARY KEY (task_id, agent, session_id)
    );
    -- A name the user gave a session in Fleet. The transcript file itself is not changed.
    CREATE TABLE IF NOT EXISTS session_names (
        agent TEXT NOT NULL,
        session_id TEXT NOT NULL,
        name TEXT NOT NULL,
        PRIMARY KEY (agent, session_id)
    );
";

/// Schema changes after the first release, in order. Each runs once, in its own transaction.
/// `PRAGMA user_version` records how many have run, so an ALTER is never repeated.
const MIGRATIONS: [&str; 4] = ["
    ALTER TABLE tasks ADD COLUMN description TEXT NOT NULL DEFAULT '';
    ALTER TABLE tasks ADD COLUMN prompt TEXT NOT NULL DEFAULT '';
    ALTER TABLE tasks ADD COLUMN jira_ticket TEXT NOT NULL DEFAULT '';
    ALTER TABLE tasks ADD COLUMN notes TEXT NOT NULL DEFAULT '';
    CREATE TABLE IF NOT EXISTS tags (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL UNIQUE COLLATE NOCASE
    );
    CREATE TABLE IF NOT EXISTS task_tags (
        task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        tag_id INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
        PRIMARY KEY (task_id, tag_id)
    );
", "
    ALTER TABLE tasks ADD COLUMN brief TEXT NOT NULL DEFAULT '';
    -- Extra folders a task's sessions can read, besides the project folder.
    CREATE TABLE IF NOT EXISTS task_repos (
        task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        path TEXT NOT NULL,
        PRIMARY KEY (task_id, path)
    );
    -- Sessions requested from the command line. The app takes each one and opens its tab.
    CREATE TABLE IF NOT EXISTS launch_requests (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
        agent TEXT NOT NULL,
        cwd TEXT NOT NULL
    );
",
    "
    -- Brief texts the user saved to reuse. Applying one copies its body into a task's brief.
    CREATE TABLE IF NOT EXISTS prompt_templates (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        body TEXT NOT NULL
    );
", "
    -- Pinned projects are listed first. Archived projects leave the main list.
    ALTER TABLE projects ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE projects ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
"];

impl Database {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        Self::init(Connection::open(path)?)
    }

    /// A database that lives only in memory. Used when the file cannot be opened.
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> rusqlite::Result<Self> {
        // Off by default in SQLite. Needed so deleting a project removes its tasks.
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        // Write-ahead log: readers do not block the writer, so the app and the command line can share the file.
        conn.pragma_update(None, "journal_mode", "WAL")?;
        // The app and the command line can write at the same time; wait instead of failing.
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(SCHEMA)?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    /// The projects that are not archived. Pinned ones first, then by name.
    pub fn projects(&self) -> rusqlite::Result<Vec<Project>> {
        self.list_projects(false)
    }

    /// The archived projects, pinned first, then by name.
    pub fn archived_projects(&self) -> rusqlite::Result<Vec<Project>> {
        self.list_projects(true)
    }

    /// Reads the projects with this archived flag, in list order.
    fn list_projects(&self, archived: bool) -> rusqlite::Result<Vec<Project>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, path, pinned, archived FROM projects WHERE archived = ?1 ORDER BY pinned DESC, name COLLATE NOCASE, id",
        )?;
        let rows = stmt.query_map(params![archived], |r| {
            Ok(Project {
                id: r.get(0)?,
                name: r.get(1)?,
                path: r.get(2)?,
                pinned: r.get(3)?,
                archived: r.get(4)?,
            })
        })?;
        rows.collect()
    }

    /// Pins or unpins a project.
    pub fn set_project_pinned(&self, id: i64, pinned: bool) -> rusqlite::Result<()> {
        self.conn
            .execute("UPDATE projects SET pinned = ?1 WHERE id = ?2", params![pinned, id])?;
        Ok(())
    }

    /// Archives a project, or restores it when `archived` is false. Its tasks are kept either way.
    pub fn set_project_archived(&self, id: i64, archived: bool) -> rusqlite::Result<()> {
        self.conn
            .execute("UPDATE projects SET archived = ?1 WHERE id = ?2", params![archived, id])?;
        Ok(())
    }

    pub fn add_project(&self, name: &str, path: &str) -> rusqlite::Result<Project> {
        self.conn.execute(
            "INSERT INTO projects (name, path) VALUES (?1, ?2)",
            params![name, path],
        )?;
        Ok(Project {
            id: self.conn.last_insert_rowid(),
            name: name.to_string(),
            path: path.to_string(),
            pinned: false,
            archived: false,
        })
    }

    /// Removes the project, its tasks, and their session links. Files on disk are not touched.
    /// If this project was the last one opened, the remembered choice is cleared too.
    pub fn remove_project(&self, id: i64) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM projects WHERE id = ?1", params![id])?;
        self.conn.execute(
            "DELETE FROM app_state WHERE key = 'last_project_id' AND value = ?1",
            params![id.to_string()],
        )?;
        Ok(())
    }

    pub fn set_last_project(&self, id: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO app_state (key, value) VALUES ('last_project_id', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![id.to_string()],
        )?;
        Ok(())
    }

    /// The id of the project opened last, if one is remembered.
    pub fn last_project_id(&self) -> rusqlite::Result<Option<i64>> {
        let value: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM app_state WHERE key = 'last_project_id'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(value.and_then(|v| v.parse().ok()))
    }

    /// Task counts by status and linked session counts, for each project that has either.
    /// A project with neither is missing from the map.
    pub fn project_summaries(&self) -> rusqlite::Result<HashMap<i64, ProjectSummary>> {
        let mut out: HashMap<i64, ProjectSummary> = HashMap::new();
        let mut stmt = self
            .conn
            .prepare("SELECT project_id, status, COUNT(*) FROM tasks GROUP BY project_id, status")?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
        })?;
        for row in rows {
            let (project_id, status, n) = row?;
            let slot = ProjectSummary::slot(Status::from_db(&status));
            out.entry(project_id).or_default().tasks[slot] += n as usize;
        }
        let mut stmt = self.conn.prepare(
            "SELECT t.project_id, COUNT(DISTINCT ts.agent || ':' || ts.session_id)
             FROM task_sessions ts JOIN tasks t ON t.id = ts.task_id
             GROUP BY t.project_id",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (project_id, n) = row?;
            out.entry(project_id).or_default().sessions = n as usize;
        }
        Ok(out)
    }

    pub fn tasks(&self, project_id: i64) -> rusqlite::Result<Vec<Task>> {
        let mut tags = self.task_tags(project_id)?;
        let mut repos = self.task_repo_paths(project_id)?;
        let mut stmt = self.conn.prepare(
            "SELECT id, title, status, description, prompt, jira_ticket, notes, brief
             FROM tasks WHERE project_id = ?1 ORDER BY id",
        )?;
        let rows = stmt.query_map(params![project_id], |r| {
            let id: i64 = r.get(0)?;
            let status: String = r.get(2)?;
            Ok(Task {
                id,
                title: r.get(1)?,
                status: Status::from_db(&status),
                description: r.get(3)?,
                prompt: r.get(4)?,
                jira_ticket: r.get(5)?,
                notes: r.get(6)?,
                brief: r.get(7)?,
                repos: repos.remove(&id).unwrap_or_default(),
                tags: tags.remove(&id).unwrap_or_default(),
            })
        })?;
        rows.collect()
    }

    /// Tag names of each task in a project, alphabetical.
    fn task_tags(&self, project_id: i64) -> rusqlite::Result<HashMap<i64, Vec<String>>> {
        let mut stmt = self.conn.prepare(
            "SELECT tt.task_id, g.name FROM task_tags tt
             JOIN tags g ON g.id = tt.tag_id
             JOIN tasks t ON t.id = tt.task_id
             WHERE t.project_id = ?1
             ORDER BY g.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map(params![project_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut map: HashMap<i64, Vec<String>> = HashMap::new();
        for row in rows {
            let (task_id, name) = row?;
            map.entry(task_id).or_default().push(name);
        }
        Ok(map)
    }

    /// Extra folders of each task in a project, in the order they were added.
    fn task_repo_paths(&self, project_id: i64) -> rusqlite::Result<HashMap<i64, Vec<String>>> {
        let mut stmt = self.conn.prepare(
            "SELECT r.task_id, r.path FROM task_repos r
             JOIN tasks t ON t.id = r.task_id
             WHERE t.project_id = ?1
             ORDER BY r.rowid",
        )?;
        let rows = stmt.query_map(params![project_id], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut map: HashMap<i64, Vec<String>> = HashMap::new();
        for row in rows {
            let (task_id, path) = row?;
            map.entry(task_id).or_default().push(path);
        }
        Ok(map)
    }

    /// One task by id, with its tags and folders. None when there is no such task.
    pub fn task(&self, task_id: i64) -> rusqlite::Result<Option<Task>> {
        let project_id: Option<i64> = self
            .conn
            .query_row(
                "SELECT project_id FROM tasks WHERE id = ?1",
                params![task_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(project_id) = project_id else {
            return Ok(None);
        };
        Ok(self.tasks(project_id)?.into_iter().find(|t| t.id == task_id))
    }

    /// The folder of the project a task belongs to. None when there is no such task.
    pub fn task_project_folder(&self, task_id: i64) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT p.path FROM tasks t JOIN projects p ON p.id = t.project_id WHERE t.id = ?1",
                params![task_id],
                |r| r.get(0),
            )
            .optional()
    }

    /// Replaces a task's extra folders. Blank and repeated paths are dropped; the order given is kept.
    pub fn set_task_repos(&self, task_id: i64, paths: &[String]) -> rusqlite::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM task_repos WHERE task_id = ?1", params![task_id])?;
        let mut seen: Vec<&str> = Vec::new();
        for path in paths.iter().map(|p| p.trim()).filter(|p| !p.is_empty()) {
            if seen.contains(&path) {
                continue;
            }
            seen.push(path);
            tx.execute(
                "INSERT INTO task_repos (task_id, path) VALUES (?1, ?2)",
                params![task_id, path],
            )?;
        }
        tx.commit()
    }

    /// Queues a request to start a session under a task. The app opens it on its next check.
    pub fn add_launch_request(&self, task_id: i64, agent: &str, cwd: &str) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO launch_requests (task_id, agent, cwd) VALUES (?1, ?2, ?3)",
            params![task_id, agent, cwd],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Takes every queued launch request, oldest first. Each one is removed as it is read.
    pub fn take_launch_requests(&self) -> rusqlite::Result<Vec<LaunchRequest>> {
        let tx = self.conn.unchecked_transaction()?;
        let rows: Vec<(i64, LaunchRequest)> = {
            let mut stmt = tx.prepare("SELECT id, task_id, agent, cwd FROM launch_requests ORDER BY id")?;
            let mapped = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    LaunchRequest {
                        task_id: r.get(1)?,
                        agent: r.get(2)?,
                        cwd: r.get(3)?,
                    },
                ))
            })?;
            mapped.collect::<rusqlite::Result<_>>()?
        };
        let mut taken = Vec::with_capacity(rows.len());
        for (id, request) in rows {
            tx.execute("DELETE FROM launch_requests WHERE id = ?1", params![id])?;
            taken.push(request);
        }
        tx.commit()?;
        Ok(taken)
    }

    /// Names of the tags used by at least one task, alphabetical. Feeds the tag autocomplete.
    pub fn tag_names(&self) -> rusqlite::Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT g.name FROM tags g
             JOIN task_tags tt ON tt.tag_id = g.id
             ORDER BY g.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect()
    }

    pub fn add_task(&self, project_id: i64, title: &str, status: Status) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO tasks (project_id, title, status) VALUES (?1, ?2, ?3)",
            params![project_id, title, status.as_db()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_task_text(&self, task_id: i64, text: &TaskText) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE tasks SET title = ?1, description = ?2, prompt = ?3, jira_ticket = ?4, notes = ?5, brief = ?6
             WHERE id = ?7",
            params![
                text.title,
                text.description,
                text.prompt,
                text.jira_ticket,
                text.notes,
                text.brief,
                task_id
            ],
        )?;
        Ok(())
    }

    /// Replaces a task's tags. Names are trimmed; blanks and repeats (ignoring case) are dropped.
    /// A tag keeps the spelling it was first saved with, so tags are shared across tasks.
    pub fn set_task_tags(&self, task_id: i64, names: &[String]) -> rusqlite::Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM task_tags WHERE task_id = ?1", params![task_id])?;
        let mut seen: Vec<&str> = Vec::new();
        for name in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            if seen.iter().any(|s| s.eq_ignore_ascii_case(name)) {
                continue;
            }
            seen.push(name);
            tx.execute("INSERT OR IGNORE INTO tags (name) VALUES (?1)", params![name])?;
            tx.execute(
                "INSERT OR IGNORE INTO task_tags (task_id, tag_id)
                 SELECT ?1, id FROM tags WHERE name = ?2",
                params![task_id, name],
            )?;
        }
        tx.commit()
    }

    pub fn set_status(&self, task_id: i64, status: Status) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE tasks SET status = ?1 WHERE id = ?2",
            params![status.as_db(), task_id],
        )?;
        Ok(())
    }

    /// Deletes the task and its links. The sessions themselves are not deleted.
    pub fn delete_task(&self, task_id: i64) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM tasks WHERE id = ?1", params![task_id])?;
        Ok(())
    }

    /// Sessions linked to one task, in the order they were linked.
    pub fn sessions_for_task(&self, task_id: i64) -> rusqlite::Result<Vec<TaskSession>> {
        let mut stmt = self.conn.prepare(
            "SELECT agent, session_id, title, cwd FROM task_sessions WHERE task_id = ?1 ORDER BY rowid",
        )?;
        let rows = stmt.query_map(params![task_id], |r| {
            Ok(TaskSession {
                agent: r.get(0)?,
                session_id: r.get(1)?,
                title: r.get(2)?,
                cwd: r.get(3)?,
            })
        })?;
        rows.collect()
    }

    /// Links a session to a task. Linking the same session to the same task again does nothing.
    pub fn link_session(
        &self,
        task_id: i64,
        agent: &str,
        session_id: &str,
        title: &str,
        cwd: &str,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO task_sessions (task_id, agent, session_id, title, cwd)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![task_id, agent, session_id, title, cwd],
        )?;
        Ok(())
    }

    pub fn unlink_session(
        &self,
        task_id: i64,
        agent: &str,
        session_id: &str,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "DELETE FROM task_sessions WHERE task_id = ?1 AND agent = ?2 AND session_id = ?3",
            params![task_id, agent, session_id],
        )?;
        Ok(())
    }

    /// Sets the Fleet name of a session. An empty name removes it, so the transcript's name shows again.
    pub fn set_session_name(
        &self,
        agent: &str,
        session_id: &str,
        name: &str,
    ) -> rusqlite::Result<()> {
        let name = name.trim();
        if name.is_empty() {
            self.conn.execute(
                "DELETE FROM session_names WHERE agent = ?1 AND session_id = ?2",
                params![agent, session_id],
            )?;
        } else {
            self.conn.execute(
                "INSERT INTO session_names (agent, session_id, name) VALUES (?1, ?2, ?3)
                 ON CONFLICT (agent, session_id) DO UPDATE SET name = excluded.name",
                params![agent, session_id, name],
            )?;
        }
        Ok(())
    }

    /// All Fleet session names, keyed by (agent key, session id).
    pub fn session_names(&self) -> rusqlite::Result<HashMap<(String, String), String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT agent, session_id, name FROM session_names")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                (r.get::<_, String>(0)?, r.get::<_, String>(1)?),
                r.get::<_, String>(2)?,
            ))
        })?;
        rows.collect()
    }

    /// Every saved prompt template, oldest first.
    pub fn prompt_templates(&self) -> rusqlite::Result<Vec<PromptTemplate>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, body FROM prompt_templates ORDER BY id")?;
        let rows = stmt.query_map([], |r| {
            Ok(PromptTemplate {
                id: r.get(0)?,
                name: r.get(1)?,
                body: r.get(2)?,
            })
        })?;
        rows.collect()
    }

    /// Saves a new prompt template.
    pub fn add_prompt_template(&self, name: &str, body: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO prompt_templates (name, body) VALUES (?1, ?2)",
            params![name, body],
        )?;
        Ok(())
    }

    /// Deletes a prompt template. Tasks are not changed.
    pub fn delete_prompt_template(&self, id: i64) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM prompt_templates WHERE id = ?1", params![id])?;
        Ok(())
    }
}

/// Runs the migrations this database has not applied yet.
fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    let applied: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(applied as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_round_trip() {
        let db = Database::in_memory().unwrap();
        assert!(db.projects().unwrap().is_empty());
        assert_eq!(db.last_project_id().unwrap(), None);

        let a = db.add_project("Alpha", "C:/a").unwrap();
        let b = db.add_project("beta", "C:/b").unwrap();
        let names: Vec<String> = db.projects().unwrap().into_iter().map(|p| p.name).collect();
        assert_eq!(names, vec!["Alpha".to_string(), "beta".to_string()]);

        db.set_last_project(b.id).unwrap();
        assert_eq!(db.last_project_id().unwrap(), Some(b.id));
        db.set_last_project(a.id).unwrap();
        assert_eq!(db.last_project_id().unwrap(), Some(a.id));

        db.remove_project(a.id).unwrap();
        assert_eq!(db.projects().unwrap().len(), 1);
        assert_eq!(db.last_project_id().unwrap(), None);
    }

    #[test]
    fn duplicate_path_is_rejected() {
        let db = Database::in_memory().unwrap();
        db.add_project("one", "C:/same").unwrap();
        assert!(db.add_project("two", "C:/same").is_err());
    }

    #[test]
    fn data_survives_reopen() {
        let path = std::env::temp_dir().join(format!("fleet-test-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            let db = Database::open(&path).unwrap();
            let p = db.add_project("Saved", "C:/saved").unwrap();
            db.set_last_project(p.id).unwrap();
        }
        let db = Database::open(&path).unwrap();
        let projects = db.projects().unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(db.last_project_id().unwrap(), Some(projects[0].id));
        drop(db);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn task_sessions_link_to_many_tasks_and_cascade() {
        let db = Database::in_memory().unwrap();
        let p = db.add_project("P", "C:/p").unwrap();
        let t1 = db.add_task(p.id, "first", Status::Todo).unwrap();
        let t2 = db.add_task(p.id, "second", Status::Todo).unwrap();

        db.link_session(t1, "pi", "s1", "Title", "C:/p").unwrap();
        db.link_session(t2, "pi", "s1", "Title", "C:/p").unwrap();
        db.link_session(t2, "pi", "s1", "Title", "C:/p").unwrap();
        assert_eq!(db.sessions_for_task(t1).unwrap().len(), 1);
        assert_eq!(db.sessions_for_task(t2).unwrap().len(), 1);

        db.set_status(t1, Status::Done).unwrap();
        assert_eq!(db.tasks(p.id).unwrap()[0].status, Status::Done);
        assert_eq!(db.tasks(p.id).unwrap()[1].status, Status::Todo);

        db.unlink_session(t2, "pi", "s1").unwrap();
        assert!(db.sessions_for_task(t2).unwrap().is_empty());
        assert_eq!(db.sessions_for_task(t1).unwrap().len(), 1);

        db.remove_project(p.id).unwrap();
        assert!(db.tasks(p.id).unwrap().is_empty());
        assert!(db.sessions_for_task(t1).unwrap().is_empty());
    }

    #[test]
    fn task_fields_and_tags_round_trip() {
        let db = Database::in_memory().unwrap();
        let p = db.add_project("P", "C:/p").unwrap();
        let t = db.add_task(p.id, "ship it", Status::Planned).unwrap();
        db.update_task_text(
            t,
            &TaskText {
                title: "ship it".into(),
                description: "why".into(),
                prompt: "do x".into(),
                jira_ticket: "ABC-1".into(),
                notes: "n".into(),
                brief: "brief".into(),
            },
        )
        .unwrap();
        db.set_task_tags(t, &["Urgent".into(), " urgent ".into(), "".into(), "backend".into()])
            .unwrap();

        let tasks = db.tasks(p.id).unwrap();
        let task = &tasks[0];
        assert_eq!(task.status, Status::Planned);
        assert_eq!(task.brief, "brief");
        assert_eq!(
            (task.description.as_str(), task.prompt.as_str(), task.jira_ticket.as_str(), task.notes.as_str()),
            ("why", "do x", "ABC-1", "n")
        );
        assert_eq!(task.tags, vec!["backend".to_string(), "Urgent".to_string()]);
    }

    #[test]
    fn existing_database_migrates_and_keeps_old_tasks() {
        let path = std::env::temp_dir().join(format!("fleet-migrate-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        {
            // The schema before the migrations: no detail columns, and the old "doing" status.
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(SCHEMA).unwrap();
            conn.execute("INSERT INTO projects (name, path) VALUES ('P', 'C:/p')", []).unwrap();
            conn.execute("INSERT INTO tasks (project_id, title, status) VALUES (1, 'old', 'doing')", [])
                .unwrap();
        }
        let db = Database::open(&path).unwrap();
        let p = db.projects().unwrap()[0].id;
        let tasks = db.tasks(p).unwrap();
        assert_eq!(tasks[0].title, "old");
        assert_eq!(tasks[0].status, Status::InProgress);
        assert!(tasks[0].notes.is_empty());
        drop(db);
        // Reopening must not run the migrations again: ALTER TABLE would fail on the second run.
        Database::open(&path).unwrap();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn status_shift_stops_at_ends() {
        assert_eq!(Status::Planned.shift(-1), Status::Planned);
        assert_eq!(Status::Todo.shift(1), Status::InProgress);
        assert_eq!(Status::Canceled.shift(1), Status::Done);
        assert_eq!(Status::Done.shift(1), Status::Done);
    }
}
