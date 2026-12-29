//! Command-line use of the app: `fleet task ...` and `fleet session ...`. Agents and scripts use it.

use crate::db::{Database, Project, Status, Task, TaskText};
use crate::paths;
use crate::sessions::{self, Agent};
use std::path::Path;

/// The instructions an agent reads about the command line. `exe` is the path of this program.
pub fn usage_text(exe: &str) -> String {
    format!(
        "Fleet command line: tasks and sessions of the Fleet app.
Use it only when the user asks for tasks or sessions, or when splitting the work into tasks is clearly wanted.
Run the commands in a shell. Always put the program path in double quotes.
You must never delete tasks. Do not start a session without a clear reason.

Commands:
  \"{exe}\" task list [--project <folder>]
  \"{exe}\" task add --title <text> [--project <folder>] [--status <status>] [--description <text>] [--brief <text>] [--tags a,b] [--repo <folder>]...
  \"{exe}\" task show <id>
  \"{exe}\" task edit <id> [--title <text>] [--description <text>] [--brief <text>] [--tags a,b] [--repo <folder>]...
  \"{exe}\" task move <id> <status>
  \"{exe}\" session start --task <id> [--agent claude|omp|pi] [--cwd <folder>]
  \"{exe}\" help

Rules:
- Statuses: planned, todo, in_progress, canceled, done.
- --project defaults to the saved project whose folder is the current directory. Pass it when no project has that folder.
- --brief is the context brief that Fleet sends to every session of the task.
- --tags replaces all tags of the task. Repeating --repo replaces the whole folder list; --repo \"\" clears it.
- session start queues a new agent session under the task. The running Fleet window opens it within a few seconds.
- Exit code 0 means success, 2 means wrong usage, 1 means a database error."
    )
}

#[cfg(windows)]
fn attach_parent_console() {
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;

    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    // The release build has no console, so attach to the caller's to show output there.
    // The result is ignored: without a parent console the call fails and the inherited output handles are used.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Handles a command-line request. Returns its exit code, or None when the app should open its window.
pub fn run(args: &[String]) -> Option<i32> {
    let command = args.get(1)?.as_str();
    if !matches!(command, "task" | "session" | "help") {
        return None;
    }
    #[cfg(windows)]
    attach_parent_console();

    let outcome = match command {
        "help" => {
            println!("{}", usage_text(&args[0]));
            Ok(())
        }
        "task" => task_command(&args[2..]),
        _ => session_command(&args[2..]),
    };
    Some(match outcome {
        Ok(()) => 0,
        Err(failure) => {
            eprintln!("{}", failure.message);
            failure.code
        }
    })
}

/// A failed command: the message for stderr, and the exit code. 2 is wrong usage, 1 is a database or system error.
struct Failure {
    code: i32,
    message: String,
}

impl Failure {
    fn usage(message: impl Into<String>) -> Self {
        Self {
            code: 2,
            message: message.into(),
        }
    }

    fn fatal(message: impl Into<String>) -> Self {
        Self {
            code: 1,
            message: message.into(),
        }
    }
}

impl From<rusqlite::Error> for Failure {
    fn from(e: rusqlite::Error) -> Self {
        Failure::fatal(format!("Database error: {e}"))
    }
}

/// The words and `--name value` options after a command name, in the order typed.
struct Args {
    words: Vec<String>,
    options: Vec<(String, String)>,
}

impl Args {
    /// Splits `tail` into words and options. Fails on an option that is not in `allowed`.
    fn parse(tail: &[String], allowed: &[&str]) -> Result<Self, Failure> {
        let mut parsed = Args {
            words: Vec::new(),
            options: Vec::new(),
        };
        let mut items = tail.iter();
        while let Some(item) = items.next() {
            let Some(name) = item.strip_prefix("--") else {
                parsed.words.push(item.clone());
                continue;
            };
            if !allowed.contains(&name) {
                return Err(Failure::usage(format!("Unknown option --{name}.")));
            }
            let Some(value) = items.next() else {
                return Err(Failure::usage(format!("--{name} needs a value.")));
            };
            parsed.options.push((name.to_string(), value.clone()));
        }
        Ok(parsed)
    }

    /// The last value given for `name`.
    fn value(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    /// Every value given for `name`, in order.
    fn values(&self, name: &str) -> Vec<String> {
        self.options
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .collect()
    }
}

fn task_command(rest: &[String]) -> Result<(), Failure> {
    let Some((verb, tail)) = rest.split_first() else {
        return Err(Failure::usage("Use: task list, add, show, edit or move."));
    };
    match verb.as_str() {
        "list" => task_list(tail),
        "add" => task_add(tail),
        "show" => task_show(tail),
        "edit" => task_edit(tail),
        "move" => task_move(tail),
        _ => Err(Failure::usage(format!(
            "Unknown task command `{verb}`. Use list, add, show, edit or move."
        ))),
    }
}

fn session_command(rest: &[String]) -> Result<(), Failure> {
    match rest.split_first() {
        Some((verb, tail)) if verb == "start" => session_start(tail),
        Some((verb, _)) => Err(Failure::usage(format!(
            "Unknown session command `{verb}`. Use start."
        ))),
        None => Err(Failure::usage("Use: session start --task <id>.")),
    }
}

fn open_database() -> Result<Database, Failure> {
    Database::open(&paths::db_path())
        .map_err(|e| Failure::fatal(format!("Could not open the Fleet database: {e}")))
}

/// The saved project whose folder matches `folder`, compared the way sessions are matched.
fn project_for_folder(db: &Database, folder: &str) -> Result<Option<Project>, Failure> {
    let wanted = sessions::normalize_folder(folder);
    Ok(db
        .projects()?
        .into_iter()
        .find(|p| sessions::normalize_folder(&p.path) == wanted))
}

/// The project a command works on: the one `--project` names, else the one for the current folder.
fn target_project(db: &Database, args: &Args) -> Result<Project, Failure> {
    if let Some(folder) = args.value("project") {
        return project_for_folder(db, folder)?.ok_or_else(|| {
            Failure::usage(format!(
                "No saved project has the folder `{folder}`. Open it in Fleet first."
            ))
        });
    }
    let current = std::env::current_dir()
        .map_err(|e| Failure::fatal(format!("Could not read the current folder: {e}")))?
        .to_string_lossy()
        .into_owned();
    project_for_folder(db, &current)?.ok_or_else(|| {
        Failure::usage(format!(
            "The current folder `{current}` is not a saved project. Pass --project <folder>."
        ))
    })
}

/// Reads a task id. The leading `#` that the output prints is accepted too.
fn parse_task_id(text: &str) -> Result<i64, Failure> {
    text.trim_start_matches('#')
        .parse::<i64>()
        .map_err(|_| Failure::usage(format!("`{text}` is not a task id.")))
}

fn parse_status(key: &str) -> Result<Status, Failure> {
    Status::from_key(key).ok_or_else(|| {
        Failure::usage(format!(
            "Unknown status `{key}`. Use planned, todo, in_progress, canceled or done."
        ))
    })
}

/// The task with this id, or a usage error when there is none.
fn find_task(db: &Database, id: i64) -> Result<Task, Failure> {
    db.task(id)?
        .ok_or_else(|| Failure::usage(format!("No task #{id}.")))
}

/// The folder of the project a task belongs to.
fn task_folder(db: &Database, task_id: i64) -> Result<String, Failure> {
    db.task_project_folder(task_id)?
        .ok_or_else(|| Failure::fatal(format!("Task #{task_id} has no project.")))
}

/// Splits a comma list of tag names. `Database::set_task_tags` trims them and drops blanks.
fn split_tags(text: &str) -> Vec<String> {
    text.split(',').map(str::to_string).collect()
}

/// The text, or "(none)" when it is empty.
fn or_none(text: String) -> String {
    if text.is_empty() {
        "(none)".to_string()
    } else {
        text
    }
}

/// One line of `task list`: `#id [status] title`, then the tags when there are any.
fn task_line(task: &Task) -> String {
    let tags = if task.tags.is_empty() {
        String::new()
    } else {
        format!(" (tags: {})", task.tags.join(", "))
    };
    format!("#{} [{}] {}{tags}", task.id, task.status.as_db(), task.title)
}

fn task_list(tail: &[String]) -> Result<(), Failure> {
    let args = Args::parse(tail, &["project"])?;
    let [] = args.words.as_slice() else {
        return Err(Failure::usage("task list takes only --project."));
    };
    let db = open_database()?;
    let project = target_project(&db, &args)?;
    let tasks = db.tasks(project.id)?;
    if tasks.is_empty() {
        println!("No tasks in {}.", project.name);
    }
    for task in &tasks {
        println!("{}", task_line(task));
    }
    Ok(())
}

fn task_add(tail: &[String]) -> Result<(), Failure> {
    let args = Args::parse(
        tail,
        &["title", "project", "status", "description", "brief", "tags", "repo"],
    )?;
    let [] = args.words.as_slice() else {
        return Err(Failure::usage("task add takes only options."));
    };
    let title = match args.value("title").map(str::trim) {
        Some(title) if !title.is_empty() => title,
        _ => return Err(Failure::usage("task add needs --title <text>.")),
    };
    let status = match args.value("status") {
        Some(key) => parse_status(key)?,
        None => Status::Todo,
    };
    let db = open_database()?;
    let project = target_project(&db, &args)?;
    let id = db.add_task(project.id, title, status)?;
    db.update_task_text(
        id,
        &TaskText {
            title: title.to_string(),
            description: args.value("description").unwrap_or_default().to_string(),
            brief: args.value("brief").unwrap_or_default().to_string(),
            ..TaskText::default()
        },
    )?;
    db.set_task_tags(id, &split_tags(args.value("tags").unwrap_or_default()))?;
    db.set_task_repos(id, &args.values("repo"))?;
    println!("Created task #{id}");
    Ok(())
}

fn task_show(tail: &[String]) -> Result<(), Failure> {
    let args = Args::parse(tail, &[])?;
    let [id_text] = args.words.as_slice() else {
        return Err(Failure::usage("task show needs a task id."));
    };
    let db = open_database()?;
    let id = parse_task_id(id_text)?;
    let task = find_task(&db, id)?;
    println!("#{} {}", task.id, task.title);
    println!("Status: {}", task.status.as_db());
    println!("Project folder: {}", task_folder(&db, id)?);
    println!("Tags: {}", or_none(task.tags.join(", ")));
    println!("Folders: {}", or_none(task.repos.join(", ")));
    println!("Description: {}", or_none(task.description));
    println!("Prompt: {}", or_none(task.prompt));
    println!("Jira ticket: {}", or_none(task.jira_ticket));
    println!("Notes: {}", or_none(task.notes));
    println!("Brief: {}", or_none(task.brief));
    let links = db.sessions_for_task(id)?;
    if links.is_empty() {
        println!("Sessions: (none)");
    }
    for link in links {
        println!(
            "Session: {} {} {} ({})",
            link.agent, link.session_id, link.title, link.cwd
        );
    }
    Ok(())
}

/// `task edit`: changes only the options given. Repeating `--repo` replaces the folder list.
fn task_edit(tail: &[String]) -> Result<(), Failure> {
    let args = Args::parse(tail, &["title", "description", "brief", "tags", "repo"])?;
    let [id_text] = args.words.as_slice() else {
        return Err(Failure::usage("task edit needs a task id."));
    };
    if args.options.is_empty() {
        return Err(Failure::usage("task edit needs at least one option to change."));
    }
    let db = open_database()?;
    let id = parse_task_id(id_text)?;
    let mut task = find_task(&db, id)?;
    if let Some(title) = args.value("title") {
        let title = title.trim();
        if title.is_empty() {
            return Err(Failure::usage("A task needs a title."));
        }
        task.title = title.to_string();
    }
    if let Some(description) = args.value("description") {
        task.description = description.to_string();
    }
    if let Some(brief) = args.value("brief") {
        task.brief = brief.to_string();
    }
    db.update_task_text(
        id,
        &TaskText {
            title: task.title,
            description: task.description,
            prompt: task.prompt,
            jira_ticket: task.jira_ticket,
            notes: task.notes,
            brief: task.brief,
        },
    )?;
    if let Some(tags) = args.value("tags") {
        db.set_task_tags(id, &split_tags(tags))?;
    }
    let repos = args.values("repo");
    if !repos.is_empty() {
        db.set_task_repos(id, &repos)?;
    }
    println!("Updated task #{id}");
    Ok(())
}

fn task_move(tail: &[String]) -> Result<(), Failure> {
    let args = Args::parse(tail, &[])?;
    let [id_text, status_text] = args.words.as_slice() else {
        return Err(Failure::usage("task move needs a task id and a status."));
    };
    let db = open_database()?;
    let id = parse_task_id(id_text)?;
    let status = parse_status(status_text)?;
    find_task(&db, id)?;
    db.set_status(id, status)?;
    println!("Moved task #{id} to {}", status.as_db());
    Ok(())
}

/// `session start`: queues a session under a task. The running app opens it.
fn session_start(tail: &[String]) -> Result<(), Failure> {
    let args = Args::parse(tail, &["task", "agent", "cwd"])?;
    let [] = args.words.as_slice() else {
        return Err(Failure::usage("session start takes only options."));
    };
    let task_text = args
        .value("task")
        .ok_or_else(|| Failure::usage("session start needs --task <id>."))?;
    let agent = match args.value("agent") {
        Some(key) => Agent::from_key(key).ok_or_else(|| {
            Failure::usage(format!("Unknown agent `{key}`. Use claude, omp or pi."))
        })?,
        None => Agent::Claude,
    };
    let db = open_database()?;
    let task_id = parse_task_id(task_text)?;
    find_task(&db, task_id)?;
    let cwd = match args.value("cwd") {
        Some(folder) if Path::new(folder).is_dir() => folder.to_string(),
        Some(folder) => return Err(Failure::usage(format!("Folder `{folder}` does not exist."))),
        None => task_folder(&db, task_id)?,
    };
    db.add_launch_request(task_id, agent.key(), &cwd)?;
    println!("Queued. The running app opens the session within a few seconds.");
    Ok(())
}
