//! Top toolbar of the main area: the view's title, the open project, and the main actions.

use crate::app::{Action, AgentApp, Page};
use crate::ui::theme::{self, Palette, LABEL, TITLE, TOOLBAR_H};
use crate::ui::press;
use rune::{col, row, text, El};

pub fn view(s: &AgentApp, p: &Palette) -> El {
    let title = match s.page {
        Page::Sessions => "Sessions",
        Page::Board => "Board",
        Page::Projects => "Projects",
    };
    row()
        .w_full()
        .h(TOOLBAR_H)
        .px(16.0)
        .gap(10.0)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(title).font(TITLE).color(p.text))
                .child(text(s.project_label()).font(LABEL).color(p.text_tertiary).truncate()),
        )
        .child(
            theme::primary_icon(p, theme::icon::PLUS, &format!("New {} session", s.agent.label()))
                .on_press(press(Action::New)),
        )
}
