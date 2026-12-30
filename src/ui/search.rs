//! The search box in the sidebar and its results, which replace the session list while a search is active.

use crate::app::{Action, AgentApp};
use crate::search::SearchHit;
use crate::tab::Tab;
use crate::ui::sidebar::age;
use crate::ui::theme::{self, Palette, BODY, BODY_STRONG, LABEL};
use crate::ui::press;
use rune::{col, el, row, text, text_input, El, ScrollSpec, Tx};

/// The search field with its Find and clear buttons.
pub fn field(s: &AgentApp, p: &Palette) -> El {
    let input = text_input(&s.search_text, BODY)
        .key("search")
        .label("Search past sessions")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .placeholder("Search past sessions", p.text_tertiary)
        .on_edit(|s: &mut AgentApp| &mut s.search_text)
        .on_submit(submit_search);
    row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            theme::input_line(
                p,
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(8.0)
                    .center_y()
                    .child(theme::icon(theme::icon::SEARCH, 14.0, p.text_tertiary))
                    .child(input),
            )
            .grow(1.0),
        )
        .child(theme::ghost(p, "Find").on_press(submit_search))
        .child(theme::icon_button(p, theme::icon::CLOSE).on_press(press(Action::SearchClear)))
}

/// Starts a search for the text in the field. Empty text does nothing.
fn submit_search(s: &mut AgentApp, _tx: &mut Tx) {
    let query = s.search_text.text.trim().to_string();
    if !query.is_empty() {
        s.apply(Action::SearchStart(query));
    }
}

/// The search results, or None when no search is active.
pub fn results(s: &AgentApp, p: &Palette) -> Option<El> {
    if s.search.query.is_empty() {
        return None;
    }
    let count = s.search.hits.len();
    let status_line = if s.search.running {
        "Searching...".to_string()
    } else if count > 0 {
        format!("{count} session(s) found")
    } else {
        "No sessions match.".to_string()
    };
    let rows: Vec<El> = s.search.hits.iter().map(|hit| hit_row(s, p, hit)).collect();
    Some(
        col()
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .gap(6.0)
            .child(theme::detail(p, status_line))
            .child(
                col()
                    .grow(1.0)
                    .min_h(0.0)
                    .w_full()
                    .gap(6.0)
                    .scroll(ScrollSpec::default())
                    .children(rows),
            ),
    )
}

/// One result: name, folder, snippet, age and an Open button.
fn hit_row(s: &AgentApp, p: &Palette, hit: &SearchHit) -> El {
    // A session with no recorded folder opens in the project folder, as in open_session.
    let cwd = if hit.cwd.is_empty() {
        s.new_cwd.as_str()
    } else {
        hit.cwd.as_str()
    };
    let folder = if hit.cwd.is_empty() {
        "(unknown folder)"
    } else {
        hit.cwd.as_str()
    };
    let tab = Tab::resume(hit.agent, &hit.id, cwd, &hit.name);
    let mut card = theme::card(p)
        .child(text(hit.name.as_str()).font(BODY_STRONG).color(p.text).truncate())
        .child(theme::detail(p, folder).truncate());
    if !hit.snippet.is_empty() {
        card = card.child(text(hit.snippet.as_str()).font(LABEL).color(p.text_secondary).wrap().max_lines(2));
    }
    card.child(
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(text(age(hit.modified)).font(LABEL).color(p.text_tertiary))
            .child(el().grow(1.0))
            .child(theme::ghost(p, "Open").on_press(press(Action::OpenTab(tab)))),
    )
}
