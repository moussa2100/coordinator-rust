//! The board: a Kanban view of the open project's tasks, one column per status.
//! Click a card to open its editor.

use crate::app::{Action, AgentApp, TaskRow};
use crate::db::Status;
use crate::ui::theme::{self, icon, Palette, BODY_STRONG, LABEL, RADIUS_LG, TITLE};
use crate::ui::{press, tag_field};
use rune::{col, el, row, text, El, ScrollSpec};

/// Width of one status column on the board, in points.
const COLUMN_W: f32 = 230.0;

pub fn view(s: &AgentApp, p: &Palette) -> El {
    let Some(project) = s.active_project.as_ref() else {
        return col()
            .grow(1.0)
            .min_h(0.0)
            .w_full()
            .padding(16.0)
            .center()
            .child(theme::detail(p, "Open a project to see and add its tasks."));
    };
    let tag = s.tag_filter.as_deref();
    let shown: Vec<&TaskRow> = s
        .task_rows
        .iter()
        .filter(|r| in_filter(r, tag))
        .collect();

    let mut body = col()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .child(header(s, p, &project.name));
    if let Some(err) = s.task_error.as_deref() {
        body = body.child(text(err).font(LABEL).color(p.danger).wrap());
    }
    let columns: Vec<El> = Status::ALL
        .into_iter()
        .map(|status| column(p, status, &shown))
        .collect();
    body.child(
        row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(10.0)
            .scroll_x()
            .children(columns),
    )
}

/// The project name, the task count, and the tag filter chips.
fn header(s: &AgentApp, p: &Palette, project_name: &str) -> El {
    let tag = s.tag_filter.as_deref();
    let mut chips: Vec<El> = vec![
        theme::chip(p, "All tags", tag.is_none()).on_press(press(Action::FilterTag(None))),
    ];
    for name in all_tags(&s.task_rows) {
        let active = tag == Some(name.as_str());
        chips.push(theme::chip(p, name.as_str(), active).on_press(press(Action::FilterTag(Some(name)))));
    }
    col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(text(project_name).font(TITLE).color(p.text).truncate())
                .child(theme::detail(p, format!("{} task(s)", s.task_rows.len()))),
        )
        .child(row().w_full().gap(6.0).scroll_x().children(chips))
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

/// The icon shown with a status name in the column headers.
fn status_icon(status: Status) -> &'static str {
    match status {
        Status::Planned => icon::PLANNED,
        Status::Todo => icon::TODO,
        Status::InProgress => icon::IN_PROGRESS,
        Status::Canceled => icon::CANCELED,
        Status::Done => icon::DONE,
    }
}

/// One status column: its header with a + button that opens the new task editor, then the cards.
fn column(p: &Palette, status: Status, rows: &[&TaskRow]) -> El {
    let cards: Vec<El> = rows
        .iter()
        .copied()
        .filter(|r| r.task.status == status)
        .map(|r| task_card(p, r))
        .collect();
    let count = cards.len();
    col()
        .w(COLUMN_W)
        .h_full()
        .min_h(0.0)
        .radius(RADIUS_LG)
        .fill(p.sunken)
        .border(1.0, p.border_subtle)
        .padding(10.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(theme::icon(status_icon(status), 14.0, p.text_secondary))
                .child(text(status.label()).font(BODY_STRONG).color(p.text))
                .child(text(count.to_string()).font(LABEL).color(p.text_tertiary))
                .child(el().grow(1.0))
                .child(theme::icon_button(p, icon::PLUS).on_press(press(Action::NewTask(status)))),
        )
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .gap(8.0)
                .scroll(ScrollSpec::default())
                .children(cards),
        )
}

/// One task card: number, Jira ticket, title (click to open), tags, the move arrows and session count.
fn task_card(p: &Palette, entry: &TaskRow) -> El {
    let task = &entry.task;
    let id = task.id;
    let mut head = row_of().child(theme::detail(p, format!("#{id}")));
    if !task.jira_ticket.is_empty() {
        head = head.child(theme::detail(p, task.jira_ticket.as_str()));
    }
    let mut card = theme::card(p)
        .child(head)
        .child(
            text(task.title.as_str())
                .font(BODY_STRONG)
                .color(p.text)
                .wrap()
                .on_press(press(Action::OpenTaskDetail(id))),
        );
    if !task.tags.is_empty() {
        let chips: Vec<El> = task.tags.iter().map(|t| tag_field::tag_chip(t)).collect();
        card = card.child(row_of().w_full().gap(4.0).children(chips));
    }
    card.child(
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(theme::icon_button(p, icon::MOVE_LEFT).on_press(press(Action::SetStatus(id, task.status.shift(-1)))))
            .child(el().grow(1.0))
            .child(theme::ghost(p, "Details").on_press(press(Action::OpenTaskDetail(id))))
            .child(theme::icon_button(p, icon::MOVE_RIGHT).on_press(press(Action::SetStatus(id, task.status.shift(1)))))
            .child(theme::detail(p, format!("{} session(s)", entry.sessions.len()))),
    )
}

/// A row with the default centre alignment, for chips and short labels.
fn row_of() -> El {
    row().w_full().gap(6.0).center_y()
}
