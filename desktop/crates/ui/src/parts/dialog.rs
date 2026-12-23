//! Windows over the page: a question, a form, and a sheet from the right for details.

use std::rc::Rc;

use gpui::{
    AnyElement, AnyView, App, IntoElement, ParentElement as _, Rems, SharedString, Styled as _, Window, div, relative,
};
use gpui_component::button::ButtonVariant;
use gpui_component::{WindowExt as _, h_flex, v_flex};

use crate::theme::{self, dp, palette};

/// A question before something that cannot be undone, or that others will see.
pub struct Confirm {
    title: SharedString,
    text: SharedString,
    ok: SharedString,
    danger: bool,
}

impl Confirm {
    /// `title` asks ("Delete staging?"), `text` says what happens, `ok` is the verb ("Delete").
    pub fn new(title: impl Into<SharedString>, text: impl Into<SharedString>, ok: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
            ok: ok.into(),
            danger: false,
        }
    }

    /// Something is lost.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// Asks, and calls `on_ok` when the answer is yes.
pub fn confirm(ask: Confirm, on_ok: impl Fn(&mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let on_ok = Rc::new(on_ok);
    window.open_alert_dialog(cx, move |dialog, _, cx| {
        let dim = palette(cx).dim;
        let on_ok = on_ok.clone();
        dialog
            .width(theme::to_px(dp(400.), cx))
            .title(div().text_size(theme::HEADING).child(ask.title.clone()))
            .description(
                div()
                    .text_size(theme::BODY)
                    .line_height(relative(1.5))
                    .text_color(dim)
                    .child(ask.text.clone()),
            )
            .show_cancel(true)
            .cancel_text("Cancel")
            .ok_text(ask.ok.clone())
            .ok_variant(if ask.danger {
                ButtonVariant::Danger
            } else {
                ButtonVariant::Primary
            })
            .on_ok(move |_, window, cx| {
                on_ok(window, cx);
                true
            })
    });
}

/// Opens a view in a dialog. The view ends with [`dialog_body`], which has its buttons.
pub fn open_dialog(
    title: impl Into<SharedString>,
    width: Rems,
    view: impl Into<AnyView>,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, view) = (title.into(), view.into());
    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .width(theme::to_px(width, cx))
            .title(div().text_size(theme::HEADING).child(title.clone()))
            .child(view.clone())
    });
}

/// Opens a view in a sheet at the right.
pub fn open_sheet(
    title: impl Into<SharedString>,
    width: Rems,
    view: impl Into<AnyView>,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, view) = (title.into(), view.into());
    window.open_sheet(cx, move |sheet, _, cx| {
        sheet
            .size(theme::to_px(width, cx))
            .title(div().text_size(theme::HEADING).child(title.clone()))
            .child(view.clone())
    });
}

pub fn close_dialog(window: &mut Window, cx: &mut App) {
    window.close_dialog(cx);
}

/// What is in a dialog: the content, then its buttons at the right, the main one last.
pub fn dialog_body(content: impl IntoElement, buttons: impl IntoIterator<Item = AnyElement>) -> AnyElement {
    v_flex()
        .w_full()
        .pt(theme::SM)
        .gap(theme::XL)
        .text_size(theme::BODY)
        .line_height(relative(1.45))
        .child(content)
        .child(h_flex().w_full().justify_end().gap(theme::SM).children(buttons))
        .into_any_element()
}
