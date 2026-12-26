//! Top toolbar: the app name, the windows for projects and tasks, and the open folder.

use crate::app::{Action, AgentApp};
use crate::ui::theme;
use eframe::egui;

pub fn show(ctx: &egui::Context, app: &AgentApp, actions: &mut Vec<Action>) {
    egui::TopBottomPanel::top("toolbar")
        .frame(egui::Frame::new().fill(theme::BG_PANEL).inner_margin(egui::Margin::symmetric(12, 8)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Fleet").strong().size(16.0));
                ui.separator();
                if ui.button(format!("{} Projects", theme::icon::PROJECTS)).clicked() {
                    actions.push(Action::ShowProjects);
                }
                if ui.button(format!("{} Tasks", theme::icon::TASKS)).clicked() {
                    actions.push(Action::ShowTasks);
                }
                ui.separator();
                ui.add(egui::Label::new(theme::detail(app.project_label())).truncate());
            });
        });
}
