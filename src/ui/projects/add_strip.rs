//! The add form at the top of the Projects page: a name, a folder, Browse and Add in one row.

use crate::app::{Action, AgentApp};
use crate::ui::press;
use crate::ui::theme::{self, Palette, BODY, BODY_STRONG};
use rune::{row, text, text_input, El};

/// The add form. Its errors show on the page, under this strip.
pub fn view(s: &AgentApp, p: &Palette) -> El {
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
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(theme::input_line(p, name).w(220.0))
                .child(theme::input_line(p, path).grow(1.0))
                .child(theme::ghost(p, "Browse...").on_press(press(Action::BrowseProjectFolder)))
                .child(theme::primary(p, "Add project").on_press(press(Action::AddProject))),
        )
}
