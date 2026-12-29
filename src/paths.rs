//! Locations of the app's data files and the home folder.

use std::path::PathBuf;

/// Folder for the app's data: tabs.json and the SQLite database.
pub fn app_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("fleet")
}

pub fn store_path() -> PathBuf {
    app_dir().join("tabs.json")
}

pub fn db_path() -> PathBuf {
    app_dir().join("fleet.db")
}

/// Folder for one tab's run: launch settings, context brief, status, and the host connection.
pub fn run_dir(key: &str) -> PathBuf {
    app_dir().join("runs").join(key)
}

/// The home folder as text, or empty when it is unknown.
pub fn home_string() -> String {
    dirs::home_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}
