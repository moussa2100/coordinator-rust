//! The task editor: a dialog over the window with the task's fields, tags, folders, prompt, notes,
//! and the sessions linked to it.

use crate::app::{Action, AgentApp, TaskDraft, TaskRow};
use crate::db::Status;
use crate::sessions::Agent;
use crate::tab::Tab;
use crate::ui::theme::{self, Palette, BODY, BODY_STRONG, LABEL, RADIUS_XL, TITLE};
use crate::ui::{press, tag_field};
use rune::{col, el, row, text, text_input, El, ScrollSpec, Tx};

/// The editor panel. The window wraps it in a dialog overlay.
pub fn panel(s: &AgentApp, p: &Palette) -> El {
    let Some(draft) = s.task_detail.as_ref() else {
        return el();
    };
    let saved = draft
        .task_id
        .and_then(|id| s.task_rows.iter().find(|r| r.task.id == id));
    let title = match draft.task_id {
        Some(id) => format!("Task #{id}"),
        None => "New task".to_string(),
    };
    let save_label = if saved.is_some() {
        "Save changes"
    } else {
        "Create task"
    };

    let mut footer = row().w_full().gap(8.0).center_y().child(
        theme::primary(p, save_label).on_press(press(Action::SaveTaskDetail)),
    );
    if let Some(r) = saved {
        footer = footer
            .child(el().grow(1.0))
            .child(theme::danger_text(p, "Delete task").on_press(press(Action::DeleteTask(r.task.id))));
    }

    col()
        .w(640.0)
        .h(680.0)
        .radius(RADIUS_XL)
        .fill(p.overlay)
        .border(1.0, p.border)
        .padding(20.0)
        .gap(12.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(text(title).font(TITLE).color(p.text).grow(1.0))
                .child(theme::icon_button(p, theme::icon::CLOSE).on_press(press(Action::CloseTaskDetail))),
        )
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .gap(12.0)
                .scroll(ScrollSpec::default())
                .children(body(s, p, draft, saved)),
        )
        .child(footer)
}

/// Every field of the editor, top to bottom, then the sessions section for a saved task.
fn body(s: &AgentApp, p: &Palette, draft: &TaskDraft, saved: Option<&TaskRow>) -> Vec<El> {
    let mut out: Vec<El> = Vec::new();
    if let Some(err) = s.task_error.as_deref() {
        out.push(text(err).font(LABEL).color(p.danger).wrap());
    }
    out.push(status_row(p, draft, saved));
    out.push(field(p, "Title", theme::input_line(p, line(&draft.title, "task-title", "What needs doing?", p, |d| &mut d.title)).w_full()));
    out.push(tags_field(s, p, draft));
    out.push(field(p, "Jira ticket", theme::input_line(p, line(&draft.jira_ticket, "task-jira", "PROJ-123", p, |d| &mut d.jira_ticket)).w_full()));
    out.push(field(p, "Description", theme::input_area(p, area(&draft.description, "task-description", p, |d| &mut d.description))));
    out.push(field(p, "Context brief. Sent to every session started under this task.", theme::input_area(p, area(&draft.brief, "task-brief", p, |d| &mut d.brief))));
    out.push(folders_field(p, draft));
    out.push(field(p, "Prompt", prompt_field(p, draft)));
    out.push(field(p, "Notes", theme::input_area(p, area(&draft.notes, "task-notes", p, |d| &mut d.notes))));
    if let Some(r) = saved {
        out.push(sessions_section(s, p, r));
    }
    out
}

/// A label above one field.
fn field(p: &Palette, label: &str, input: El) -> El {
    col()
        .w_full()
        .gap(6.0)
        .child(theme::detail(p, label))
        .child(input)
}

/// A one-line text field bound to a draft field. `pick` finds that field in the draft.
fn line(
    edit: &rune::TextEdit,
    key: &'static str,
    hint: &str,
    p: &Palette,
    pick: fn(&mut TaskDraft) -> &mut rune::TextEdit,
) -> El {
    text_input(edit, BODY)
        .key(key)
        .label(hint)
        .single_line()
        .grow(1.0)
        .color(p.text)
        .placeholder(hint, p.text_tertiary)
        .on_edit_opt(move |s: &mut AgentApp| s.task_detail.as_mut().map(pick))
}

/// A multi-line text field bound to a draft field.
fn area(
    edit: &rune::TextEdit,
    key: &'static str,
    p: &Palette,
    pick: fn(&mut TaskDraft) -> &mut rune::TextEdit,
) -> El {
    text_input(edit, BODY)
        .key(key)
        .min_h(72.0)
        .color(p.text)
        .on_edit_opt(move |s: &mut AgentApp| s.task_detail.as_mut().map(pick))
}

/// The status choices. A saved task's status is written at once; a new task keeps it until Create.
fn status_row(p: &Palette, draft: &TaskDraft, saved: Option<&TaskRow>) -> El {
    let current = saved.map_or(draft.status, |r| r.task.status);
    let chips: Vec<El> = Status::ALL
        .into_iter()
        .map(|st| {
            let action = match saved {
                Some(r) => Action::SetStatus(r.task.id, st),
                None => Action::DraftStatus(st),
            };
            theme::chip(p, st.label(), st == current).on_press(press(action))
        })
        .collect();
    col()
        .w_full()
        .gap(6.0)
        .child(theme::detail(p, "Status"))
        .child(row().w_full().gap(4.0).scroll_x().children(chips))
}

/// The tags field, the suggestions for the tag being typed, and the tags so far as chips.
fn tags_field(s: &AgentApp, p: &Palette, draft: &TaskDraft) -> El {
    let typed_text = draft.tags.text.clone();
    let start = typed_text.rfind(',').map_or(0, |i| i + 1);
    let typed = typed_text[start..].trim().to_string();
    let found = tag_field::suggestions(&s.known_tags, &typed_text[..start], &typed);
    let input = text_input(&draft.tags, BODY)
        .key("task-tags")
        .label("Tags, comma separated")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .placeholder("backend, urgent", p.text_tertiary)
        .on_edit_opt(|s: &mut AgentApp| s.task_detail.as_mut().map(|d| &mut d.tags))
        .on_submit(submit_tag);
    let suggestions: Vec<El> = found
        .iter()
        .map(|name| tag_field::tag_chip(name).on_press(press(Action::PickTag(name.clone()))))
        .collect();
    let current: Vec<El> = tag_field::parse(&typed_text)
        .iter()
        .map(|name| tag_field::tag_chip(name))
        .collect();
    let mut column = field(p, "Tags (comma separated)", theme::input_line(p, input).w_full());
    if !suggestions.is_empty() {
        column = column.child(row().w_full().gap(4.0).children(suggestions));
    }
    column.child(row().w_full().gap(4.0).children(current))
}

/// Enter in the tag field completes the tag with the first suggestion.
fn submit_tag(s: &mut AgentApp, _tx: &mut Tx) {
    s.apply(Action::SubmitTag);
}

/// Extra folders the task's sessions can read, with Remove, and the Add folder button.
fn folders_field(p: &Palette, draft: &TaskDraft) -> El {
    let mut rows: Vec<El> = Vec::new();
    for (index, repo) in draft.repos.iter().enumerate() {
        rows.push(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(el().grow(1.0).min_w(0.0).child(text(repo.as_str()).font(BODY).color(p.text).truncate()))
                .child(theme::danger_text(p, "Remove").on_press(press(Action::RemoveDraftRepo(index)))),
        );
    }
    field(
        p,
        "Extra folders. The task's sessions can read them, too.",
        col().w_full().gap(6.0).children(rows),
    )
    .child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(theme::ghost(p, "Add folder").on_press(press(Action::PickDraftRepo)))
            .child(theme::detail(p, "Brief and folders apply to sessions started after you save.")),
    )
}

/// The prompt, with a button that copies it to the clipboard.
fn prompt_field(p: &Palette, draft: &TaskDraft) -> El {
    col()
        .w_full()
        .gap(6.0)
        .child(theme::input_area(p, area(&draft.prompt, "task-prompt", p, |d| &mut d.prompt)))
        .child(
            row()
                .w_full()
                .child(theme::ghost(p, "Copy prompt").on_press(copy_prompt)),
        )
}

/// Copies the prompt in the editor to the clipboard.
fn copy_prompt(s: &mut AgentApp, tx: &mut Tx) {
    if let Some(draft) = s.task_detail.as_ref() {
        tx.copy(draft.prompt.text.clone());
    }
}

/// The sessions linked to a saved task, the controls to start or attach one, and the sessions in the folder to pick from.
fn sessions_section(s: &AgentApp, p: &Palette, r: &TaskRow) -> El {
    let task_id = r.task.id;
    let pending = s
        .tabs
        .iter()
        .any(|t| t.task_id == Some(task_id) && t.session_id.is_none());
    let mut out = col()
        .w_full()
        .gap(8.0)
        .child(el().w_full().h(1.0).fill(p.border_subtle))
        .child(text(format!("Sessions ({})", r.sessions.len())).font(BODY_STRONG).color(p.text))
        .child(agent_chips(p, s.agent));
    out = out.child(
        theme::primary(p, format!("New {} session", s.agent.label()))
            .on_press(press(Action::NewTaskSession(task_id))),
    );
    if pending {
        out = out.child(theme::detail(p, "A new session is starting. It is linked here once its transcript appears."));
    }
    for link in &r.sessions {
        out = out.child(linked_session(p, link, task_id));
    }
    out = out.child(attach_list(s, p, task_id));
    out
}

/// Segmented agent chips for the sessions section.
fn agent_chips(p: &Palette, current: Agent) -> El {
    let chips: Vec<El> = Agent::ALL
        .into_iter()
        .map(|a| theme::chip(p, a.label(), a == current).on_press(press(Action::SetAgent(a))))
        .collect();
    row().w_full().gap(4.0).children(chips)
}

fn linked_session(p: &Palette, link: &crate::db::TaskSession, task_id: i64) -> El {
    let agent = Agent::from_key(&link.agent);
    let who = agent.map_or(link.agent.as_str(), |a| a.label());
    let mut actions = row().w_full().gap(6.0).center_y();
    if let Some(agent) = agent {
        let mut tab = Tab::resume(agent, &link.session_id, &link.cwd, &link.title);
        tab.brief_task = Some(task_id);
        actions = actions
            .child(theme::ghost(p, "Open").on_press(press(Action::OpenTab(tab))))
            .child(theme::ghost(p, "Unlink").on_press(press(Action::Unlink(task_id, agent, link.session_id.clone()))));
    }
    theme::card(p)
        .child(text(link.title.as_str()).font(BODY_STRONG).color(p.text).truncate())
        .child(theme::detail(p, format!("{who} · {}", link.cwd)).truncate())
        .child(actions)
}

/// The sessions of the sidebar's folder, each with an Attach button that links it to the task.
fn attach_list(s: &AgentApp, p: &Palette, task_id: i64) -> El {
    let mut out = col()
        .w_full()
        .gap(6.0)
        .child(theme::caption(p, "Attach an existing session"));
    if s.sessions.is_empty() {
        return out.child(theme::detail(p, "No sessions for this agent in the project folder to attach."));
    }
    for (index, sess) in s.sessions.iter().enumerate() {
        out = out.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().grow(1.0).min_w(0.0).child(text(sess.name.as_str()).font(BODY).color(p.text).truncate()))
                .child(theme::ghost(p, "Attach").on_press(press(Action::Attach(task_id, index)))),
        );
    }
    out
}
