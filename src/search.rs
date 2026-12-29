//! Search of past sessions: a background scan of transcripts for a piece of text.

use crate::app::AgentApp;
use crate::sessions::{self, Agent};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::SystemTime;

/// Most sessions one search reports. The scan stops once it has this many hits.
const MAX_HITS: usize = 300;
/// Characters in a snippet. The match starts about a third of the way in.
const SNIPPET_CHARS: usize = 120;

/// One past session that matched the search.
pub struct SearchHit {
    pub agent: Agent,
    pub id: String,
    pub name: String,
    pub cwd: String,
    pub modified: SystemTime,
    /// The matching part of the transcript. Empty when the session name matched.
    pub snippet: String,
}

/// The sidebar's search state.
#[derive(Default)]
pub struct SearchState {
    pub query: String,
    pub running: bool,
    /// Newest first: the scan walks sessions in that order.
    pub hits: Vec<SearchHit>,
    receiver: Option<mpsc::Receiver<SearchHit>>,
    cancel: Option<Arc<AtomicBool>>,
}

impl SearchState {
    /// Tells the scan thread to stop. It checks the flag as it goes and ends.
    fn stop(&self) {
        if let Some(flag) = &self.cancel {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

impl AgentApp {
    /// Starts a scan of the selected agent's transcripts for `query`. Replaces any search in progress.
    pub(crate) fn start_search(&mut self, query: String) {
        self.search.stop();
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let names = self.db.session_names().unwrap_or_default();
        let (agent, scan_query, scan_cancel) = (self.agent, query.clone(), Arc::clone(&cancel));
        std::thread::spawn(move || scan(agent, &scan_query, names, tx, scan_cancel));
        self.search = SearchState {
            query,
            running: true,
            hits: Vec::new(),
            receiver: Some(rx),
            cancel: Some(cancel),
        };
    }

    pub(crate) fn clear_search(&mut self) {
        self.search.stop();
        self.search = SearchState::default();
    }

    /// Collects finished search results. Called each frame.
    pub(crate) fn poll_search(&mut self) {
        let Some(receiver) = &self.search.receiver else {
            return;
        };
        loop {
            match receiver.try_recv() {
                Ok(hit) => self.search.hits.push(hit),
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.search.running = false;
                    self.search.receiver = None;
                    return;
                }
            }
        }
    }
}

/// Runs on the scan thread. Sends one hit per matching session, newest first. Never touches the app.
fn scan(
    agent: Agent,
    query: &str,
    names: HashMap<(String, String), String>,
    tx: mpsc::Sender<SearchHit>,
    cancel: Arc<AtomicBool>,
) {
    let needle = query.to_lowercase();
    let paths: HashMap<String, PathBuf> = sessions::transcript_files(agent).into_iter().collect();
    let mut sent = 0;
    for session in sessions::list_all_sessions(agent) {
        if sent == MAX_HITS || cancel.load(Ordering::Relaxed) {
            return;
        }
        let Some(path) = paths.get(&session.id) else {
            continue;
        };
        // Fleet renames replace transcript names, as in the session list.
        let name = names
            .get(&(agent.key().to_string(), session.id.clone()))
            .cloned()
            .unwrap_or(session.name);
        // A name match needs no snippet: the list shows the name itself.
        let snippet = if name.to_lowercase().contains(needle.as_str()) {
            String::new()
        } else if let Some(snippet) = first_match(path, &needle, &cancel) {
            snippet
        } else {
            continue;
        };
        let hit = SearchHit {
            agent,
            id: session.id,
            name,
            cwd: session.cwd,
            modified: session.modified,
            snippet,
        };
        if tx.send(hit).is_err() {
            return;
        }
        sent += 1;
    }
}

/// The first line of a transcript that contains `needle` (lowercase), as a snippet.
/// None when no line matches or the scan is cancelled.
fn first_match(path: &Path, needle: &str, cancel: &AtomicBool) -> Option<String> {
    let file = File::open(path).ok()?;
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let lower = line.to_lowercase();
        if let Some(byte) = lower.find(needle) {
            return Some(snippet(&line, lower[..byte].chars().count()));
        }
    }
    None
}

/// About `SNIPPET_CHARS` characters of `line`, starting a little before char index `at`.
/// Runs of whitespace are collapsed to one space.
fn snippet(line: &str, at: usize) -> String {
    let text: String = line
        .chars()
        .skip(at.saturating_sub(SNIPPET_CHARS / 3))
        .take(SNIPPET_CHARS)
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
