//! The rows settings are made of: a name, one short sentence, and what changes it at the right.

use chrono::{DateTime, Local, Utc};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _,
    Window, div, relative,
};
use gpui_component::switch::Switch;
use gpui_component::{Disableable as _, h_flex, v_flex};
use sdi_client::models::Role;
use sdi_ui::parts::{Off as _, Pick, Tone, button, dropdown, ghost, menu_button, note};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{icons, needs, words};

/// One setting. Rows of these stand in a flush frame, like the shared `switch_row`.
#[derive(IntoElement)]
pub struct Setting {
    name: SharedString,
    text: Option<SharedString>,
    control: Option<AnyElement>,
    /// Something under the sentence: what a test answered, for instance.
    below: Option<AnyElement>,
}

impl Setting {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            text: None,
            control: None,
            below: None,
        }
    }

    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }

    pub fn below(mut self, below: Option<AnyElement>) -> Self {
        self.below = below;
        self
    }

    /// Something that is on or off. `why` says why it cannot be changed now.
    pub fn switch(
        self,
        id: &'static str,
        on: bool,
        why: Option<SharedString>,
        on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        let switch = Switch::new(id)
            .checked(on)
            .disabled(why.is_some())
            .when_some(why, |s, why| s.tooltip(why))
            .on_click(move |on, window, cx| on_change(*on, window, cx));
        self.control(switch)
    }
}

impl RenderOnce for Setting {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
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
                            .child(self.name),
                    )
                    .children(self.text.map(|text| {
                        div()
                            .text_size(theme::CAPTION)
                            .line_height(relative(1.45))
                            .text_color(p.dim)
                            .child(text)
                    }))
                    .children(self.below),
            )
            .children(self.control.map(|control| div().flex_none().child(control)))
    }
}

/// One of a few, at the right of a setting. `why` says why it cannot be changed now.
pub fn pick_one(
    id: &'static str,
    chosen: impl Into<SharedString>,
    picks: Vec<Pick>,
    why: Option<SharedString>,
) -> AnyElement {
    match why {
        Some(why) => button(id, chosen).off(Some(why)),
        None => dropdown(id, chosen, picks),
    }
}

/// The same inside a table, where a border in every row would be too much.
pub fn pick_quiet(
    id: impl Into<ElementId>,
    chosen: impl Into<SharedString>,
    picks: Vec<Pick>,
    why: Option<SharedString>,
) -> AnyElement {
    let words = ghost(id, chosen).px(theme::SM).dropdown_caret(true);
    let control = match why {
        Some(why) => words.off(Some(why)),
        None => menu_button(words, picks),
    };
    // The words stand under the head of their column, not the edge of the button.
    div().ml(-theme::SM).child(control).into_any_element()
}

/// Says once, at the top, why nothing on the page can be changed.
pub fn only_for(role: Role, words: &'static str, cx: &App) -> Option<AnyElement> {
    needs(role, cx).map(|_| {
        h_flex()
            .px(theme::SM)
            .gap(theme::ICON_GAP)
            .text_size(theme::CAPTION)
            .text_color(palette(cx).dim)
            .child(icons::lock().size(theme::ICON_INLINE))
            .child(words)
            .into_any_element()
    })
}

/// What the server answered when it did not take a form.
pub fn refused(error: &Option<SharedString>, cx: &App) -> Option<AnyElement> {
    error.as_ref().map(|error| note(Tone::Bad, error.clone(), None, cx))
}

/// Small quiet words under a list.
pub fn foot(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .text_size(theme::CAPTION)
        .line_height(relative(1.45))
        .text_color(palette(cx).dim)
        .child(words.into())
        .into_any_element()
}

/// `14:32`, where the day is known.
pub fn minute(at: DateTime<Utc>) -> String {
    at.with_timezone(&Local).format("%H:%M").to_string()
}

/// `Today`, `Yesterday`, then the date.
pub fn day_name(at: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let day = |at: DateTime<Utc>| at.with_timezone(&Local).date_naive();
    match (day(now) - day(at)).num_days() {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => words::day(at),
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    #[test]
    fn the_last_two_days_have_names() {
        let now: DateTime<Utc> = "2026-12-23T12:00:00Z".parse().unwrap();
        assert_eq!(day_name(now, now), "Today");
        assert_eq!(day_name(now - TimeDelta::days(1), now), "Yesterday");
        assert!(day_name(now - TimeDelta::days(2), now).starts_with("Dec 21"));
    }
}
