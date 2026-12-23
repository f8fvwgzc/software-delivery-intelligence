//! Small pictures of numbers. Always beside the numbers themselves, never instead of them.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, IntoElement, ParentElement as _, PathBuilder, Rems, RenderOnce, SharedString, Styled as _, Window,
    canvas, div, point, px, relative,
};
use gpui_component::{h_flex, v_flex};

use super::tag::Tone;
use crate::theme::{self, dp, palette};

/// How much of a whole: a thin bar.
#[derive(IntoElement)]
pub struct Meter {
    share: f32,
    tone: Tone,
}

impl Meter {
    /// `share` between 0 and 1.
    pub fn new(share: f64, tone: Tone) -> Self {
        Self {
            share: if share.is_finite() {
                share.clamp(0., 1.) as f32
            } else {
                0.
            },
            tone,
        }
    }
}

impl RenderOnce for Meter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        div().w_full().h(dp(5.)).rounded_full().bg(p.fill).child(
            div()
                .h_full()
                .w(relative(self.share))
                .rounded_full()
                .bg(self.tone.color(&p)),
        )
    }
}

/// One line of [`bars`].
pub struct Bar {
    pub name: SharedString,
    pub value: f64,
    /// The value as text.
    pub words: SharedString,
    pub tone: Tone,
}

/// A ranking: names, bars relative to the longest, values.
pub fn bars(bars: Vec<Bar>, name_width: Rems, cx: &App) -> AnyElement {
    let p = palette(cx);
    let most = bars.iter().map(|b| b.value).fold(0., f64::max).max(f64::MIN_POSITIVE);
    v_flex()
        .w_full()
        .gap(theme::SM)
        .children(bars.into_iter().map(|bar| {
            h_flex()
                .w_full()
                .gap(theme::MD)
                .text_size(theme::CAPTION)
                .child(
                    div()
                        .flex_none()
                        .w(name_width)
                        .truncate()
                        .text_color(p.ink)
                        .child(bar.name),
                )
                .child(div().flex_1().child(Meter::new(bar.value / most, bar.tone)))
                .child(
                    div()
                        .flex_none()
                        .min_w(dp(48.))
                        .text_right()
                        .text_color(p.dim)
                        .font_features(theme::tabular())
                        .child(bar.words),
                )
        }))
        .into_any_element()
}

/// A line through some values, from left to right, over its own soft ground.
pub fn sparkline(values: Vec<f64>, height: Rems, tone: Tone, cx: &App) -> AnyElement {
    let color = tone.color(&palette(cx));
    let (low, high) = values
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
    let span = (high - low).max(f64::EPSILON);
    let few = values.len() < 2;
    div()
        .w_full()
        .h(height)
        .when(!few, |s| {
            s.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let step = bounds.size.width / (values.len() - 1) as f32;
                        let room = bounds.size.height - px(4.);
                        let at = |ix: usize| {
                            let up = ((values[ix] - low) / span) as f32;
                            point(bounds.left() + step * ix as f32, bounds.bottom() - px(2.) - room * up)
                        };
                        let mut ground = PathBuilder::fill();
                        ground.move_to(point(bounds.left(), bounds.bottom()));
                        let mut line = PathBuilder::stroke(px(1.5));
                        line.move_to(at(0));
                        for ix in 0..values.len() {
                            ground.line_to(at(ix));
                            if ix > 0 {
                                line.line_to(at(ix));
                            }
                        }
                        ground.line_to(point(bounds.right(), bounds.bottom()));
                        ground.close();
                        if let Ok(path) = ground.build() {
                            window.paint_path(path, gpui::Hsla { a: 0.1, ..color });
                        }
                        if let Ok(path) = line.build() {
                            window.paint_path(path, color);
                        }
                    },
                )
                .size_full(),
            )
        })
        .into_any_element()
}
