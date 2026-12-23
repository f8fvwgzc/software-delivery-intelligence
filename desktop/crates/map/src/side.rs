//! The panel at the right of a board: what the selected node is and what it touches. The map and the
//! diagrams show the same.

use gpui::{
    AnyElement, App, ClickEvent, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, relative,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};
use sdi_ui::icons;
use sdi_ui::parts::{icon_button, tip};
use sdi_ui::theme::{self, dp, palette};

/// Everything in the panel is this far from its edges.
const PAD: gpui::Rems = theme::LG;

/// The panel of one node. `key` tells one node's scroll position from another's.
pub fn side(
    key: &str,
    name: impl Into<SharedString>,
    kind: impl Into<SharedString>,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    parts: Vec<AnyElement>,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    let head = h_flex()
        .w_full()
        .items_start()
        .gap(theme::SM)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(dp(2.))
                .child(
                    div()
                        .w_full()
                        .text_size(theme::HEADING)
                        .line_height(relative(1.35))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name.into()),
                )
                .child(div().text_size(theme::CAPTION).text_color(p.dim).child(kind.into())),
        )
        .child(icon_button("close-side", icons::close(), "Close (Esc)").on_click(on_close));
    div()
        .flex_none()
        .w(dp(292.))
        .h_full()
        .border_l_1()
        .border_color(p.hairline)
        .child(
            v_flex()
                .id(SharedString::from(format!("side-{key}")))
                .size_full()
                .overflow_y_scrollbar()
                .child(v_flex().w_full().p(PAD).gap(theme::LG).child(head).children(parts)),
        )
        .into_any_element()
}

/// A named part of the panel.
pub fn part(name: impl Into<SharedString>, count: Option<usize>, rows: Vec<AnyElement>, cx: &App) -> AnyElement {
    let p = palette(cx);
    v_flex()
        .w_full()
        .gap(dp(3.))
        .child(
            h_flex()
                .gap(theme::ICON_GAP)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .child(name.into())
                .children(count.map(|n| sdi_ui::words::number(n as i64))),
        )
        .children(rows)
        .into_any_element()
}

/// Something the node touches: its name, and how in small words behind it.
pub fn touching(
    id: impl Into<SharedString>,
    name: impl Into<SharedString>,
    how: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    let (name, how) = (name.into(), how.into());
    let whole = if how.is_empty() {
        name.clone()
    } else {
        format!("{name}\n{how}").into()
    };
    h_flex()
        .id(id.into())
        // The words stay in line with the rest of the panel; the ground of a hovered row is wider.
        .mx(-theme::SM)
        .px(theme::SM)
        .h(dp(27.))
        .gap(theme::SM)
        .rounded(theme::RADIUS_ROW)
        .cursor_pointer()
        .hover(move |s| s.bg(p.hover))
        .child(
            div()
                .flex_shrink_0()
                .max_w(relative(if how.is_empty() { 1. } else { 0.62 }))
                .truncate()
                .child(name),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_right()
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .child(how),
        )
        .tooltip(tip(whole))
        .on_click(on_click)
        .into_any_element()
}

/// Shows the rest of a list that was cut.
pub fn rest(
    id: impl Into<SharedString>,
    more: usize,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    div()
        .id(id.into())
        .py(theme::XS)
        .text_size(theme::CAPTION)
        .text_color(p.dim)
        .cursor_pointer()
        .hover(move |s| s.text_color(p.ink))
        .child(format!("{more} more"))
        .on_click(on_click)
        .into_any_element()
}

/// Quiet words in the panel.
pub fn quiet(text: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .w_full()
        .line_height(relative(1.5))
        .text_color(palette(cx).dim)
        .child(text.into())
        .into_any_element()
}
