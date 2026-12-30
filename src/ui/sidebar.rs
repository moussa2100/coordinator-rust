//! Left panel: a floating card with the navigation, the agent and task pickers, search,
//! and the session list. With a task selected, the list shows that task's linked sessions.

use crate::app::{Action, AgentApp, Page, TaskRow};
use crate::db::TaskSession;
use crate::hooks::RunState;
use crate::sessions::{Agent, SessionInfo};
use crate::tab::Tab;
use crate::ui::theme::{self, icon, Palette, BODY, BODY_STRONG, CONTROL_H, LABEL, NAV_H, RADIUS_MD, TITLE};
use crate::ui::{press, search, status};
use rune::{col, el, row, text, Color, El, Icon, ScrollSpec};
use std::time::SystemTime;

pub fn view(s: &AgentApp, p: &Palette) -> El {
    if s.sidebar_collapsed {
        return rail(s, p);
    }
    col()
        .key("sidebar")
        .w(s.sidebar_width)
        .h_full()
        .min_h(0.0)
        .radius(14.0)
        .fill(p.sidebar)
        .border(1.0, p.border_subtle)
        .padding(12.0)
        .gap(10.0)
        .child(brand(p))
        .children(attention(s, p))
        .child(nav(s, p))
        .child(agent_chips(s, p))
        .child(task_picker(s, p))
        .child(search::field(s, p))
        .child(list(s, p))
        .child(summary(s, p))
}

/// The collapsed sidebar: an icon rail with the expand button and the three navigation icons.
fn rail(s: &AgentApp, p: &Palette) -> El {
    col()
        .key("sidebar")
        .w(theme::SIDEBAR_RAIL_W)
        .h_full()
        .min_h(0.0)
        .radius(14.0)
        .fill(p.sidebar)
        .border(1.0, p.border_subtle)
        .padding(8.0)
        .gap(6.0)
        .child(rail_item(p, icon::SIDEBAR, "Show sidebar", false, Action::ToggleSidebar))
        .child(rail_item(p, icon::TERMINAL, "Sessions", s.page == Page::Sessions, Action::ShowSessions))
        .child(rail_item(p, icon::KANBAN, "Board", s.page == Page::Board, Action::ShowBoard))
        .child(rail_item(p, icon::FOLDER, "Projects", s.page == Page::Projects, Action::ShowProjects))
}

/// One icon in the collapsed rail. The label is shown as a tooltip.
fn rail_item(p: &Palette, glyph: &'static Icon, label: &str, active: bool, action: Action) -> El {
    el()
        .w_full()
        .h(NAV_H)
        .radius(RADIUS_MD)
        .center()
        .fill(if active { p.accent_soft } else { Color::TRANSPARENT })
        .hover_fill(p.control)
        .focusable(true)
        .role("button")
        .help(label.to_owned())
        .on_press(press(action))
        .child(theme::icon(glyph, 18.0, if active { p.accent } else { p.text_secondary }))
}

fn brand(p: &Palette) -> El {
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            el()
                .size(26.0, 26.0)
                .radius(theme::RADIUS_MD)
                .fill(p.accent_solid)
                .center()
                .child(text("F").font(BODY_STRONG).color(Color::WHITE)),
        )
        .child(text("Fleet").font(TITLE).color(p.text))
        .child(el().grow(1.0))
        .child(theme::icon_button(p, icon::SIDEBAR).help("Hide sidebar").on_press(press(Action::ToggleSidebar)))
}

/// The "Needs you" section above the navigation: open tabs whose run waits for an answer, or
/// whose finished run nobody has looked at yet. Hidden when no tab needs the user.
fn attention(s: &AgentApp, p: &Palette) -> Option<El> {
    let rows: Vec<El> = s
        .tabs
        .iter()
        .enumerate()
        .filter(|(_, tab)| {
            matches!(s.run_states.get(&tab.key), Some(RunState::Waiting)) || s.unseen.contains(&tab.key)
        })
        .map(|(index, tab)| attention_row(s, p, index, tab))
        .collect();
    if rows.is_empty() {
        return None;
    }
    let header = theme::caption(p, &format!("Needs you · {}", rows.len()));
    Some(
        col()
            .w_full()
            .gap(6.0)
            .child(header)
            .child(
                col()
                    .w_full()
                    .gap(2.0)
                    .max_h(220.0)
                    .scroll(ScrollSpec::default())
                    .children(rows),
            ),
    )
}

/// One row of the "Needs you" section: the run's status dot and the tab's title. A click opens the tab.
fn attention_row(s: &AgentApp, p: &Palette, index: usize, tab: &Tab) -> El {
    let mut head = row()
        .w_full()
        .h(NAV_H)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(RADIUS_MD)
        .hover_fill(p.control)
        .focusable(true)
        .role("button")
        .on_press(press(Action::Activate(index)));
    if let Some(dot) = status::tab_badge(s, p, index) {
        head = head.child(dot);
    }
    head.child(
        el().grow(1.0).min_w(0.0).child(
            text(tab.title.as_str())
                .font(BODY)
                .color(p.text)
                .truncate(),
        ),
    )
}

fn nav(s: &AgentApp, p: &Palette) -> El {
    col()
        .w_full()
        .gap(2.0)
        .child(nav_item(p, icon::TERMINAL, "Sessions", s.sessions.len(), s.page == Page::Sessions, Action::ShowSessions))
        .child(nav_item(p, icon::KANBAN, "Board", s.task_rows.len(), s.page == Page::Board, Action::ShowBoard))
        .child(nav_item(p, icon::FOLDER, "Projects", s.projects.len(), s.page == Page::Projects, Action::ShowProjects))
}

/// One navigation row: an icon, the label and a count. The active row has the accent tint.
fn nav_item(p: &Palette, glyph: &'static Icon, label: &str, count: usize, active: bool, action: Action) -> El {
    row()
        .w_full()
        .h(NAV_H)
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(if active { p.accent_soft } else { Color::TRANSPARENT })
        .hover_fill(p.control)
        .focusable(true)
        .role("button")
        .on_press(press(action))
        .child(theme::icon(glyph, 16.0, if active { p.accent } else { p.text_secondary }))
        .child(
            el().grow(1.0).min_w(0.0).child(
                text(label)
                    .font(BODY)
                    .color(if active { p.text } else { p.text_secondary }),
            ),
        )
        .child(
            el()
                .px(7.0)
                .h(18.0)
                .radius(9.0)
                .center()
                .fill(p.control)
                .child(text(count.to_string()).font(LABEL).color(p.text_tertiary)),
        )
}

/// Segmented chips for the agents. Picking one changes the session list and the New button.
fn agent_chips(s: &AgentApp, p: &Palette) -> El {
    let chips: Vec<El> = Agent::ALL
        .into_iter()
        .map(|a| theme::chip(p, a.label(), a == s.agent).on_press(press(Action::SetAgent(a))))
        .collect();
    col()
        .w_full()
        .gap(6.0)
        .child(theme::caption(p, "Agent"))
        .child(row().w_full().gap(4.0).children(chips))
}

/// The task picker: a button that opens the list of tasks, and a clear button when one is chosen.
fn task_picker(s: &AgentApp, p: &Palette) -> El {
    let title = s.selected_row().map_or("All sessions", |r| r.task.title.as_str());
    let picker = row()
        .grow(1.0)
        .min_w(0.0)
        .h(CONTROL_H)
        .px(10.0)
        .radius(RADIUS_MD)
        .center_y()
        .fill(p.control)
        .hover_fill(p.control_hover)
        .border(1.0, p.border_subtle)
        .focusable(true)
        .role("button")
        .on_press(press(Action::ToggleTaskMenu))
        .child(
            el().grow(1.0).min_w(0.0).child(
                text(title).font(BODY).color(p.text).truncate(),
            ),
        )
        .child(theme::icon(icon::CARET_DOWN, 14.0, p.text_tertiary));
    let mut head = row().w_full().gap(6.0).center_y().child(picker);
    if s.selected_task.is_some() {
        head = head.child(theme::icon_button(p, icon::CLOSE).on_press(press(Action::SelectTask(None))));
    }
    let mut section = col()
        .w_full()
        .gap(6.0)
        .child(theme::caption(p, "Task"))
        .child(head);
    if s.task_menu_open {
        let mut items: Vec<El> = vec![menu_item(p, "All sessions", s.selected_task.is_none(), Action::SelectTask(None))];
        items.extend(s.task_rows.iter().map(|r| {
            menu_item(p, r.task.title.as_str(), s.selected_task == Some(r.task.id), Action::SelectTask(Some(r.task.id)))
        }));
        section = section.child(
            col()
                .w_full()
                .max_h(220.0)
                .radius(RADIUS_MD)
                .fill(p.overlay)
                .border(1.0, p.border)
                .padding(4.0)
                .gap(2.0)
                .scroll(ScrollSpec::default())
                .children(items),
        );
    }
    section
}

fn menu_item(p: &Palette, label: &str, active: bool, action: Action) -> El {
    row()
        .w_full()
        .h(NAV_H)
        .px(8.0)
        .center_y()
        .radius(RADIUS_MD)
        .fill(if active { p.accent_soft } else { Color::TRANSPARENT })
        .hover_fill(p.control)
        .focusable(true)
        .role("button")
        .on_press(press(action))
        .child(
            el().grow(1.0).min_w(0.0).child(
                text(label)
                    .font(BODY)
                    .color(if active { p.accent } else { p.text })
                    .truncate(),
            ),
        )
}

/// The list under the search box: search results while a search is active, else the task's
/// linked sessions, else the sessions in the project folder.
fn list(s: &AgentApp, p: &Palette) -> El {
    if let Some(results) = search::results(s, p) {
        return results;
    }
    match s.selected_row() {
        Some(row) => task_sessions(p, row),
        None => folder_sessions(s, p),
    }
}

/// A caption over a list that scrolls on its own, so the sidebar's other parts stay put.
fn list_frame(header: El, rows: Vec<El>) -> El {
    col()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(6.0)
        .child(header)
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .gap(6.0)
                .scroll(ScrollSpec::default())
                .children(rows),
        )
}

/// The sessions linked to the selected task, from any agent and folder.
fn task_sessions(p: &Palette, task: &TaskRow) -> El {
    let mut rows: Vec<El> = Vec::new();
    if task.sessions.is_empty() {
        rows.push(theme::detail(p, "No sessions linked to this task yet. Attach one in the task editor, or start a new session."));
    }
    rows.extend(task.sessions.iter().map(|link| task_session_row(p, link, task.task.id)));
    let header = theme::detail(p, format!("{} linked session(s)", task.sessions.len()));
    list_frame(header, rows)
}

fn task_session_row(p: &Palette, link: &TaskSession, task_id: i64) -> El {
    let agent = Agent::from_key(&link.agent);
    let who = agent.map_or(link.agent.as_str(), |a| a.label());
    let mut open = theme::ghost(p, "Open");
    if let Some(agent) = agent {
        let mut tab = Tab::resume(agent, &link.session_id, &link.cwd, &link.title);
        tab.brief_task = Some(task_id);
        open = open.on_press(press(Action::OpenTab(tab)));
    }
    theme::card(p)
        .child(text(link.title.as_str()).font(BODY_STRONG).color(p.text).truncate())
        .child(theme::detail(p, format!("{who} · {}", link.cwd)).truncate())
        .child(row().w_full().justify_between().center_y().child(el()).child(open))
}

/// The sessions for the selected agent in the project folder, newest first.
fn folder_sessions(s: &AgentApp, p: &Palette) -> El {
    let rows: Vec<El> = s
        .sessions
        .iter()
        .enumerate()
        .map(|(i, sess)| session_row(s, p, i, sess))
        .collect();
    let folder = if s.new_cwd.is_empty() {
        String::new()
    } else {
        format!(" · {}", s.new_cwd)
    };
    let header = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            el().grow(1.0).min_w(0.0).child(
                text(format!("{} session(s){folder}", s.sessions.len()))
                    .font(LABEL)
                    .color(p.text_tertiary)
                    .truncate(),
            ),
        )
        .child(theme::icon_button(p, icon::REFRESH).on_press(press(Action::Refresh)));
    list_frame(header, rows)
}

fn session_row(s: &AgentApp, p: &Palette, index: usize, sess: &SessionInfo) -> El {
    if let Some(r) = s
        .rename
        .as_ref()
        .filter(|r| r.agent == sess.agent && r.session_id == sess.id)
    {
        return rename_row(p, r);
    }
    let folder = if sess.cwd.is_empty() {
        "(unknown folder)"
    } else {
        sess.cwd.as_str()
    };
    let mut head = row().w_full().gap(8.0).center_y();
    if let Some(dot) = status::session_badge(s, p, sess) {
        head = head.child(dot);
    }
    head = head.child(
        el().grow(1.0).min_w(0.0).child(
            text(sess.name.as_str()).font(BODY_STRONG).color(p.text).truncate(),
        ),
    );
    theme::card(p)
        .child(head)
        .child(theme::detail(p, folder).truncate())
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(text(age(sess.modified)).font(LABEL).color(p.text_tertiary))
                .child(el().grow(1.0))
                .child(
                    theme::ghost(p, "Rename").on_press(press(Action::StartRename(
                        sess.agent,
                        sess.id.clone(),
                        sess.name.clone(),
                    ))),
                )
                .child(theme::ghost(p, "Open").on_press(press(Action::Open(index)))),
        )
}

/// The name editor shown in place of a session row. Enter or Save keeps the name.
fn rename_row(p: &Palette, r: &crate::app::Rename) -> El {
    let field = rune::text_input(&r.draft, BODY)
        .key("rename")
        .label("Session name")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .on_edit_opt(|s: &mut AgentApp| s.rename.as_mut().map(|r| &mut r.draft))
        .on_submit(press(Action::CommitRename));
    theme::card(p)
        .child(theme::input_line(p, field).w_full())
        .child(
            row()
                .gap(6.0)
                .child(theme::primary(p, "Save").on_press(press(Action::CommitRename)))
                .child(theme::ghost(p, "Cancel").on_press(press(Action::CancelRename))),
        )
}

/// Counts of working, waiting and done runs, shown at the foot of the sidebar.
fn summary(s: &AgentApp, p: &Palette) -> El {
    let (working, waiting, done) = status::counts(s);
    theme::card(p)
        .padding(10.0)
        .child(theme::caption(p, "Runs"))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(status::count_chip(p, p.accent, working, "working"))
                .child(status::count_chip(p, p.warning, waiting, "waiting"))
                .child(status::count_chip(p, p.success, done, "done")),
        )
}

pub(crate) fn age(t: SystemTime) -> String {
    let secs = SystemTime::now()
        .duration_since(t)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}d ago", secs / 86_400)
    }
}
