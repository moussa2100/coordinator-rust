//! The projects dialog: the add-project form and the list of saved projects.

use crate::app::{Action, AgentApp};
use crate::ui::press;
use crate::ui::theme::{self, Palette, BODY, BODY_STRONG, LABEL, RADIUS_XL, TITLE};
use rune::{col, el, row, text, text_input, El, ScrollSpec};

/// The dialog's panel. The window wraps it in a dialog overlay.
pub fn panel(s: &AgentApp, p: &Palette) -> El {
    let mut body = col()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(12.0)
        .scroll(ScrollSpec::default())
        .child(add_form(s, p));
    if let Some(err) = s.project_error.as_deref() {
        body = body.child(text(err).font(LABEL).color(p.danger).wrap());
    }
    body = body.child(project_list(s, p));
    col()
        .w(520.0)
        .h(560.0)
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
                .child(text("Projects").font(TITLE).color(p.text).grow(1.0))
                .child(theme::icon_button(p, theme::icon::CLOSE).on_press(press(Action::CloseProjects))),
        )
        .child(body)
}

fn add_form(s: &AgentApp, p: &Palette) -> El {
    let name = text_input(&s.new_project_name, BODY)
        .key("project-name")
        .label("Project name")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .placeholder("My app", p.text_tertiary)
        .on_edit(|s: &mut AgentApp| &mut s.new_project_name);
    let path = text_input(&s.new_project_path, BODY)
        .key("project-path")
        .label("Project folder")
        .single_line()
        .grow(1.0)
        .color(p.text)
        .placeholder("e.g. C:/code/my-app", p.text_tertiary)
        .on_edit(|s: &mut AgentApp| &mut s.new_project_path);
    theme::card(p)
        .child(text("Add a project").font(BODY_STRONG).color(p.text))
        .child(theme::detail(p, "Name"))
        .child(theme::input_line(p, name).w_full())
        .child(theme::detail(p, "Folder"))
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(theme::input_line(p, path).grow(1.0))
                .child(theme::ghost(p, "Browse...").on_press(press(Action::BrowseProjectFolder))),
        )
        .child(theme::primary(p, "Add project").on_press(press(Action::AddProject)))
}

fn project_list(s: &AgentApp, p: &Palette) -> El {
    let rows: Vec<El> = if s.projects.is_empty() {
        vec![theme::detail(p, "No projects yet.")]
    } else {
        s.projects
            .iter()
            .enumerate()
            .map(|(i, project)| project_row(s, p, i, project))
            .collect()
    };
    col()
        .w_full()
        .gap(8.0)
        .child(theme::caption(p, &format!("Saved projects ({})", s.projects.len())))
        .children(rows)
}

fn project_row(s: &AgentApp, p: &Palette, index: usize, project: &crate::db::Project) -> El {
    let is_open = s.active_project.as_ref().is_some_and(|a| a.id == project.id);
    let mut head = row().w_full().gap(8.0).center_y().child(
        el().grow(1.0).min_w(0.0).child(text(project.name.as_str()).font(BODY_STRONG).color(p.text).truncate()),
    );
    if is_open {
        head = head.child(text("open").font(LABEL).color(p.success));
    }
    theme::card(p)
        .child(head)
        .child(theme::detail(p, project.path.as_str()).truncate())
        .child(
            row()
                .gap(6.0)
                .child(theme::ghost(p, "Open").on_press(press(Action::OpenProject(index))))
                .child(theme::danger_text(p, "Remove").on_press(press(Action::RemoveProject(index)))),
        )
}
