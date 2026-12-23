//! Lists and tables: rows with a thin line over each. Both live in a flush [`super::Frame`]; a row
//! that leads somewhere lights up.
//!
//! They draw every row: a page shows a summary and [`more_rows`] for the rest. For thousands of
//! rows use `gpui::uniform_list` in a frame that fills.

use std::rc::Rc;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::{h_flex, v_flex};

use crate::theme::{self, dp, palette};
use crate::{Route, go, icons, words};

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// One thing of a list: a title and quiet facts under it.
#[derive(IntoElement)]
pub struct ListRow {
    id: ElementId,
    lead: Option<AnyElement>,
    title: AnyElement,
    meta: Vec<AnyElement>,
    trail: Vec<AnyElement>,
    selected: bool,
    first: bool,
    on_click: Option<OnClick>,
}

impl ListRow {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self::with(id, div().truncate().child(title.into()))
    }

    /// A title that is more than words.
    pub fn with(id: impl Into<ElementId>, title: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            lead: None,
            title: title.into_any_element(),
            meta: Vec::new(),
            trail: Vec::new(),
            selected: false,
            first: false,
            on_click: None,
        }
    }

    /// An icon, an avatar or a dot before the title.
    pub fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(lead.into_any_element());
        self
    }

    /// A short fact on the second line. It is never cut.
    pub fn meta(mut self, meta: impl IntoElement) -> Self {
        self.meta
            .push(div().flex_none().whitespace_nowrap().child(meta).into_any_element());
        self
    }

    /// Words on the second line that give way where there is no room, whole in a tooltip.
    pub fn detail(mut self, text: impl Into<SharedString>) -> Self {
        self.meta.push(cell::text(text));
        self
    }

    /// At the right: a state, a time, a button.
    pub fn trail(mut self, trail: impl IntoElement) -> Self {
        self.trail.push(trail.into_any_element());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// No line over it.
    pub fn first(mut self, first: bool) -> Self {
        self.first = first;
        self
    }

    pub fn on_click(mut self, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }

    pub fn to(self, route: Route) -> Self {
        self.on_click(move |_, _, cx| go(route.clone(), cx))
    }

    /// Rows under each other with lines between them.
    pub fn list(rows: impl IntoIterator<Item = ListRow>) -> AnyElement {
        v_flex().w_full().children(rows).into_any_element()
    }
}

impl RenderOnce for ListRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let tall = !self.meta.is_empty();
        h_flex()
            .id(self.id)
            .w_full()
            .min_w_0()
            .flex_none()
            .min_h(if tall { dp(46.) } else { theme::ROW_HEIGHT })
            .px(theme::SM)
            .py(dp(if tall { 6. } else { 4. }))
            .gap(theme::MD)
            .when(!self.first, |s| s.border_t_1().border_color(p.hairline))
            .when(self.selected, |s| s.bg(p.selected))
            .when_some(self.on_click, |s, on_click| {
                s.cursor_pointer()
                    .when(!self.selected, |s| s.hover(move |s| s.bg(p.hover)))
                    .on_click(move |event, window, cx| on_click(event, window, cx))
            })
            .children(self.lead.map(|lead| div().flex_none().text_color(p.dim).child(lead)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(dp(2.))
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_size(theme::BODY)
                            .when(tall, |s| s.font_weight(FontWeight::MEDIUM))
                            .text_color(p.ink)
                            .child(self.title),
                    )
                    .when(tall, |s| {
                        s.child(
                            h_flex()
                                .w_full()
                                .min_w_0()
                                .overflow_hidden()
                                .gap(theme::MD)
                                .text_size(theme::CAPTION)
                                .text_color(p.dim)
                                .font_features(theme::tabular())
                                .children(self.meta),
                        )
                    }),
            )
            .when(!self.trail.is_empty(), |s| {
                s.child(
                    h_flex()
                        .flex_none()
                        .gap(theme::MD)
                        .text_size(theme::CAPTION)
                        .text_color(p.dim)
                        .font_features(theme::tabular())
                        .children(self.trail),
                )
            })
    }
}

/// The name of a group of rows inside a flush frame.
pub fn section(name: impl Into<SharedString>, count: Option<i64>, cx: &App) -> AnyElement {
    let p = palette(cx);
    h_flex()
        .w_full()
        .flex_none()
        .h(dp(32.))
        .pt(theme::SM)
        .px(theme::SM)
        .gap(theme::ICON_GAP)
        .text_size(theme::CAPTION)
        .text_color(p.dim)
        .child(name.into())
        .children(count.map(|n| div().child(words::number(n))))
        .into_any_element()
}

/// The last line of a list that has more: a click shows the rest.
pub fn more_rows(
    id: &'static str,
    words: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let p = palette(cx);
    h_flex()
        .id(id)
        .w_full()
        .h(theme::ROW_HEIGHT)
        .justify_center()
        .gap(theme::ICON_GAP)
        .border_t_1()
        .border_color(p.hairline)
        .text_size(theme::CAPTION)
        .text_color(p.dim)
        .cursor_pointer()
        .hover(move |s| s.bg(p.hover).text_color(p.ink))
        .child(words.into())
        .child(icons::down().size(theme::ICON_INLINE))
        .on_click(on_click)
        .into_any_element()
}

/// A column of a [`Table`].
#[derive(Debug, Clone, Copy)]
pub struct Col {
    title: &'static str,
    width: ColWidth,
    right: bool,
}

#[derive(Debug, Clone, Copy)]
enum ColWidth {
    Fixed(f32),
    Share(f32),
}

impl Col {
    /// Takes a share of what the fixed ones leave.
    pub const fn flex(title: &'static str, share: f32) -> Self {
        Self {
            title,
            width: ColWidth::Share(share),
            right: false,
        }
    }

    pub const fn fixed(title: &'static str, width: f32) -> Self {
        Self {
            title,
            width: ColWidth::Fixed(width),
            right: false,
        }
    }

    /// For numbers.
    pub const fn right(mut self) -> Self {
        self.right = true;
        self
    }
}

/// One row of a [`Table`].
pub struct TableRow {
    cells: Vec<AnyElement>,
    selected: bool,
    on_click: Option<OnClick>,
    /// Something under the row over the whole width: what it opens to.
    below: Option<AnyElement>,
}

impl TableRow {
    pub fn new(cells: impl IntoIterator<Item = AnyElement>) -> Self {
        Self {
            cells: cells.into_iter().collect(),
            selected: false,
            on_click: None,
            below: None,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_click(mut self, on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }

    pub fn to(self, route: Route) -> Self {
        self.on_click(move |_, _, cx| go(route.clone(), cx))
    }

    pub fn below(mut self, below: Option<AnyElement>) -> Self {
        self.below = below;
        self
    }
}

/// Rows whose facts are compared: a quiet head, then lines of 34.
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    cols: Vec<Col>,
    rows: Vec<TableRow>,
}

impl Table {
    pub fn new(id: impl Into<ElementId>, cols: impl IntoIterator<Item = Col>) -> Self {
        Self {
            id: id.into(),
            cols: cols.into_iter().collect(),
            rows: Vec::new(),
        }
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.rows.extend(rows);
        self
    }
}

impl RenderOnce for Table {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let place = |col: &Col, cell: AnyElement| {
            let cell = h_flex()
                .min_w_0()
                .overflow_hidden()
                .when(col.right, |s| s.justify_end())
                .child(cell);
            match col.width {
                ColWidth::Fixed(width) => cell.flex_none().w(dp(width)),
                ColWidth::Share(share) => cell.flex_grow(share).flex_shrink(1.).flex_basis(gpui::px(0.)),
            }
        };
        let titled = self.cols.iter().any(|col| !col.title.is_empty());
        let head = titled.then(|| {
            h_flex()
                .w_full()
                .flex_none()
                .h(dp(26.))
                .px(theme::SM)
                .gap(theme::MD)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .children(
                    self.cols
                        .iter()
                        .map(|col| place(col, div().truncate().child(col.title).into_any_element())),
                )
        });
        let cols = self.cols;
        v_flex()
            .id(self.id.clone())
            .w_full()
            .min_w_0()
            .children(head)
            .children(self.rows.into_iter().enumerate().map(|(ix, row)| {
                let line = h_flex()
                    .id(ix)
                    .w_full()
                    .min_h(theme::ROW_HEIGHT)
                    .px(theme::SM)
                    .py(theme::XS)
                    .gap(theme::MD)
                    .text_size(theme::CAPTION)
                    .text_color(p.ink)
                    .font_features(theme::tabular())
                    .when(row.selected, |s| s.bg(p.selected))
                    .when_some(row.on_click, |s, on_click| {
                        s.cursor_pointer()
                            .when(!row.selected, |s| s.hover(move |s| s.bg(p.hover)))
                            .on_click(move |event, window, cx| on_click(event, window, cx))
                    })
                    .children(cols.iter().zip(row.cells).map(|(col, cell)| place(col, cell)));
                v_flex()
                    .w_full()
                    .border_t_1()
                    .border_color(p.hairline)
                    .child(line)
                    .children(row.below)
            }))
    }
}

/// What the cells of a table are usually made of.
pub mod cell {
    use chrono::{DateTime, Utc};
    use gpui::prelude::FluentBuilder as _;
    use gpui::{
        AnyElement, App, Div, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
        Stateful, StatefulInteractiveElement as _, Styled as _, div,
    };

    use super::super::text::tip;
    use crate::theme::{self, palette};
    use crate::words;

    /// Words longer than this may be cut and are whole in a tooltip.
    const LONG: usize = 14;

    fn words_of(text: SharedString) -> Stateful<Div> {
        let whole = (text.chars().count() > LONG).then(|| text.clone());
        div()
            .id(ElementId::from(SharedString::from(format!("cell-{text}"))))
            .min_w_0()
            .truncate()
            .child(text)
            .when_some(whole, |s, whole| s.tooltip(tip(whole)))
    }

    /// Plain words.
    pub fn text(text: impl Into<SharedString>) -> AnyElement {
        words_of(text.into()).into_any_element()
    }

    /// What the row is about.
    pub fn name(text: impl Into<SharedString>) -> AnyElement {
        words_of(text.into()).text_size(theme::BODY).into_any_element()
    }

    pub fn dim(text: impl Into<SharedString>, cx: &App) -> AnyElement {
        words_of(text.into()).text_color(palette(cx).dim).into_any_element()
    }

    /// Ids, paths, versions.
    pub fn mono(text: impl Into<SharedString>, cx: &App) -> AnyElement {
        words_of(text.into()).font_family(theme::mono(cx)).into_any_element()
    }

    pub fn number(n: i64) -> AnyElement {
        div().child(words::number(n)).into_any_element()
    }

    /// How long ago, with the whole date as its tooltip.
    pub fn ago(at: DateTime<Utc>, cx: &App) -> AnyElement {
        div()
            .id(ElementId::from(SharedString::from(format!(
                "ago-{}",
                at.timestamp_micros()
            ))))
            .flex_none()
            .whitespace_nowrap()
            .text_color(palette(cx).dim)
            .child(words::ago(at))
            .tooltip(tip(words::when(at)))
            .into_any_element()
    }

    pub fn maybe_ago(at: Option<DateTime<Utc>>, cx: &App) -> AnyElement {
        match at {
            Some(at) => ago(at, cx),
            None => dim(words::NONE, cx),
        }
    }
}
