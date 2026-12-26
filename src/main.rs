//! Fleet: a desktop window that runs omp, pi, and Claude Code sessions side by side,
//! grouped by project and task.

// Release builds run as a GUI app, so double-clicking the exe opens no console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod db;
mod folder_dialog;
mod paths;
mod path_env;
mod sessions;
mod store;
mod tab;
mod terminal;
mod ui;

use app::AgentApp;
use eframe::egui;

fn main() -> eframe::Result {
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
