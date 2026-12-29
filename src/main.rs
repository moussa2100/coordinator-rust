//! Fleet: a desktop window that runs omp, pi, and Claude Code sessions side by side,
//! grouped by project and task.

// Release builds run as a GUI app, so double-clicking the exe opens no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod cli;
mod db;
mod folder_dialog;
mod hooks;
mod host;
mod notify;
mod paths;
mod path_env;
mod search;
mod sessions;
mod store;
mod tab;
mod terminal;
mod ui;
mod usage;

use app::AgentApp;
use rune::AppSpec;

/// The taskbar and title bar icon. Windows shows it on open windows and in Alt+Tab.
const APP_ICON: &[u8] = include_bytes!("../assets/fleet-icon.png");

fn main() {
    // Helper modes run instead of the window: the hook and run host that Claude Code and the app start,
    // and the command line that agents call to create tasks and sessions.
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--hook") => std::process::exit(hooks::run_hook()),
        Some("--statusline") => std::process::exit(hooks::run_statusline()),
        Some("--host") => std::process::exit(host::run_host(args.get(2).map_or("", String::as_str))),
        _ => {}
    }
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }

    rune::set_app_icon(APP_ICON).expect("assets/fleet-icon.png is a valid image");

    let spec = AppSpec {
        fonts: &[ui::theme::ICON_FONT],
        poll: Some(app::poll),
        ..AppSpec::new("Fleet", (1280.0, 760.0), AgentApp::new, ui::view)
    };
    rune::run(spec);
}
