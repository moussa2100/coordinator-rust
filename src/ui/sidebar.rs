//! Left panel: the agent switch, the folder and its session list, and the task filter.
//! With a task selected, the list shows that task's linked sessions from the database.

use crate::app::{Action, AgentApp, TaskRow};
use crate::db::TaskSession;
use crate::sessions::{Agent, SessionInfo};
use crate::tab::Tab;
use crate::ui::{status, theme};
use eframe::egui;
use std::time::SystemTime;

pub fn show(ctx: &egui::Context, app: &AgentApp, actions: &mut Vec<Action>) {
    egui::SidePanel::left("sessions")
        .resizable(true)
        .default_width(300.0)
        .width_range(240.0..=420.0)
        .frame(egui::Frame::new().fill(theme::BG_PANEL).inner_margin(egui::Margin::same(12)))
        .show(ctx, |ui| {
            agent_switch(ui, app.agent, actions);
            ui.add_space(12.0);

            ui.horizontal(|ui| {
                ui.heading("Sessions");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(format!("{} Refresh", theme::icon::REFRESH)).clicked() {
                        actions.push(Action::Refresh);
                    }
                });
            });
            // Read-only: the folder follows the open project (or home), so it cannot drift elsewhere.
            ui.add(egui::Label::new(theme::detail(format!("Folder: {}", app.new_cwd))).truncate());
            ui.add_space(8.0);

            task_filter(ui, app, actions);
            ui.add_space(8.0);
            let label = format!("{} New {} session", theme::icon::NEW_SESSION, app.agent.label());
            let button = theme::primary_button(label).min_size(egui::vec2(ui.available_width(), 32.0));
            if ui.add(button).clicked() {
                actions.push(Action::New);
            }
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(4.0);

            // While a search is active, its results replace the session list.
            if crate::ui::search::show(ui, app, actions) {
                return;
            }
            match app.selected_row() {
                Some(row) => task_sessions(ui, row, actions),
                None => folder_sessions(ui, app, actions),
            }
        });
}

/// Segmented switch between the agents. Picking one changes the session list and the New button.
pub fn agent_switch(ui: &mut egui::Ui, current: Agent, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        for a in Agent::ALL {
            if ui.add(egui::Button::new(a.label()).selected(a == current)).clicked() && a != current {
                actions.push(Action::SetAgent(a));
            }
        }
    });
}

/// Task picker and the Clear button. With no task selected, the sidebar shows the folder's sessions.
fn task_filter(ui: &mut egui::Ui, app: &AgentApp, actions: &mut Vec<Action>) {
    ui.label(theme::detail("Task"));
    ui.horizontal(|ui| {
        let title = app
            .selected_row()
            .map_or("All sessions", |r| r.task.title.as_str());
        egui::ComboBox::from_id_salt("task_filter")
            .width(ui.available_width() - 80.0)
            .selected_text(title)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(app.selected_task.is_none(), "All sessions")
                    .clicked()
                {
                    actions.push(Action::SelectTask(None));
                }
                for row in &app.task_rows {
                    let selected = app.selected_task == Some(row.task.id);
                    if ui.selectable_label(selected, row.task.title.as_str()).clicked() {
                        actions.push(Action::SelectTask(Some(row.task.id)));
                    }
                }
            });
        let enabled = app.selected_task.is_some();
        if ui.add_enabled(enabled, egui::Button::new(format!("{} Clear", theme::icon::CLEAR))).clicked() {
            actions.push(Action::SelectTask(None));
        }
    });
}

/// The sessions linked to the selected task, from any agent and folder.
fn task_sessions(ui: &mut egui::Ui, row: &TaskRow, actions: &mut Vec<Action>) {
    ui.label(theme::detail(format!("{} linked session(s)", row.sessions.len())));
    if row.sessions.is_empty() {
        ui.weak("No sessions linked to this task yet. Attach one in Tasks, or start a new session.");
    }
    egui::ScrollArea::vertical().show(ui, |ui| {
        for link in &row.sessions {
            task_session_row(ui, link, row.task.id, actions);
        }
    });
}

fn task_session_row(ui: &mut egui::Ui, link: &TaskSession, task_id: i64, actions: &mut Vec<Action>) {
    theme::card(ui, |ui| {
        ui.add(egui::Label::new(egui::RichText::new(link.title.as_str()).strong()).truncate());
        let agent = Agent::from_key(&link.agent);
        let who = agent.map_or(link.agent.as_str(), |a| a.label());
        ui.add(egui::Label::new(theme::detail(format!("{who} · {}", link.cwd))).truncate());
        if let Some(agent) = agent {
            if ui.button(format!("{} Open", theme::icon::OPEN)).clicked() {
                let mut tab = Tab::resume(agent, &link.session_id, &link.cwd, &link.title);
                tab.brief_task = Some(task_id);
                actions.push(Action::OpenTab(tab));
            }
        }
    });
    ui.add_space(4.0);
}

/// The folder's sessions for the selected agent, newest first.
fn folder_sessions(ui: &mut egui::Ui, app: &AgentApp, actions: &mut Vec<Action>) {
    ui.label(theme::detail(format!("{} session(s)", app.sessions.len())));
    ui.add_space(4.0);
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (i, s) in app.sessions.iter().enumerate() {
            session_row(ui, app, s, i, actions);
        }
    });
}

fn session_row(ui: &mut egui::Ui, app: &AgentApp, s: &SessionInfo, index: usize, actions: &mut Vec<Action>) {
    // While a row is being renamed, the typed name is kept in egui memory under this id.
    let draft_id = egui::Id::new(("rename-draft", s.agent.key(), s.id.as_str()));
    let draft: Option<String> = ui.data(|d| d.get_temp(draft_id));
    theme::card(ui, |ui| {
        if let Some(mut text) = draft {
            let edit = ui.text_edit_singleline(&mut text);
            let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let mut finished = false;
            ui.horizontal(|ui| {
                if ui.add(theme::primary_button("Save")).clicked() || enter {
                    actions.push(Action::RenameSession(s.agent, s.id.clone(), text.clone()));
                    finished = true;
                }
                if ui.button("Cancel").clicked() {
                    finished = true;
                }
            });
            if finished {
                ui.data_mut(|d| d.remove::<String>(draft_id));
            } else {
                ui.data_mut(|d| d.insert_temp(draft_id, text));
            }
        } else {
            ui.horizontal(|ui| {
                status::session_badge(ui, app, s);
                ui.add(egui::Label::new(egui::RichText::new(s.name.as_str()).strong()).truncate());
            });
            let folder = if s.cwd.is_empty() {
                "(unknown folder)"
            } else {
                s.cwd.as_str()
            };
            ui.add(egui::Label::new(theme::detail(folder)).truncate());
            ui.horizontal(|ui| {
                ui.label(theme::detail(age(s.modified)));
                // Right to left: the first button added sits at the far right.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(format!("{} Open", theme::icon::OPEN)).clicked() {
                        actions.push(Action::Open(index));
                    }
                    if ui.button(format!("{} Rename", theme::icon::RENAME)).clicked() {
                        ui.data_mut(|d| d.insert_temp(draft_id, s.name.clone()));
                    }
                });
            });
        }
    });
    ui.add_space(4.0);
}

pub(crate) fn age(t: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(t)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}d ago", secs / 86_400)
    }
}
