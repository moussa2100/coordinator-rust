//! The board: a Kanban view of the open project's tasks, one column per status.
//! Click a card to open its editor.

use crate::app::{Action, AgentApp, TaskRow};
use crate::db::Status;
use crate::ui::theme::{self, icon, Palette, BODY, BODY_STRONG, LABEL, RADIUS_LG, TITLE};
use crate::ui::{press, tag_field};
use rune::{col, el, row, text, text_input, El, Icon, Key, KeyEvent, Mods, ScrollSpec, Tx};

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
    let shown = visible_rows(s);

    let mut body = col()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .padding(12.0)
        .gap(10.0)
        .focusable(true)
        .on_key(board_key)
        .child(header(s, p, &project.name));
    if let Some(err) = s.task_error.as_deref() {
        body = body.child(text(err).font(LABEL).color(p.danger).wrap());
    }
    let columns: Vec<El> = Status::ALL
        .into_iter()
        .map(|status| column(p, status, &shown, s.selected_task))
        .collect();
    body = body.child(
        row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(10.0)
            .scroll_x()
            .children(columns),
    );
    if let Some(bar) = undo_bar(s, p) {
        body = body.child(bar);
    }
    body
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
        .child(search_field(s, p))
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
fn status_icon(status: Status) -> &'static Icon {
    match status {
        Status::Planned => icon::PLANNED,
        Status::Todo => icon::TODO,
        Status::InProgress => icon::IN_PROGRESS,
        Status::Canceled => icon::CANCELED,
        Status::Done => icon::DONE,
    }
}

/// One status column: its header with a + button that opens the new task editor, then the cards.
fn column(p: &Palette, status: Status, rows: &[&TaskRow], selected: Option<i64>) -> El {
    let cards: Vec<El> = rows
        .iter()
        .copied()
        .filter(|r| r.task.status == status)
        .map(|r| task_card(p, r, selected))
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
fn task_card(p: &Palette, entry: &TaskRow, selected: Option<i64>) -> El {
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
    if selected == Some(id) {
        card = card.border(2.0, p.accent);
    }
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

/// The tasks the board shows: the tag filter and the board search applied, minus a task whose delete is pending.
fn visible_rows(s: &AgentApp) -> Vec<&TaskRow> {
    let tag = s.tag_filter.as_deref();
    let query = s.board_search.text.as_str();
    let hidden = s.pending_delete_id();
    s.task_rows
        .iter()
        .filter(|r| in_filter(r, tag) && in_search(r, query) && Some(r.task.id) != hidden)
        .collect()
}

/// Whether a task matches the board search: its title, description or a tag, ignoring case.
fn in_search(row: &TaskRow, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    let task = &row.task;
    task.title.to_lowercase().contains(&q)
        || task.description.to_lowercase().contains(&q)
        || task.tags.iter().any(|t| t.to_lowercase().contains(&q))
}

/// The board search box with its clear button.
fn search_field(s: &AgentApp, p: &Palette) -> El {
    let input = text_input(&s.board_search, BODY)
        .key("board-search")
        .label("Search tasks")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .placeholder("Search title, description or tags", p.text_tertiary)
        .on_edit(|s: &mut AgentApp| &mut s.board_search);
    row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(theme::input_line(p, input).grow(1.0))
        .child(theme::icon_button(p, icon::CLOSE).on_press(press(Action::BoardSearchClear)))
}

/// The bar at the foot of the board while a delete or move can still be undone.
fn undo_bar(s: &AgentApp, p: &Palette) -> Option<El> {
    let message = s.undo_text()?;
    Some(
        row()
            .w_full()
            .padding(10.0)
            .gap(10.0)
            .center_y()
            .radius(RADIUS_LG)
            .fill(p.raised)
            .border(1.0, p.border)
            .child(text(message).font(BODY).color(p.text).grow(1.0).truncate())
            .child(theme::ghost(p, "Undo").on_press(press(Action::UndoPending))),
    )
}

/// What a key does on the board.
enum KeyStep {
    /// Not the board's key. Rune's focus handling gets it.
    Ignore,
    /// The board's key, with nothing to change.
    Idle,
    /// The board's key, with this change.
    Run(Action),
}

/// Maps a key to a board step. With no card selected, an arrow selects the first card on the board.
fn key_step(rows: &[&TaskRow], selected: Option<i64>, key: &Key) -> KeyStep {
    let arrow = matches!(key, Key::Left | Key::Right | Key::Up | Key::Down);
    let Some(current) = selected.and_then(|id| rows.iter().position(|r| r.task.id == id)) else {
        let first = Status::ALL
            .into_iter()
            .find_map(|st| rows.iter().find(|r| r.task.status == st));
        return match first {
            Some(row) if arrow => KeyStep::Run(Action::SelectTask(Some(row.task.id))),
            _ => KeyStep::Ignore,
        };
    };
    let (id, status) = (rows[current].task.id, rows[current].task.status);
    match key {
        Key::Left | Key::Right => {
            let target = status.shift(if *key == Key::Left { -1 } else { 1 });
            if target == status {
                KeyStep::Idle
            } else {
                KeyStep::Run(Action::SetStatus(id, target))
            }
        }
        Key::Up | Key::Down => {
            let column: Vec<i64> = rows
                .iter()
                .filter(|r| r.task.status == status)
                .map(|r| r.task.id)
                .collect();
            let Some(pos) = column.iter().position(|&x| x == id) else {
                return KeyStep::Idle;
            };
            let next = if *key == Key::Up { pos.checked_sub(1) } else { Some(pos + 1) };
            match next.and_then(|n| column.get(n)) {
                Some(&next_id) => KeyStep::Run(Action::SelectTask(Some(next_id))),
                None => KeyStep::Idle,
            }
        }
        Key::Enter => KeyStep::Run(Action::OpenTaskDetail(id)),
        _ => KeyStep::Ignore,
    }
}

/// Keyboard control of the board: arrows move or select cards, Enter opens the selected card.
/// Rune sends a focused text field's keys to the field, so the search box keeps its keys.
fn board_key(s: &mut AgentApp, ev: &KeyEvent, _tx: &mut Tx) -> bool {
    if s.overlay_open() || ev.mods != Mods::default() {
        return false;
    }
    let step = {
        let rows = visible_rows(s);
        key_step(&rows, s.selected_task, &ev.key)
    };
    match step {
        KeyStep::Ignore => false,
        KeyStep::Idle => true,
        KeyStep::Run(action) => {
            s.apply(action);
            true
        }
    }
}
