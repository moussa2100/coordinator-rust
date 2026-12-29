//! The task detail window: the task's fields and tags, its sessions, and the controls to start
//! a new session under the task or attach an existing one.

use crate::app::{Action, AgentApp, TaskDraft, TaskRow};
use crate::db::{Status, Task, TaskSession};
use crate::sessions::{Agent, SessionInfo};
use crate::tab::Tab;
use crate::ui::{sidebar, tag_field, theme};
use eframe::egui;

pub fn show(ctx: &egui::Context, app: &mut AgentApp, actions: &mut Vec<Action>) {
    let AgentApp {
        task_rows,
        task_detail,
        tabs,
        sessions,
        attach_pick,
        agent,
        known_tags,
        task_error,
        ..
    } = app;
    let Some(editing) = task_detail.as_ref().map(|d| d.task_id) else {
        return;
    };
    let row = match editing {
        Some(id) => match task_rows.iter().find(|r| r.task.id == id) {
            Some(row) => Some(row),
            None => {
                // The task was deleted elsewhere, so there is nothing left to edit.
                *task_detail = None;
                return;
            }
        },
        None => None,
    };
    let Some(draft) = task_detail.as_mut() else {
        return;
    };
    let pending = editing.is_some_and(|id| {
        tabs.iter()
            .any(|t| t.task_id == Some(id) && t.session_id.is_none())
    });
    let mut unused = 0;
    let pick = match editing {
        Some(id) => attach_pick.entry(id).or_insert(0),
        None => &mut unused,
    };
    let title = match editing {
        Some(id) => format!("Task #{id}"),
        None => "New task".to_string(),
    };

    let mut open = true;
    egui::Window::new(title)
        .open(&mut open)
        .default_width(640.0)
        .default_height(700.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let view = View {
                    row,
                    known_tags: known_tags.as_slice(),
                    error: task_error.as_deref(),
                    sidebar: sessions.as_slice(),
                    pending,
                    agent: *agent,
                };
                body(ui, &view, draft, pick, actions);
            });
        });
    if !open {
        *task_detail = None;
    }
}

/// What the detail window reads while it draws.
struct View<'a> {
    /// The saved task, or None while a new task is being written.
    row: Option<&'a TaskRow>,
    /// Tags already in use, for the tag autocomplete.
    known_tags: &'a [String],
    /// The last failed save, shown here so it is not hidden behind this window.
    error: Option<&'a str>,
    /// The sidebar's sessions, for attaching an existing one.
    sidebar: &'a [SessionInfo],
    /// A new session under this task has started and is not linked yet.
    pending: bool,
    agent: Agent,
}

fn body(
    ui: &mut egui::Ui,
    view: &View,
    draft: &mut TaskDraft,
    pick: &mut usize,
    actions: &mut Vec<Action>,
) {
    if let Some(err) = view.error {
        ui.colored_label(theme::DANGER, err);
    }
    ui.horizontal(|ui| {
        ui.label(theme::detail("Status"));
        match view.row {
            Some(row) => status_combo(ui, row.task.id, row.task.status, actions),
            None => status_select(ui, &mut draft.status),
        }
        if let Some(row) = view.row {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let delete = egui::Button::new(egui::RichText::new(format!("{} Delete task", theme::icon::DELETE)).color(theme::DANGER));
                if ui.add(delete).clicked() {
                    actions.push(Action::DeleteTask(row.task.id));
                }
            });
        }
    });
    ui.add_space(8.0);

    field(ui, "Title", |ui| {
        ui.add(egui::TextEdit::singleline(&mut draft.text.title).desired_width(f32::INFINITY));
    });
    field(ui, "Tags (comma separated)", |ui| {
        tag_field::show(ui, ("task-tags", draft.task_id), &mut draft.tags, view.known_tags);
        ui.horizontal_wrapped(|ui| {
            for tag in tag_field::parse(&draft.tags) {
                theme::tag_chip(ui, &tag);
            }
        });
    });
    field(ui, "Jira ticket", |ui| {
        ui.add(
            egui::TextEdit::singleline(&mut draft.text.jira_ticket)
                .hint_text("PROJ-123")
                .desired_width(f32::INFINITY),
        );
    });
    field(ui, "Description", |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut draft.text.description)
                .desired_rows(4)
                .desired_width(f32::INFINITY),
        );
    });
    field(ui, "Context brief. Sent to every session started under this task.", |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut draft.text.brief)
                .desired_rows(4)
                .desired_width(f32::INFINITY),
        );
    });
    field(ui, "Extra folders. The task's sessions can read them, too.", |ui| {
        for (index, repo) in draft.repos.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.small_button(format!("{} Remove", theme::icon::CLOSE)).clicked() {
                    actions.push(Action::RemoveDraftRepo(index));
                }
                ui.add(egui::Label::new(repo.as_str()).truncate());
            });
        }
        if ui.button(format!("{} Add folder", theme::icon::PLUS)).clicked() {
            actions.push(Action::PickDraftRepo);
        }
        ui.weak("Brief and folders apply to sessions started after you save.");
    });
    field(ui, "Prompt", |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut draft.text.prompt)
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        );
        if ui.button(format!("{} Copy prompt", theme::icon::COPY)).clicked() {
            ui.ctx().copy_text(draft.text.prompt.clone());
        }
    });
    field(ui, "Notes", |ui| {
        ui.add(
            egui::TextEdit::multiline(&mut draft.text.notes)
                .desired_rows(6)
                .desired_width(f32::INFINITY),
        );
    });

    ui.horizontal(|ui| {
        let label = if view.row.is_some() {
            format!("{} Save changes", theme::icon::SAVE)
        } else {
            format!("{} Create task", theme::icon::PLUS)
        };
        if ui.add(theme::primary_button(label)).clicked() {
            actions.push(Action::SaveTaskDetail);
        }
    });

    // Sessions can only be linked to a saved task.
    let Some(row) = view.row else {
        return;
    };
    let task: &Task = &row.task;
    ui.add_space(10.0);
    ui.separator();
    ui.strong(format!("Sessions ({})", row.sessions.len()));
    ui.add_space(4.0);
    sidebar::agent_switch(ui, view.agent, actions);
    ui.add_space(4.0);
    let label = format!("{} New {} session", theme::icon::NEW_SESSION, view.agent.label());
    if ui.add(theme::primary_button(label)).clicked() {
        actions.push(Action::NewTaskSession(task.id));
    }
    if view.pending {
        ui.label(theme::detail(
            "A new session is starting. It is linked here once its transcript appears.",
        ));
    }
    ui.add_space(6.0);
    linked_sessions(ui, task.id, &row.sessions, actions);
    ui.add_space(6.0);
    attach_row(ui, task.id, view.sidebar, pick, actions);
}

/// A label above a full-width input.
fn field(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.label(theme::detail(label));
    add(ui);
    ui.add_space(6.0);
}

fn status_combo(ui: &mut egui::Ui, task_id: i64, status: Status, actions: &mut Vec<Action>) {
    egui::ComboBox::from_id_salt(("detail-status", task_id))
        .selected_text(status.label())
        .show_ui(ui, |ui| {
            for s in Status::ALL {
                if ui.selectable_label(s == status, s.label()).clicked() {
                    actions.push(Action::SetStatus(task_id, s));
                }
            }
        });
}

/// Status picker for a task that is not saved yet. Saving creates the task in this status.
fn status_select(ui: &mut egui::Ui, status: &mut Status) {
    egui::ComboBox::from_id_salt("new-task-status")
        .selected_text(status.label())
        .show_ui(ui, |ui| {
            for s in Status::ALL {
                ui.selectable_value(status, s, s.label());
            }
        });
}

/// The sessions linked to the task, from any agent and folder.
fn linked_sessions(ui: &mut egui::Ui, task_id: i64, links: &[TaskSession], actions: &mut Vec<Action>) {
    if links.is_empty() {
        ui.weak("No sessions linked to this task yet.");
        return;
    }
    for link in links {
        theme::card(ui, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(link.title.as_str()).strong()).truncate());
            let agent = Agent::from_key(&link.agent);
            let who = agent.map_or(link.agent.as_str(), |a| a.label());
            ui.add(egui::Label::new(theme::detail(format!("{who} · {}", link.cwd))).truncate());
            if let Some(agent) = agent {
                ui.horizontal(|ui| {
                    if ui.button(format!("{} Open", theme::icon::OPEN)).clicked() {
                        let mut tab = Tab::resume(agent, &link.session_id, &link.cwd, &link.title);
                        tab.brief_task = Some(task_id);
                        actions.push(Action::OpenTab(tab));
                    }
                    if ui.small_button(format!("{} Unlink", theme::icon::UNLINK)).clicked() {
                        actions.push(Action::Unlink(task_id, agent, link.session_id.clone()));
                    }
                });
            }
        });
        ui.add_space(4.0);
    }
}

/// Picker of the sidebar's sessions plus the Attach button that links the chosen one to the task.
fn attach_row(
    ui: &mut egui::Ui,
    task_id: i64,
    sidebar: &[SessionInfo],
    pick: &mut usize,
    actions: &mut Vec<Action>,
) {
    if sidebar.is_empty() {
        ui.weak("No sessions for this agent in the project folder to attach.");
        return;
    }
    let idx = (*pick).min(sidebar.len() - 1);
    *pick = idx;
    ui.label(theme::detail("Attach an existing session"));
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt(("attach", task_id))
            .width(ui.available_width() - 80.0)
            .selected_text(sidebar[idx].name.as_str())
            .show_ui(ui, |ui| {
                for (i, s) in sidebar.iter().enumerate() {
                    ui.selectable_value(&mut *pick, i, s.name.as_str());
                }
            });
        if ui.button(format!("{} Attach", theme::icon::ATTACH)).clicked() {
            actions.push(Action::Attach(task_id, idx));
        }
    });
}

