//! What a region shows while there is nothing to show: it loads, it is empty, it failed.

use gpui::{
    AnyElement, App, Context, Entity, FontWeight, IntoElement, ParentElement as _, Rems, SharedString, Styled as _,
    div, relative,
};
use gpui_component::skeleton::Skeleton;
use gpui_component::{Icon, h_flex, v_flex};
use std::sync::Arc;

use sdi_client::ApiError;

use super::controls::button;
use super::frame::note;
use super::tag::Tone;
use crate::icons;
use crate::query::Query;
use crate::theme::{self, dp, palette};

/// The outline of what is loading, so that nothing jumps when it is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// Rows of a list or a table.
    Rows(usize),
    /// Lines of text.
    Text(usize),
    /// A picture or a chart of this height.
    Block(Rems),
}

pub fn skeleton(shape: Shape) -> AnyElement {
    const WIDTHS: [f32; 5] = [0.52, 0.38, 0.61, 0.44, 0.57];
    let bar = |width: f32, height: f32| Skeleton::new().h(dp(height)).w(relative(width)).rounded(dp(4.));
    match shape {
        Shape::Rows(n) => v_flex()
            .w_full()
            .children((0..n).map(|ix| {
                h_flex()
                    .h(theme::ROW_HEIGHT)
                    .px(theme::SM)
                    .gap(theme::MD)
                    .child(bar(WIDTHS[ix % 5], 9.))
            }))
            .into_any_element(),
        Shape::Text(n) => v_flex()
            .w_full()
            .gap(dp(10.))
            .children((0..n).map(|ix| bar(if ix + 1 == n { 0.4 } else { 0.7 + WIDTHS[ix % 5] * 0.4 }, 10.)))
            .into_any_element(),
        Shape::Block(height) => Skeleton::new()
            .h(height)
            .w_full()
            .rounded(theme::RADIUS_ROW)
            .into_any_element(),
    }
}

/// Nothing is here yet: an icon, what would be here, and how it gets here.
pub fn empty(
    icon: Icon,
    title: impl Into<SharedString>,
    text: impl Into<SharedString>,
    action: Option<AnyElement>,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    v_flex()
        .w_full()
        .items_center()
        .px(theme::XXL)
        .py(dp(32.))
        .gap(dp(6.))
        .child(icon.size(dp(18.)).text_color(p.dim))
        .child(
            div()
                .text_size(theme::BODY)
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.ink)
                .text_center()
                .child(title.into()),
        )
        .child(
            div()
                .max_w(dp(380.))
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .text_center()
                .line_height(relative(1.5))
                .child(text.into()),
        )
        .children(action.map(|action| div().pt(theme::XS).child(action)))
        .into_any_element()
}

/// [`empty`] in the middle of a page that is otherwise bare.
pub fn placeholder(content: AnyElement) -> AnyElement {
    h_flex()
        .size_full()
        .justify_center()
        .child(div().w_full().max_w(dp(520.)).child(content))
        .into_any_element()
}

/// A region that could not be read.
pub fn failure(error: &ApiError, retry: Option<AnyElement>, cx: &App) -> AnyElement {
    let icon = if error.is_unreachable() {
        icons::offline()
    } else {
        icons::alert()
    };
    empty(icon, error.title(), error.to_string(), retry, cx)
}

/// An answer of the server, or what stands in its place. `render` gets the answer; after a failed
/// refresh the last answer stays with a line over it.
pub fn region<T: PartialEq + Send + Sync + 'static, V: 'static>(
    query: &Entity<Query<T>>,
    shape: Shape,
    cx: &mut Context<V>,
    render: impl FnOnce(&Arc<T>, &mut Context<V>) -> AnyElement,
) -> AnyElement {
    let read = query.read(cx);
    let (value, error, loading) = (read.value().cloned(), read.error().cloned(), read.is_loading());
    let retry = || {
        let query = query.clone();
        button("retry", "Try again")
            .icon(icons::refresh())
            .loading(loading)
            .on_click(move |_, _, cx| query.update(cx, |query, cx| query.refetch(cx)))
            .into_any_element()
    };
    match (value, error) {
        (Some(value), None) => render(&value, cx),
        (Some(value), Some(error)) => {
            let words = format!("This is the last answer; refreshing failed: {error}");
            let over = div()
                .w_full()
                .p(theme::SM)
                .child(note(Tone::Warn, words, Some(retry()), cx));
            let content = render(&value, cx);
            v_flex().w_full().child(over).child(content).into_any_element()
        }
        (None, Some(error)) => failure(&error, Some(retry()), cx),
        (None, None) => match shape {
            // Lists touch the frame, text and pictures do not.
            Shape::Rows(_) => skeleton(shape),
            _ => div().w_full().child(skeleton(shape)).into_any_element(),
        },
    }
}

/// [`region`] with `empty` when the list has nothing in it.
pub fn region_of<T: PartialEq + Send + Sync + 'static, V: 'static>(
    query: &Entity<Query<Vec<T>>>,
    rows: usize,
    empty: impl FnOnce(&mut Context<V>) -> AnyElement,
    cx: &mut Context<V>,
    render: impl FnOnce(&Arc<Vec<T>>, &mut Context<V>) -> AnyElement,
) -> AnyElement {
    region(query, Shape::Rows(rows), cx, |list, cx| {
        if list.is_empty() { empty(cx) } else { render(list, cx) }
    })
}
