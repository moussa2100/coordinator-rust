//! Comma-separated tag input. Tags already in use are suggested while the current tag is typed.

use eframe::egui;

/// The tags in a comma-separated string, trimmed, with blanks dropped.
pub fn parse(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// A text box for comma-separated tags. Below it, known tags matching the tag being typed.
/// Clicking a suggestion, or pressing Enter, completes the tag and starts the next one.
pub fn show(ui: &mut egui::Ui, id_salt: impl std::hash::Hash, text: &mut String, known: &[String]) {
    let edit = ui.add(
        egui::TextEdit::singleline(text)
            .id_salt(id_salt)
            .hint_text("backend, urgent")
            .desired_width(f32::INFINITY),
    );
    let start = text.rfind(',').map_or(0, |i| i + 1);
    let typed = text[start..].trim().to_string();
    let suggestions = suggestions(known, &text[..start], &typed);

    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let mut picked = if enter { suggestions.first().cloned() } else { None };
    if !suggestions.is_empty() {
        ui.horizontal_wrapped(|ui| {
            for name in &suggestions {
                if ui.small_button(name.as_str()).clicked() {
                    picked = Some(name.clone());
                }
            }
        });
    }
    if let Some(name) = picked {
        let head = text[..start].trim();
        let joined = if head.is_empty() {
            name
        } else {
            format!("{head} {name}")
        };
        *text = format!("{joined}, ");
        edit.request_focus();
    }
}

/// Known tags that contain `typed` (case ignored), prefix matches first, excluding tags already
/// listed before the current one and the exact typed name. Empty when nothing is typed.
fn suggestions(known: &[String], done: &str, typed: &str) -> Vec<String> {
    if typed.is_empty() {
        return Vec::new();
    }
    let typed = typed.to_lowercase();
    let done: Vec<String> = parse(done).iter().map(|t| t.to_lowercase()).collect();
    let mut found: Vec<String> = known
        .iter()
        .filter(|k| {
            let lower = k.to_lowercase();
            lower.contains(&typed) && lower != typed && !done.contains(&lower)
        })
        .cloned()
        .collect();
    found.sort_by_key(|k| !k.to_lowercase().starts_with(&typed));
    found.truncate(6);
    found
}
