//! The dialog that asks before a tab with a running agent is closed.

use crate::app::{Action, AgentApp};
use crate::ui::press;
use crate::ui::theme::{self, Palette, BODY, RADIUS_XL, TITLE};
use rune::{col, el, row, text, El};

/// The confirm panel for the tab waiting to close. Confirm closes the tab; Cancel keeps it open.
/// The window wraps it in a dialog overlay. Empty when no close is waiting.
pub fn panel(s: &AgentApp, p: &Palette) -> El {
    let Some(index) = s.pending_close else {
        return el();
    };
    col()
        .w(420.0)
        .radius(RADIUS_XL)
        .fill(p.overlay)
        .border(1.0, p.border)
        .padding(20.0)
        .gap(12.0)
        .child(text("Close running agent?").font(TITLE).color(p.text))
        .child(
            text("The agent stops now. Work it has not saved is lost.")
                .font(BODY)
                .color(p.text_secondary),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(el().grow(1.0))
                .child(theme::ghost(p, "Cancel").on_press(press(Action::CancelClose)))
                .child(theme::danger_text(p, "Close agent").on_press(press(Action::ConfirmClose(index)))),
        )
}
