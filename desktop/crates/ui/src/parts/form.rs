//! Things that are filled in. Controls are 30 high, their names over them, and what is wrong
//! under the field it is wrong in.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Subscription, Window, div, relative,
};
use gpui_component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::switch::Switch;
use gpui_component::{Disableable as _, h_flex, v_flex};

use super::controls::{Pick, button};
use crate::theme::{self, dp, palette};

const HEIGHT: gpui::Rems = dp(30.);

/// A name over a control, a hint under it, and in place of the hint what is wrong.
#[derive(IntoElement)]
pub struct Field {
    label: SharedString,
    optional: bool,
    hint: Option<SharedString>,
    error: Option<SharedString>,
    control: AnyElement,
}

impl Field {
    pub fn new(label: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self {
            label: label.into(),
            optional: false,
            hint: None,
            error: None,
            control: control.into_any_element(),
        }
    }

    /// Says so behind the name. What must be filled in is not marked: it is most of them.
    pub fn optional(mut self) -> Self {
        self.optional = true;
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn error(mut self, error: Option<impl Into<SharedString>>) -> Self {
        self.error = error.map(Into::into);
        self
    }
}

impl RenderOnce for Field {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let under = match (&self.error, &self.hint) {
            (Some(error), _) => Some((error.clone(), p.bad)),
            (None, Some(hint)) => Some((hint.clone(), p.dim)),
            _ => None,
        };
        v_flex()
            .w_full()
            .gap(dp(6.))
            .child(
                h_flex()
                    .gap(theme::ICON_GAP)
                    .text_size(theme::BODY)
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child(self.label),
                    )
                    .when(self.optional, |s| {
                        s.child(div().text_size(theme::CAPTION).text_color(p.dim).child("optional"))
                    }),
            )
            .child(self.control)
            .children(under.map(|(words, color)| {
                div()
                    .text_size(theme::CAPTION)
                    .line_height(relative(1.45))
                    .text_color(color)
                    .child(words)
            }))
    }
}

/// One line of text.
pub fn text_input(state: &Entity<InputState>) -> Input {
    Input::new(state)
        .h(HEIGHT)
        .text_size(theme::BODY)
        .rounded(theme::RADIUS_BUTTON)
}

/// Listens to the one-line fields of a form: a change takes back what was `refused`, and Enter does what
/// the main button does.
pub fn listen<T: 'static, E: 'static>(
    fields: &[&Entity<InputState>],
    refused: fn(&mut T) -> &mut Option<E>,
    send: fn(&mut T, &mut Window, &mut Context<T>),
    window: &Window,
    cx: &mut Context<T>,
) -> Vec<Subscription> {
    let listen = |field: &&Entity<InputState>| {
        cx.subscribe_in(*field, window, move |form, _, event, window, cx| match event {
            InputEvent::Change => {
                *refused(form) = None;
                cx.notify();
            }
            InputEvent::PressEnter { .. } => send(form, window, cx),
            _ => {}
        })
    };
    fields.iter().map(listen).collect()
}

/// Puts the cursor into the first field of a form that is about to open. Not before the dialog is there: it
/// remembers what had the focus, and gives it back when it closes.
pub fn start_in(field: &Entity<InputState>, window: &Window, cx: &mut App) {
    let field = field.clone();
    window.defer(cx, move |window, cx| {
        field.update(cx, |field, cx| field.focus(window, cx))
    });
}

/// Several lines of text.
pub fn text_area(state: &Entity<TextareaState>) -> Textarea {
    Textarea::new(state)
        .text_size(theme::BODY)
        .rounded(theme::RADIUS_BUTTON)
}

/// One of a few: shows the chosen one and opens the others.
pub fn choice(id: &'static str, chosen: impl Into<SharedString>, picks: Vec<Pick>, disabled: bool) -> AnyElement {
    let picks = std::rc::Rc::new(picks);
    button(id, chosen)
        .h(HEIGHT)
        .w_full()
        .dropdown_caret(true)
        .disabled(disabled)
        .dropdown_menu(move |menu, _, cx| {
            let menu = menu
                .min_w(theme::to_px(dp(220.), cx))
                .max_h(theme::to_px(dp(320.), cx))
                .scrollable(picks.len() > 9);
            picks.iter().fold(menu, |menu, pick| menu.item(pick.item()))
        })
        .into_any_element()
}

/// Something that is on or off: its name and what it does at the left, the switch at the right.
/// Rows of these stand in a flush frame.
pub fn switch_row(
    id: &'static str,
    label: impl Into<SharedString>,
    text: impl Into<SharedString>,
    on: bool,
    disabled: bool,
    on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    h_flex()
        .w_full()
        .px(theme::SM)
        .py(dp(10.))
        .gap(theme::LG)
        .border_t_1()
        .border_color(p.hairline)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(dp(2.))
                .child(
                    div()
                        .text_size(theme::BODY)
                        .font_weight(FontWeight::MEDIUM)
                        .child(label.into()),
                )
                .child(
                    div()
                        .text_size(theme::CAPTION)
                        .line_height(relative(1.45))
                        .text_color(p.dim)
                        .child(text.into()),
                ),
        )
        .child(
            Switch::new(id)
                .checked(on)
                .disabled(disabled)
                .on_click(move |on, window, cx| on_change(*on, window, cx)),
        )
        .into_any_element()
}

/// Fields under each other with the gap of a form.
pub fn form(fields: impl IntoIterator<Item = AnyElement>) -> AnyElement {
    v_flex().w_full().gap(dp(18.)).children(fields).into_any_element()
}
