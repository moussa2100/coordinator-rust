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
mod paths;
mod path_env;
mod search;
mod sessions;
mod store;
mod tab;
mod terminal;
mod ui;

use app::AgentApp;
use eframe::egui;

fn main() -> eframe::Result {
    // Helper modes run instead of the window: the hook and run host that Claude Code and the app start,
    // and the command line that agents call to create tasks and sessions.
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--hook") => std::process::exit(hooks::run_hook()),
        Some("--host") => std::process::exit(host::run_host(args.get(2).map_or("", String::as_str))),
        _ => {}
    }
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 760.0])
            .with_title("Fleet"),
        ..Default::default()
    };
    eframe::run_native(
        "Fleet",
        options,
        Box::new(|cc| {
            ui::theme::apply(&cc.egui_ctx);
            Ok(Box::new(AgentApp::new()))
        }),
    )
}
