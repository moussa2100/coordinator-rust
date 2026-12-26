//! The Projects window: the add-project form and the list of saved projects.

use crate::app::{Action, AgentApp};
use crate::ui::theme;
use eframe::egui;

pub fn show(ctx: &egui::Context, app: &mut AgentApp, actions: &mut Vec<Action>) {
    if !app.show_projects {
        return;
    }
    let mut open = true;
    egui::Window::new("Projects")
        .open(&mut open)
        .default_width(520.0)
        .show(ctx, |ui| window_body(ui, app, actions));
    app.show_projects = open;
}

fn window_body(ui: &mut egui::Ui, app: &mut AgentApp, actions: &mut Vec<Action>) {
    add_form(ui, app, actions);
    if let Some(err) = app.project_error.as_deref() {
        ui.colored_label(theme::DANGER, err);
    }
    ui.add_space(8.0);
    project_list(ui, app, actions);
}

fn add_form(ui: &mut egui::Ui, app: &mut AgentApp, actions: &mut Vec<Action>) {
    theme::card(ui, |ui| {
        ui.strong("Add a project");
        egui::Grid::new("add_project")
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut app.new_project_name).desired_width(300.0));
                ui.end_row();
                ui.label("Folder");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut app.new_project_path)
                            .hint_text("e.g. C:/code/my-app")
                            .desired_width(260.0),
                    );
                    if ui.button(format!("{} Browse...", theme::icon::BROWSE)).clicked() {
                        actions.push(Action::BrowseProjectFolder);
                    }
                });
                ui.end_row();
            });
        if ui.add(theme::primary_button(format!("{} Add project", theme::icon::PLUS))).clicked() {
            actions.push(Action::AddProject);
        }
    });
}

fn project_list(ui: &mut egui::Ui, app: &AgentApp, actions: &mut Vec<Action>) {
    ui.strong(format!("Saved projects ({})", app.projects.len()));
    ui.add_space(4.0);
    egui::ScrollArea::vertical()
        .max_height(340.0)
        .show(ui, |ui| {
            if app.projects.is_empty() {
                ui.weak("No projects yet.");
            }
            for (i, p) in app.projects.iter().enumerate() {
                let is_open = app.active_project.as_ref().is_some_and(|a| a.id == p.id);
                theme::card(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add(egui::Label::new(egui::RichText::new(p.name.as_str()).strong()).truncate());
                        if is_open {
                            ui.colored_label(theme::SUCCESS, "open");
                        }
                    });
                    ui.add(egui::Label::new(theme::detail(p.path.as_str())).truncate());
                    ui.horizontal(|ui| {
                        if ui.button(format!("{} Open", theme::icon::OPEN)).clicked() {
                            actions.push(Action::OpenProject(i));
                        }
                        let remove = egui::Button::new(egui::RichText::new(format!("{} Remove", theme::icon::DELETE)).color(theme::DANGER));
                        if ui.add(remove).clicked() {
                            actions.push(Action::RemoveProject(i));
                        }
                    });
                });
                ui.add_space(4.0);
            }
        });
}
