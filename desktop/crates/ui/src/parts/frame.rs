//! A page is made of frames: a name, and under it something, with thin lines and no boxes.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement, ParentElement as _, Rems, RenderOnce, SharedString, Styled as _,
    Window, div,
};
use gpui_component::{Icon, h_flex, v_flex};

use super::tag::Tone;
use crate::theme::{self, dp, palette};
use crate::words;

/// A region of a page with its name.
///
/// Everything in it starts where its name starts. Lists and tables bring that distance themselves,
/// so that a row lights up to the edges: they are `flush`.
#[derive(IntoElement)]
pub struct Frame {
    title: SharedString,
    icon: Option<Icon>,
    count: Option<i64>,
    hint: Option<SharedString>,
    actions: Vec<AnyElement>,
    flush: bool,
    fill: bool,
    children: Vec<AnyElement>,
    foot: Option<AnyElement>,
}

impl Frame {
    /// An empty title leaves the head out.
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            icon: None,
            count: None,
            hint: None,
            actions: Vec::new(),
            flush: false,
            fill: false,
            children: Vec::new(),
            foot: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// How many things are in it, behind the title.
    pub fn count(mut self, count: impl TryInto<i64>) -> Self {
        self.count = count.try_into().ok();
        self
    }

    /// One quiet sentence behind the title.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Something at the right of the head: ghost buttons, a filter.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = AnyElement>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// What is in it touches its edges: lists and tables.
    pub fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    /// It is as high as the room there is, and what is in it scrolls or fits.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_any_element());
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = AnyElement>) -> Self {
        self.children.extend(children);
        self
    }

    /// A line under everything: "Show more", a note, the buttons of a form.
    pub fn foot(mut self, foot: impl IntoElement) -> Self {
        self.foot = Some(foot.into_any_element());
        self
    }
}

impl RenderOnce for Frame {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let has_head = !self.title.is_empty() || !self.actions.is_empty();
        let head = has_head.then(|| {
            h_flex()
                .w_full()
                .flex_none()
                .min_h(dp(32.))
                .px(theme::SM)
                .gap(theme::SM)
                .children(self.icon.map(|icon| icon.size(theme::ICON).text_color(p.dim)))
                .child(
                    div()
                        .flex_none()
                        .text_size(theme::BODY)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(self.title),
                )
                .children(self.count.map(|n| {
                    div()
                        .flex_none()
                        .text_size(theme::CAPTION)
                        .text_color(p.dim)
                        .font_features(theme::tabular())
                        .child(words::number(n))
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(theme::CAPTION)
                        .text_color(p.dim)
                        .children(self.hint),
                )
                .child(h_flex().flex_none().gap(theme::XS).children(self.actions))
        });
        let foot = self.foot.map(|foot| {
            h_flex()
                .w_full()
                .flex_none()
                .min_h(theme::ROW_HEIGHT)
                .px(theme::SM)
                .py(dp(6.))
                .gap(theme::SM)
                .border_t_1()
                .border_color(p.hairline)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .child(foot)
        });
        v_flex()
            .w_full()
            .min_w_0()
            .map(|s| if self.fill { s.flex_1().min_h_0() } else { s.flex_none() })
            .children(head)
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .when(self.fill, |s| s.flex_1().min_h_0())
                    .when(!self.flush, |s| s.px(theme::SM).py(theme::SM).gap(theme::MD))
                    .children(self.children),
            )
            .children(foot)
    }
}

/// Things under each other with the page's gap.
pub fn stack(children: impl IntoIterator<Item = AnyElement>) -> Div {
    v_flex().w_full().min_w_0().gap(theme::XXL).children(children)
}

/// Two columns: what is read, and beside it, behind a thin line, what is known about it. Under each
/// other where a page has less than 860 design pixels.
pub fn columns(main: impl IntoElement, aside: impl IntoElement, window: &Window, cx: &App) -> AnyElement {
    if theme::room(window, cx) < 860. {
        return v_flex()
            .w_full()
            .gap(theme::XXL)
            .child(main)
            .child(aside)
            .into_any_element();
    }
    h_flex()
        .w_full()
        .items_stretch()
        .gap(theme::LG)
        .child(div().flex_1().min_w_0().child(main))
        .child(
            div()
                .flex_none()
                .w(dp(280.))
                .pl(theme::LG)
                .border_l_1()
                .border_color(palette(cx).hairline)
                .child(aside),
        )
        .into_any_element()
}

/// Names and values under each other.
#[derive(IntoElement, Default)]
pub struct Facts {
    facts: Vec<(SharedString, AnyElement)>,
    label_width: Option<Rems>,
}

impl Facts {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn fact(mut self, name: impl Into<SharedString>, value: impl IntoElement) -> Self {
        self.facts.push((name.into(), value.into_any_element()));
        self
    }

    /// Text, or a dash when it is empty.
    pub fn text(self, name: impl Into<SharedString>, value: impl AsRef<str>) -> Self {
        let value = words::or_none(value.as_ref());
        self.fact(name, div().min_w_0().child(value))
    }

    /// Left out when there is nothing to say.
    pub fn maybe(self, name: impl Into<SharedString>, value: Option<impl IntoElement>) -> Self {
        match value {
            Some(value) => self.fact(name, value),
            None => self,
        }
    }

    /// Room for the names; 112 unless they are longer.
    pub fn label_width(mut self, width: Rems) -> Self {
        self.label_width = Some(width);
        self
    }
}

impl RenderOnce for Facts {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let width = self.label_width.unwrap_or(dp(112.));
        v_flex()
            .w_full()
            .gap(dp(10.))
            .text_size(theme::BODY)
            .children(self.facts.into_iter().map(|(name, value)| {
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_start()
                    .gap(theme::MD)
                    .child(div().flex_none().w(width).text_color(p.dim).child(name))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .flex_wrap()
                            .gap(theme::ICON_GAP)
                            .child(value),
                    )
            }))
    }
}

/// A number and what it counts.
pub struct Stat {
    value: SharedString,
    label: SharedString,
    note: Option<(SharedString, Tone)>,
}

impl Stat {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            note: None,
        }
    }

    /// A few words under it, in the colour of what they mean.
    pub fn note(mut self, note: impl Into<SharedString>, tone: Tone) -> Self {
        self.note = Some((note.into(), tone));
        self
    }
}

/// The numbers that matter on a page, in one row with lines between them.
#[derive(IntoElement)]
pub struct Stats(Vec<Stat>);

impl Stats {
    pub fn new(stats: impl IntoIterator<Item = Stat>) -> Self {
        Self(stats.into_iter().collect())
    }
}

impl RenderOnce for Stats {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        h_flex()
            .w_full()
            .flex_none()
            .items_stretch()
            .children(self.0.into_iter().enumerate().map(|(ix, stat)| {
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .px(if ix == 0 { theme::SM } else { theme::LG })
                    .py(theme::XS)
                    .gap(dp(2.))
                    .when(ix > 0, |s| s.border_l_1().border_color(p.hairline))
                    .child(
                        div()
                            .text_size(theme::CAPTION)
                            .text_color(p.dim)
                            .truncate()
                            .child(stat.label),
                    )
                    .child(
                        div()
                            .text_size(theme::TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .font_features(theme::tabular())
                            .text_color(p.ink)
                            .truncate()
                            .child(stat.value),
                    )
                    .children(stat.note.map(|(note, tone)| {
                        div()
                            .text_size(theme::LABEL)
                            .text_color(tone.color(&p))
                            .truncate()
                            .child(note)
                    }))
            }))
    }
}

/// A sentence in a tinted box: something to know before going on.
pub fn note(tone: Tone, text: impl Into<SharedString>, action: Option<AnyElement>, cx: &App) -> AnyElement {
    let p = palette(cx);
    let color = tone.color(&p);
    let icon = match tone {
        Tone::Good => crate::icons::ok(),
        Tone::Warn | Tone::Bad => crate::icons::alert(),
        _ => crate::icons::info(),
    };
    let quiet = matches!(tone, Tone::Quiet | Tone::Plain);
    h_flex()
        .w_full()
        .flex_none()
        .items_start()
        .gap(theme::SM)
        .px(theme::MD)
        .py(theme::SM)
        .rounded(theme::RADIUS_ROW)
        .bg(if quiet { p.fill } else { gpui::Hsla { a: 0.06, ..color } })
        .text_size(theme::BODY)
        .text_color(p.ink)
        .child(div().flex_none().pt(dp(2.)).child(icon.size(dp(13.)).text_color(color)))
        .child(div().flex_1().min_w_0().child(text.into()))
        .children(action)
        .into_any_element()
}
