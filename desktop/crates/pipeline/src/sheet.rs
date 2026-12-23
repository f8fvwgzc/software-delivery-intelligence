//! What the sheets and tables of this crate share, so that words line up: a named part of a sheet, and
//! what an opened row shows under itself.

use gpui::{AnyElement, App, Div, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::v_flex;
use sdi_ui::parts::section;
use sdi_ui::theme::{self, dp, palette};

/// Rows bring padding for the ground they get under the pointer. In a sheet or a form they stand out
/// by it, so that their words start where all others do.
pub fn outdent(rows: impl IntoElement) -> Div {
    div().mx(dp(-8.)).child(rows)
}

/// A named part of a sheet.
pub fn part(name: &'static str, count: Option<i64>, content: impl IntoElement, cx: &App) -> AnyElement {
    outdent(v_flex().w_full().child(section(name, count, cx)).child(content)).into_any_element()
}

/// Quiet words where rows would be.
pub fn nothing(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .px(theme::SM)
        .text_color(palette(cx).dim)
        .child(words.into())
        .into_any_element()
}

/// What a row shows under itself when it is open: its words start where those of the row do, and the
/// line of the next row keeps its distance.
pub fn opened(content: impl IntoElement) -> AnyElement {
    div()
        .w_full()
        .px(theme::SM)
        .pt(theme::XS)
        .pb(theme::MD)
        .child(content)
        .into_any_element()
}
