//! The Tasks window: a Kanban board of the open project's tasks, one column per status.
//! Click a card to open its detail window.

use crate::app::{Action, AgentApp, TaskRow};
use crate::db::Status;
use crate::ui::theme;
use eframe::egui;

/// Width of one status column on the board, in points.
const COLUMN_WIDTH: f32 = 230.0;

pub fn show(ctx: &egui::Context, app: &mut AgentApp, actions: &mut Vec<Action>) {
    if !app.show_tasks {
        return;
    }
    let mut open = true;
    egui::Window::new("Tasks")
        .open(&mut open)
        .default_width(1220.0)
        .default_height(620.0)
        .show(ctx, |ui| window_body(ui, app, actions));
    app.show_tasks = open;
}

fn window_body(ui: &mut egui::Ui, app: &AgentApp, actions: &mut Vec<Action>) {
    if app.active_project.is_none() {
        ui.weak("Open a project to see and add its tasks.");
        return;
    }
    header(ui, app, actions);
    if let Some(err) = app.task_error.as_deref() {
        ui.colored_label(theme::DANGER, err);
    }
    ui.add_space(6.0);

    let tag = app.tag_filter.as_deref();
    let shown: Vec<&TaskRow> = app
        .task_rows
        .iter()
        .filter(|r| in_filter(r, tag))
        .collect();
    // Fixed-width columns side by side. The board scrolls sideways if the window is narrower.
    egui::ScrollArea::horizontal().auto_shrink([false, false]).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            for status in Status::ALL {
                ui.allocate_ui_with_layout(
                    egui::vec2(COLUMN_WIDTH, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| column(ui, status, &shown, actions),
                );
            }
        });
    });
}

/// The project name, the task count, and the tag filter.
fn header(ui: &mut egui::Ui, app: &AgentApp, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.heading(app.active_project.as_ref().map_or("Tasks", |p| p.name.as_str()));
        ui.label(theme::detail(format!("{} task(s)", app.task_rows.len())));
        ui.separator();
        ui.label(theme::detail("Tag"));
        let shown = app.tag_filter.as_deref().unwrap_or("All tags");
        egui::ComboBox::from_id_salt("tag_filter")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(app.tag_filter.is_none(), "All tags")
                    .clicked()
                {
                    actions.push(Action::FilterTag(None));
                }
                for tag in all_tags(&app.task_rows) {
                    let selected = app.tag_filter.as_deref() == Some(tag.as_str());
                    if ui.selectable_label(selected, tag.as_str()).clicked() {
                        actions.push(Action::FilterTag(Some(tag)));
                    }
                }
            });
    });
}

/// Every tag used in the open project, alphabetical, each once.
fn all_tags(rows: &[TaskRow]) -> Vec<String> {
    let mut tags: Vec<String> = rows.iter().flat_map(|r| r.task.tags.iter().cloned()).collect();
    tags.sort_by_key(|t| t.to_lowercase());
    tags.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    tags
}

fn in_filter(row: &TaskRow, tag: Option<&str>) -> bool {
    tag.is_none_or(|t| row.task.tags.iter().any(|x| x.eq_ignore_ascii_case(t)))
}

/// The icon shown with a status name in the board's column headers.
fn status_icon(status: Status) -> &'static str {
    match status {
        Status::Planned => theme::icon::PLANNED,
        Status::Todo => theme::icon::TODO,
        Status::InProgress => theme::icon::IN_PROGRESS,
        Status::Canceled => theme::icon::CANCELED,
        Status::Done => theme::icon::DONE,
    }
}

/// One status column: its header with a + button that opens the new task form, then the cards.
fn column(ui: &mut egui::Ui, status: Status, rows: &[&TaskRow], actions: &mut Vec<Action>) {
    let cards: Vec<&TaskRow> = rows
        .iter()
        .copied()
        .filter(|r| r.task.status == status)
        .collect();
    ui.horizontal(|ui| {
        ui.strong(format!("{} {}", status_icon(status), status.label()));
        ui.label(theme::detail(cards.len().to_string()));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(theme::primary_button(theme::icon::PLUS)).clicked() {
                actions.push(Action::NewTask(status));
            }
        });
    });
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt(("column", status.label()))
        .show(ui, |ui| {
            for row in cards {
                task_card(ui, row, actions);
                ui.add_space(6.0);
            }
        });
}

/// One task card: number, Jira ticket, title (click to open), tags, and the move arrows.
fn task_card(ui: &mut egui::Ui, row: &TaskRow, actions: &mut Vec<Action>) {
    let task = &row.task;
    theme::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::detail(format!("#{}", task.id)));
            if !task.jira_ticket.is_empty() {
                ui.label(theme::detail(task.jira_ticket.as_str()));
            }
        });
        let title = egui::Label::new(egui::RichText::new(task.title.as_str()).strong())
            .wrap()
            .sense(egui::Sense::click());
        if ui.add(title).clicked() {
            actions.push(Action::OpenTaskDetail(task.id));
        }
        if !task.tags.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for tag in &task.tags {
                    theme::tag_chip(ui, tag);
                }
            });
        }
        ui.horizontal(|ui| {
            if ui.small_button(theme::icon::MOVE_LEFT).clicked() {
                actions.push(Action::SetStatus(task.id, task.status.shift(-1)));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(theme::icon::MOVE_RIGHT).clicked() {
                    actions.push(Action::SetStatus(task.id, task.status.shift(1)));
                }
                if ui.small_button(format!("{} Details", theme::icon::DETAILS)).clicked() {
                    actions.push(Action::OpenTaskDetail(task.id));
                }
                ui.label(theme::detail(format!("{} session(s)", row.sessions.len())));
            });
        });
    });
}
