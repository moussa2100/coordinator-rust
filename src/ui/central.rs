//! Central panel: the tab strip, the active agent's header, its terminal, and a status bar.

use crate::app::{Action, AgentApp};
use crate::tab::Slot;
use crate::ui::theme;
use eframe::egui;

pub fn show(ctx: &egui::Context, app: &mut AgentApp, actions: &mut Vec<Action>) {
    // Bottom panels are added before the central panel so they keep their height.
    egui::TopBottomPanel::bottom("status")
        .frame(egui::Frame::new().fill(theme::BG_PANEL).inner_margin(egui::Margin::symmetric(12, 4)))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(theme::detail(app.status.as_str())).truncate());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(theme::detail(format!("{} open", app.tabs.len())));
                });
            });
        });

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG_WINDOW).inner_margin(egui::Margin::same(12)))
        .show(ctx, |ui| {
            tab_strip(ui, app, actions);
            ui.add_space(8.0);

            let Some(i) = app.active.filter(|&i| i < app.tabs.len()) else {
                empty_state(ui, app, actions);
                return;
            };
            let tab = &app.tabs[i];
            theme::card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(tab.title.as_str());
                    ui.label(theme::detail(format!("{} · {}", tab.agent.label(), tab.cwd)));
                });
            });
            ui.add_space(8.0);
            // The terminal takes whatever space remains below the header.
            terminal(ui, app.slots.get_mut(i), i, actions);
        });
}

fn tab_strip(ui: &mut egui::Ui, app: &AgentApp, actions: &mut Vec<Action>) {
    ui.horizontal_wrapped(|ui| {
        for (i, tab) in app.tabs.iter().enumerate() {
            let active = app.active == Some(i);
            let fill = if active { theme::BG_ACTIVE } else { theme::BG_CARD };
            egui::Frame::new()
                .fill(fill)
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        crate::ui::status::tab_badge(ui, app, i);
                        if ui.selectable_label(active, tab.title.as_str()).clicked() {
                            actions.push(Action::Activate(i));
                        }
                        if ui.add(egui::Button::new(theme::icon::CLOSE).frame(false)).clicked() {
                            actions.push(Action::Close(i));
                        }
                    });
                });
        }
    });
}

/// Shown when no tab is open: a short hint and the button to start a session.
fn empty_state(ui: &mut egui::Ui, app: &AgentApp, actions: &mut Vec<Action>) {
    ui.vertical_centered(|ui| {
        ui.add_space(ui.available_height() * 0.3);
        ui.heading("No session open");
        ui.label(theme::detail("Pick a session on the left, or start a new one."));
        ui.add_space(12.0);
        let label = format!("{} New {} session", theme::icon::NEW_SESSION, app.agent.label());
        if ui.add(theme::primary_button(label)).clicked() {
            actions.push(Action::New);
        }
    });
}

fn terminal(ui: &mut egui::Ui, slot: Option<&mut Slot>, index: usize, actions: &mut Vec<Action>) {
    match slot {
        Some(Slot::Live(term)) if term.exited() => {
            ui.label("The agent has exited.");
            if ui.add(theme::primary_button(format!("{} Restart", theme::icon::RESTART))).clicked() {
                actions.push(Action::Restart(index));
            }
        }
        Some(Slot::Live(term)) => term.show(ui),
        Some(Slot::Failed(msg)) => {
            ui.colored_label(theme::DANGER, msg.as_str());
            if ui.add(theme::primary_button(format!("{} Retry", theme::icon::RESTART))).clicked() {
                actions.push(Action::Restart(index));
            }
        }
        Some(Slot::Idle) | None => {
            ui.weak("Starting…");
        }
    }
}
