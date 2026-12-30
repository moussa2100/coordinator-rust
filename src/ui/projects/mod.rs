//! The Projects page: an add form, totals over all projects, then one card per saved project.
//! It fills the content area like the board. Opening a project makes it the working folder.

mod add_strip;
mod card;

use crate::app::AgentApp;
use crate::db::Status;
use crate::ui::theme::{self, Palette, LABEL, TITLE};
use rune::{col, el, row, text, El, ScrollSpec};

/// The whole page: the add form, its error if any, the totals, then the project cards.
pub fn view(s: &AgentApp, p: &Palette) -> El {
    let cards: Vec<El> = if s.projects.is_empty() {
        vec![theme::detail(p, "No projects yet. Add a project folder above to group its tasks and sessions.")]
    } else {
        s.projects
            .iter()
            .enumerate()
            .map(|(i, project)| card::view(s, p, i, project))
            .collect()
    };
    let mut body = col()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .padding(12.0)
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(add_strip::view(s, p));
    if let Some(err) = s.project_error.as_deref() {
        body = body.child(text(err).font(LABEL).color(p.danger).wrap());
    }
    body = body.child(stat_tiles(s, p)).child(
        col()
            .w_full()
            .gap(8.0)
            .child(theme::caption(p, &format!("Saved projects ({})", s.projects.len())))
            .children(cards),
    );
    if !s.archived_projects.is_empty() {
        body = body.child(archived_list(s, p));
    }
    body
}

/// The archived projects, under their own caption. Each has a Restore button.
fn archived_list(s: &AgentApp, p: &Palette) -> El {
    let rows: Vec<El> = s
        .archived_projects
        .iter()
        .map(|project| card::archived_view(p, project))
        .collect();
    col()
        .w_full()
        .gap(8.0)
        .child(theme::caption(p, &format!("Archived ({})", s.archived_projects.len())))
        .children(rows)
}

/// Four totals over every project: projects, tasks, tasks in progress and tasks done.
fn stat_tiles(s: &AgentApp, p: &Palette) -> El {
    let tasks: usize = s.project_stats.values().map(|sum| sum.total()).sum();
    let in_progress: usize = s.project_stats.values().map(|sum| sum.count(Status::InProgress)).sum();
    let done: usize = s.project_stats.values().map(|sum| sum.count(Status::Done)).sum();
    row()
        .w_full()
        .gap(8.0)
        .child(stat_tile(p, "Projects", s.projects.len()))
        .child(stat_tile(p, "Tasks", tasks))
        .child(stat_tile(p, "In progress", in_progress))
        .child(stat_tile(p, "Done", done))
}

/// One total: a small caption over a large number, on a card.
fn stat_tile(p: &Palette, label: &str, value: usize) -> El {
    el().grow(1.0).min_w(0.0).child(
        theme::card(p)
            .child(theme::caption(p, label))
            .child(text(value.to_string()).font(TITLE).color(p.text)),
    )
}
