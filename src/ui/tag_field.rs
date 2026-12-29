//! Tag input helpers: parsing the comma-separated text, suggesting known tags, and the tag chips.

use crate::ui::theme::{self, LABEL, RADIUS_SM};
use rune::{el, text, El};

/// The tags in a comma-separated string, trimmed, with blanks dropped.
pub fn parse(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// The text after completing the tag being typed with `name`: the earlier tags, then `name`, then a comma.
pub fn complete(text: &str, name: &str) -> String {
    let start = text.rfind(',').map_or(0, |i| i + 1);
    let head = text[..start].trim();
    let joined = if head.is_empty() {
        name.to_string()
    } else {
        format!("{head} {name}")
    };
    format!("{joined}, ")
}

/// Known tags that contain `typed` (case ignored), prefix matches first, excluding tags already
/// listed before the current one and the exact typed name. Empty when nothing is typed.
pub fn suggestions(known: &[String], done: &str, typed: &str) -> Vec<String> {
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

/// A tag as a chip in its own colour, which comes from its name.
pub fn tag_chip(name: &str) -> El {
    let color = theme::tag_color(name);
    el()
        .h(22.0)
        .px(8.0)
        .radius(RADIUS_SM)
        .center_y()
        .fill(color.alpha(0.16))
        .border(1.0, color.alpha(0.35))
        .child(text(name).font(LABEL).color(color))
}
