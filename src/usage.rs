//! Token totals of the sessions linked to the task being edited. Transcripts are read on
//! background threads. The frame loop only collects the results.

use crate::app::AgentApp;
use crate::db::TaskSession;
use crate::sessions::{self, Agent};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};

/// The shortest time between two checks of the linked sessions' transcripts.
const CHECK_EVERY: Duration = Duration::from_secs(2);

/// Token counts, summed over one transcript or over a task.
#[derive(Clone, Copy, Debug, Default)]
pub struct Totals {
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
}

impl Totals {
    /// Adds another total to this one.
    fn add(&mut self, other: Totals) {
        self.input += other.input;
        self.output += other.output;
        self.cache_read += other.cache_read;
        self.cache_write += other.cache_write;
    }

    /// The four counts in short form, such as "in 12.3k · out 1.2k · cache read 4.5M · cache write 800".
    pub(crate) fn summary(self) -> String {
        format!(
            "in {} · out {} · cache read {} · cache write {}",
            compact(self.input),
            compact(self.output),
            compact(self.cache_read),
            compact(self.cache_write),
        )
    }
}

/// A count in short form: 950, 12.3k, 1.2M.
fn compact(n: u64) -> String {
    if n < 1_000 {
        n.to_string()
    } else if n < 1_000_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    }
}

/// The totals of one transcript, and the modified time they were read at.
#[derive(Clone, Copy)]
struct FileUsage {
    modified: SystemTime,
    totals: Totals,
}

/// One linked session for a reader thread to check. `path` and `modified` are what the cache knows.
struct Job {
    key: (String, String),
    path: Option<PathBuf>,
    modified: Option<SystemTime>,
}

/// What a reader thread found for one linked session. Each job gets exactly one reply.
struct Reply {
    key: (String, String),
    path: Option<PathBuf>,
    file: Option<FileUsage>,
}

/// Token totals per transcript file, and the transcript of each linked session. Keys are
/// (agent key, session id) for sessions, and the transcript path for totals.
pub struct UsageCache {
    /// Totals keyed by transcript path, with the modified time they were read at.
    files: HashMap<PathBuf, FileUsage>,
    /// The transcript path of each linked session, once it has been found.
    paths: HashMap<(String, String), PathBuf>,
    /// Sessions a reader thread is checking now. A session is never checked twice at once.
    reading: HashSet<(String, String)>,
    /// When the linked sessions were last sent to a reader thread.
    last_check: Option<Instant>,
    tx: Sender<Reply>,
    rx: Receiver<Reply>,
}

impl Default for UsageCache {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            files: HashMap::new(),
            paths: HashMap::new(),
            reading: HashSet::new(),
            last_check: None,
            tx,
            rx,
        }
    }
}

impl UsageCache {
    /// Totals of one linked session, by agent key and session id. None until its transcript has been read.
    pub(crate) fn session_totals(&self, agent: &str, session_id: &str) -> Option<Totals> {
        let path = self.paths.get(&(agent.to_string(), session_id.to_string()))?;
        self.files.get(path).map(|file| file.totals)
    }

    /// The sum of the totals of the given sessions. A session not read yet counts as zero.
    pub(crate) fn task_total(&self, sessions: &[TaskSession]) -> Totals {
        let mut total = Totals::default();
        for link in sessions {
            if let Some(counts) = self.session_totals(&link.agent, &link.session_id) {
                total.add(counts);
            }
        }
        total
    }

    /// Applies the replies the reader threads sent. Returns true when a total or a path changed.
    fn collect(&mut self) -> bool {
        let mut changed = false;
        while let Ok(reply) = self.rx.try_recv() {
            self.reading.remove(&reply.key);
            let Some(path) = reply.path else {
                continue;
            };
            changed |= self.paths.insert(reply.key, path.clone()).as_ref() != Some(&path);
            if let Some(file) = reply.file {
                self.files.insert(path, file);
                changed = true;
            }
        }
        changed
    }

    /// Collects finished reads, then starts one reader thread for the linked sessions that are not
    /// being read. Checks run at most once per CHECK_EVERY. Returns true when a total changed.
    fn refresh(&mut self, links: &[(String, String)]) -> bool {
        let changed = self.collect();
        if self.last_check.is_some_and(|at| at.elapsed() < CHECK_EVERY) {
            return changed;
        }
        let jobs: Vec<Job> = links
            .iter()
            .filter(|key| !self.reading.contains(*key))
            .map(|key| {
                let path = self.paths.get(key).cloned();
                let modified = path
                    .as_ref()
                    .and_then(|p| self.files.get(p))
                    .map(|file| file.modified);
                Job {
                    key: key.clone(),
                    path,
                    modified,
                }
            })
            .collect();
        if jobs.is_empty() {
            return changed;
        }
        for job in &jobs {
            self.reading.insert(job.key.clone());
        }
        self.last_check = Some(Instant::now());
        let tx = self.tx.clone();
        std::thread::spawn(move || read_jobs(jobs, tx));
        changed
    }
}

impl AgentApp {
    /// Collects finished token reads and starts new ones for the task being edited. Does no file
    /// reads itself. Returns true when a total changed.
    pub(crate) fn poll_usage(&mut self) -> bool {
        let Some(task_id) = self.task_detail.as_ref().and_then(|d| d.task_id) else {
            return false;
        };
        let links: Vec<(String, String)> = self
            .task_rows
            .iter()
            .find(|r| r.task.id == task_id)
            .map(|r| {
                r.sessions
                    .iter()
                    .map(|link| (link.agent.clone(), link.session_id.clone()))
                    .collect()
            })
            .unwrap_or_default();
        self.usage.refresh(&links)
    }
}

/// Runs on a reader thread. Checks each job's session and sends one reply per job. Never touches the app.
fn read_jobs(jobs: Vec<Job>, tx: Sender<Reply>) {
    // A folder listing is shared by every session of the same agent in one pass.
    let mut listed: HashMap<&'static str, Vec<(String, PathBuf)>> = HashMap::new();
    for Job { key, path, modified } in jobs {
        let path = path.or_else(|| {
            let agent = Agent::from_key(&key.0)?;
            let files = listed
                .entry(agent.key())
                .or_insert_with(|| sessions::transcript_files(agent));
            files
                .iter()
                .find(|(id, _)| *id == key.1)
                .map(|(_, path)| path.clone())
        });
        let reply = match path {
            Some(path) => {
                let file = read_if_changed(&path, modified);
                Reply {
                    key,
                    path: Some(path),
                    file,
                }
            }
            None => Reply {
                key,
                path: None,
                file: None,
            },
        };
        if tx.send(reply).is_err() {
            return;
        }
    }
}

/// The totals of a transcript, or None when the file still has the modified time it was read at.
fn read_if_changed(path: &Path, known: Option<SystemTime>) -> Option<FileUsage> {
    let modified = fs::metadata(path).and_then(|m| m.modified()).ok()?;
    if known == Some(modified) {
        return None;
    }
    Some(FileUsage {
        modified,
        totals: read_totals(path),
    })
}

/// Sums the usage of every assistant line of a transcript. A message id counts once: its last copy
/// wins. A line that does not parse is skipped.
fn read_totals(path: &Path) -> Totals {
    let Ok(file) = File::open(path) else {
        return Totals::default();
    };
    let mut reader = BufReader::new(file);
    let mut line = Vec::new();
    let mut by_message: HashMap<String, Totals> = HashMap::new();
    let mut total = Totals::default();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        let Ok(value) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        if value.get("type").and_then(Value::as_str) != Some("assistant") {
            continue;
        }
        let Some(usage) = value
            .pointer("/message/usage")
            .filter(|usage| usage.is_object())
        else {
            continue;
        };
        let counts = totals_of(usage);
        match value.pointer("/message/id").and_then(Value::as_str) {
            Some(id) => {
                by_message.insert(id.to_string(), counts);
            }
            None => total.add(counts),
        }
    }
    for counts in by_message.into_values() {
        total.add(counts);
    }
    total
}

/// The four counters of one `usage` object. A missing or non-number counter counts as zero.
fn totals_of(usage: &Value) -> Totals {
    let count = |key: &str| usage.get(key).and_then(Value::as_u64).unwrap_or(0);
    Totals {
        input: count("input_tokens"),
        output: count("output_tokens"),
        cache_read: count("cache_read_input_tokens"),
        cache_write: count("cache_creation_input_tokens"),
    }
}
