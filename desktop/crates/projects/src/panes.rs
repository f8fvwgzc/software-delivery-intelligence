//! A list at the left behind a thin line, and at the right what is open of it. Files and documents
//! are both read this way.

use gpui::{
    AnyElement, App, Div, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};
use sdi_ui::parts::scroll_memory;
use sdi_ui::theme::{self, dp, palette};

/// The bars over both sides are as high as each other, so their lines meet.
const BAR: gpui::Rems = dp(40.);

/// The list: a search box fits in it with the same room at both sides.
const LIST: gpui::Rems = dp(236.);

pub fn panes(list: impl IntoElement, open: impl IntoElement, cx: &App) -> AnyElement {
    h_flex()
        .size_full()
        .items_stretch()
        .child(
            v_flex()
                .flex_none()
                .w(LIST)
                .h_full()
                .border_r_1()
                .border_color(palette(cx).hairline)
                .child(list),
        )
        .child(v_flex().flex_1().min_w_0().h_full().child(open))
        .into_any_element()
}

/// The line over a side.
pub fn bar(cx: &App) -> Div {
    h_flex()
        .w_full()
        .flex_none()
        .h(BAR)
        .px(theme::MD)
        .gap(theme::SM)
        .border_b_1()
        .border_color(palette(cx).hairline)
}

/// Something to read that is longer than the room there is. `key` remembers how far it was read.
pub fn reading(key: impl Into<SharedString>, content: impl IntoElement, cx: &mut App) -> AnyElement {
    let key = key.into();
    let scroll = scroll_memory(key.clone(), cx);
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(
            div()
                .id(key)
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(
                    v_flex()
                        .w_full()
                        .max_w(theme::READING_WIDTH + theme::XXL + theme::XXL)
                        .mx_auto()
                        .px(theme::XXL)
                        .py(theme::XL)
                        .gap(theme::XL)
                        .child(content),
                ),
        )
        .vertical_scrollbar(&scroll)
        .into_any_element()
}
