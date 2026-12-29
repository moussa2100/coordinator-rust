//! The search box in the sidebar and its results.

use crate::app::{Action, AgentApp};
use crate::search::SearchHit;
use crate::tab::Tab;
use crate::ui::sidebar::age;
use crate::ui::theme;
use eframe::egui;
use std::time::Duration;

/// Draws the search box and, while a search is active, its results.
/// Returns true when the results replace the session list.
pub fn show(ui: &mut egui::Ui, app: &AgentApp, actions: &mut Vec<Action>) -> bool {
    // The typed text lives in egui memory, so typing does not touch the app.
    let text_id = egui::Id::new("session-search-text");
    let mut text: String = ui.data(|d| d.get_temp::<String>(text_id)).unwrap_or_default();
    let mut submit = false;
    let mut clear = false;
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 80.0).max(80.0);
        let field = ui.add(
            egui::TextEdit::singleline(&mut text)
                .hint_text("Search past sessions")
                .desired_width(width),
        );
        submit = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.add(theme::primary_button("Search")).clicked() {
            submit = true;
        }
        let can_clear = !text.is_empty() || !app.search.query.is_empty();
        if ui
            .add_enabled(can_clear, egui::Button::new(theme::icon::CLOSE).frame(false))
            .clicked()
        {
            clear = true;
        }
    });
    if clear {
        text.clear();
        actions.push(Action::SearchClear);
    } else if submit && !text.trim().is_empty() {
        actions.push(Action::SearchStart(text.trim().to_string()));
    }
    if clear || submit {
        // The action runs after this frame, so ask for one more frame to show its result.
        ui.ctx().request_repaint();
    }
    ui.data_mut(|d| d.insert_temp(text_id, text));

    if app.search.query.is_empty() {
        return false;
    }
    if app.search.running {
        ui.label(theme::detail("Searching..."));
        // Hits arrive from the scan thread, so keep redrawing until it ends.
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
    let count = app.search.hits.len();
    if count > 0 {
        ui.label(theme::detail(format!("{count} session(s) found")));
    } else if !app.search.running {
        ui.label(theme::detail("No sessions match."));
    }
    ui.add_space(4.0);
    egui::ScrollArea::vertical().show(ui, |ui| {
        for hit in &app.search.hits {
            hit_row(ui, app, hit, actions);
        }
    });
    true
}

/// One result: name, folder, age, snippet and an Open button.
fn hit_row(ui: &mut egui::Ui, app: &AgentApp, hit: &SearchHit, actions: &mut Vec<Action>) {
    theme::card(ui, |ui| {
        ui.add(egui::Label::new(egui::RichText::new(hit.name.as_str()).strong()).truncate());
        let folder = if hit.cwd.is_empty() {
            "(unknown folder)"
        } else {
            hit.cwd.as_str()
        };
        ui.add(egui::Label::new(theme::detail(folder)).truncate());
        if !hit.snippet.is_empty() {
            ui.add(egui::Label::new(theme::detail(hit.snippet.as_str())).wrap());
        }
        ui.horizontal(|ui| {
            ui.label(theme::detail(age(hit.modified)));
            // Right to left: the button sits at the far right.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(format!("{} Open", theme::icon::OPEN)).clicked() {
                    // As in open_session: a session with no recorded folder opens in the project folder.
                    let cwd = if hit.cwd.is_empty() {
                        app.new_cwd.as_str()
                    } else {
                        hit.cwd.as_str()
                    };
                    let tab = Tab::resume(hit.agent, &hit.id, cwd, &hit.name);
                    actions.push(Action::OpenTab(tab));
                }
            });
        });
    });
    ui.add_space(4.0);
}
