//! One of a few ways to go on, each with what it means under it: how to accept a proposal, what to
//! do about a failed step.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, relative,
};
use gpui_component::radio::Radio;
use gpui_component::{Sizable as _, h_flex, v_flex};
use sdi_ui::parts::Tag;
use sdi_ui::theme::{self, dp, palette};

pub struct Way {
    pub label: SharedString,
    pub text: SharedString,
    pub recommended: bool,
    /// Why it cannot be chosen; stands in place of the text.
    pub off: Option<SharedString>,
    /// What belongs to it while it is chosen.
    pub more: Option<AnyElement>,
}

impl Way {
    pub fn new(label: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            text: text.into(),
            recommended: false,
            off: None,
            more: None,
        }
    }

    pub fn recommended(mut self, recommended: bool) -> Self {
        self.recommended = recommended;
        self
    }

    pub fn off(mut self, why: Option<SharedString>) -> Self {
        self.off = why;
        self
    }

    pub fn more(mut self, more: Option<AnyElement>) -> Self {
        self.more = more;
        self
    }
}

/// The ways under each other with lines between them; a click anywhere in a row chooses it.
pub fn ways(
    id: &'static str,
    ways: impl IntoIterator<Item = Way>,
    chosen: Option<usize>,
    on_choose: impl Fn(usize, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    v_flex()
        .w_full()
        .children(ways.into_iter().enumerate().map(|(ix, way)| {
            let (choose, click) = (on_choose.clone(), on_choose.clone());
            let off = way.off.is_some();
            let label = h_flex()
                .min_w_0()
                .flex_wrap()
                .gap(theme::SM)
                .child(div().font_weight(FontWeight::MEDIUM).child(way.label))
                .when(way.recommended, |s| s.child(Tag::new("Recommended")));
            let words = v_flex()
                .flex_1()
                .min_w_0()
                .gap(dp(2.))
                .child(label)
                .child(
                    div()
                        .text_size(theme::CAPTION)
                        .line_height(relative(1.45))
                        .text_color(p.dim)
                        .child(way.off.unwrap_or(way.text)),
                )
                .children(way.more.map(|more| div().w_full().pt(theme::SM).child(more)));
            h_flex()
                .id((id, ix))
                .w_full()
                .items_start()
                .gap(theme::SM)
                .py(dp(9.))
                .when(ix > 0, |s| s.border_t_1().border_color(p.hairline))
                .text_size(theme::BODY)
                .line_height(relative(1.45))
                .when(off, |s| s.opacity(0.6))
                .when(!off, |s| {
                    s.cursor_pointer().on_click(move |_, window, cx| click(ix, window, cx))
                })
                .child(
                    div().flex_none().pt(dp(2.)).child(
                        Radio::new((id, ix + 1000))
                            .small()
                            .checked(chosen == Some(ix))
                            .disabled(off)
                            .on_click(move |_, window, cx| choose(ix, window, cx)),
                    ),
                )
                .child(words)
        }))
        .into_any_element()
}
