//! Windows over the page: a question, a form, and a sheet from the right for details.

use std::rc::Rc;

use gpui::{
    AnyElement, AnyView, App, ClickEvent, IntoElement, ParentElement as _, Rems, SharedString, Styled as _, Window,
    div, relative,
};
use gpui_component::{WindowExt as _, h_flex, v_flex};

use super::{danger, ghost, primary};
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

/// Asks, and calls `on_ok` when the answer is yes. Enter presses the button that has the focus: the verb,
/// or Cancel when something would be lost.
pub fn confirm(ask: Confirm, on_ok: impl Fn(&mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let on_ok = Rc::new(on_ok);
    let (cancel, verb) = (cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true));
    let first = if ask.danger { cancel.clone() } else { verb.clone() };
    window.open_alert_dialog(cx, move |dialog, _, cx| {
        let dim = palette(cx).dim;
        let on_ok = on_ok.clone();
        let go = if ask.danger { danger } else { primary };
        let go = go("ok", ask.ok.clone())
            .track_focus(&verb)
            .on_click(move |_, window, cx| {
                close_dialog(window, cx);
                on_ok(window, cx);
            });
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
            .footer(
                h_flex()
                    .w_full()
                    .justify_end()
                    .gap(theme::SM)
                    .child(
                        ghost("cancel", "Cancel")
                            .track_focus(&cancel)
                            .on_click(|_, window, cx| close_dialog(window, cx)),
                    )
                    .child(go),
            )
            .on_ok(leave_open)
    });
    first.focus(window, cx);
}

/// A dialog takes Enter as "OK" and closes, whatever was typed. Ours have buttons of their own: the key goes
/// on to the one that has the focus, and a field sends its form with [`listen`](super::listen).
fn leave_open(_: &ClickEvent, _: &mut Window, cx: &mut App) -> bool {
    cx.propagate();
    false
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
            .on_ok(leave_open)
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use gpui::{
        AppContext as _, Context, Entity, KeyUpEvent, Keystroke, Render, Subscription, TestAppContext,
        VisualTestContext, px, size,
    };
    use gpui_component::Root;
    use gpui_component::input::InputState;

    use super::*;
    use crate::parts::{listen, start_in, text_input};

    struct Page;

    impl Render for Page {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full()
        }
    }

    struct Name {
        input: Entity<InputState>,
        sent: Rc<Cell<usize>>,
        refused: Option<()>,
        _typed: Vec<Subscription>,
    }

    impl Render for Name {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let cancel = ghost("cancel", "Cancel").on_click(|_, window, cx| close_dialog(window, cx));
            dialog_body(text_input(&self.input), [cancel.into_any_element()])
        }
    }

    fn window(cx: &mut TestAppContext) -> &mut VisualTestContext {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
        });
        let (_, cx) = cx.add_window_view(|window, cx| {
            let page = cx.new(|_| Page);
            Root::new(page, window, cx)
        });
        cx.simulate_resize(size(px(900.), px(600.)));
        cx
    }

    fn is_open(cx: &mut VisualTestContext) -> bool {
        cx.run_until_parked();
        cx.update(|window, cx| window.has_active_dialog(cx))
    }

    /// Presses and lets go: a button acts on the second.
    fn press(cx: &mut VisualTestContext, keys: &'static str) {
        for key in keys.split(' ') {
            let keystroke = Keystroke::parse(key).unwrap();
            cx.simulate_keystrokes(key);
            cx.simulate_event(KeyUpEvent { keystroke });
        }
    }

    /// Opens a form with one field that has the focus; `sends` when it listens to Enter.
    fn ask_name(cx: &mut VisualTestContext, sends: bool) -> Rc<Cell<usize>> {
        let sent = Rc::new(Cell::new(0));
        cx.update(|window, cx| {
            let view = cx.new(|cx| {
                let input = cx.new(|cx| InputState::new(window, cx));
                start_in(&input, window, cx);
                let send = |name: &mut Name, _: &mut Window, _: &mut Context<Name>| name.sent.set(name.sent.get() + 1);
                Name {
                    _typed: if sends {
                        listen(&[&input], |name| &mut name.refused, send, window, cx)
                    } else {
                        Vec::new()
                    },
                    refused: None,
                    input,
                    sent: sent.clone(),
                }
            });
            open_dialog("Name", dp(300.), view, window, cx);
        });
        assert!(is_open(cx));
        sent
    }

    #[gpui::test]
    fn enter_in_a_field_sends_the_form_and_leaves_it_open(cx: &mut TestAppContext) {
        let cx = window(cx);
        let sent = ask_name(cx, true);
        press(cx, "a enter");
        assert!(is_open(cx));
        assert_eq!(sent.get(), 1);
    }

    #[gpui::test]
    fn enter_alone_closes_nothing_but_the_focused_button_and_escape_do(cx: &mut TestAppContext) {
        let cx = window(cx);
        ask_name(cx, false);
        press(cx, "a enter");
        assert!(is_open(cx));
        press(cx, "tab enter");
        assert!(!is_open(cx));
        ask_name(cx, false);
        press(cx, "escape");
        assert!(!is_open(cx));
    }

    #[gpui::test]
    fn the_focus_returns_to_what_opened_the_dialog(cx: &mut TestAppContext) {
        let cx = window(cx);
        let opener = cx.update(|window, cx| {
            let opener = cx.focus_handle();
            opener.focus(window, cx);
            opener
        });
        ask_name(cx, false);
        assert!(!cx.update(|window, _| opener.is_focused(window)));
        press(cx, "a escape");
        assert!(!is_open(cx));
        assert!(cx.update(|window, _| opener.is_focused(window)));
    }

    fn ask(cx: &mut VisualTestContext, ask: Confirm) -> Rc<Cell<usize>> {
        let done = Rc::new(Cell::new(0));
        let count = done.clone();
        cx.update(|window, cx| confirm(ask, move |_, _| count.set(count.get() + 1), window, cx));
        assert!(is_open(cx));
        done
    }

    #[gpui::test]
    fn enter_answers_a_question_once_but_never_loses_something(cx: &mut TestAppContext) {
        let cx = window(cx);
        let question = || Confirm::new("Promote v1?", "It goes to staging.", "Promote");
        let done = ask(cx, question());
        press(cx, "enter");
        assert!(!is_open(cx));
        assert_eq!(done.get(), 1);

        let done = ask(cx, question().danger());
        press(cx, "enter");
        assert!(!is_open(cx));
        assert_eq!(done.get(), 0);

        let done = ask(cx, question().danger());
        press(cx, "tab enter");
        assert!(!is_open(cx));
        assert_eq!(done.get(), 1);
    }
}
