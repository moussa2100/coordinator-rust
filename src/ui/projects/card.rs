//! One saved project on the Projects page: its name and folder, a bar of task statuses,
//! the counts, and the Open board and Remove actions.

use crate::app::{Action, AgentApp};
use crate::db::{Project, ProjectSummary, Status};
use crate::ui::press;
use crate::ui::theme::{self, Palette, BODY_STRONG, LABEL, RADIUS_SM};
use rune::{el, row, text, Color, El};

/// The colour of a status in the bar and the legend.
fn status_color(p: &Palette, status: Status) -> Color {
    match status {
        Status::Planned => p.text_tertiary,
        Status::Todo => p.text_secondary,
        Status::InProgress => p.accent,
        Status::Canceled => p.danger.alpha(0.5),
        Status::Done => p.success,
    }
}

/// The card for the project at `index` in the list. The current project gets an accent border and a "Current" label.
pub fn view(s: &AgentApp, p: &Palette, index: usize, project: &Project) -> El {
    let is_current = s.active_project.as_ref().is_some_and(|a| a.id == project.id);
    let summary = s.project_stats.get(&project.id).copied().unwrap_or_default();
    let mut head = row().w_full().gap(8.0).center_y().child(
        el().grow(1.0).min_w(0.0).child(text(project.name.as_str()).font(BODY_STRONG).color(p.text).truncate()),
    );
    if project.pinned {
        head = head.child(text("Pinned").font(LABEL).color(p.accent));
    }
    if is_current {
        head = head.child(text("Current").font(LABEL).color(p.success));
    }
    theme::card(p)
        .border(1.0, if is_current { p.accent.alpha(0.5) } else { p.border_subtle })
        .child(head)
        .child(theme::detail(p, project.path.as_str()).truncate())
        .child(status_bar(p, &summary))
        .child(legend(p, &summary))
        .child(theme::detail(p, format!("{} task(s) · {} linked session(s)", summary.total(), summary.sessions)))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(theme::ghost(p, "Open board").on_press(press(Action::OpenProject(index))))
                .child(theme::ghost(p, if project.pinned { "Unpin" } else { "Pin" }).on_press(press(Action::TogglePin(project.id))))
                .child(theme::ghost(p, "Archive").on_press(press(Action::SetProjectArchived(project.id, true))))
                .child(el().grow(1.0))
                .child(theme::danger_text(p, "Remove").on_press(press(Action::RemoveProject(index)))),
        )
}

/// One archived project in the Archived section: its name and folder, with a Restore button.
pub fn archived_view(p: &Palette, project: &Project) -> El {
    theme::card(p)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    el().grow(1.0).min_w(0.0).child(
                        text(project.name.as_str())
                            .font(BODY_STRONG)
                            .color(p.text_secondary)
                            .truncate(),
                    ),
                )
                .child(theme::ghost(p, "Restore").on_press(press(Action::SetProjectArchived(project.id, false)))),
        )
        .child(theme::detail(p, project.path.as_str()).truncate())
}

/// A bar split by task status, each part as wide as its share of the tasks. An empty track when there are none.
fn status_bar(p: &Palette, summary: &ProjectSummary) -> El {
    let mut bar = row().w_full().h(8.0).radius(RADIUS_SM).clip_rounded(RADIUS_SM).fill(p.sunken);
    for status in Status::ALL {
        let n = summary.count(status);
        if n > 0 {
            bar = bar.child(el().h_full().grow(n as f32).fill(status_color(p, status)));
        }
    }
    bar
}

/// One dot and count per status that has tasks, such as "2 to do". Says "No tasks yet." when there are none.
fn legend(p: &Palette, summary: &ProjectSummary) -> El {
    let mut line = row().w_full().gap(12.0).center_y();
    let mut any = false;
    for status in Status::ALL {
        let n = summary.count(status);
        if n == 0 {
            continue;
        }
        any = true;
        line = line.child(
            row()
                .gap(6.0)
                .center_y()
                .child(theme::dot(status_color(p, status)))
                .child(text(format!("{n} {}", status.label().to_lowercase())).font(LABEL).color(p.text_secondary)),
        );
    }
    if any {
        line
    } else {
        theme::detail(p, "No tasks yet.")
    }
}
