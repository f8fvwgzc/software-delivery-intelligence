//! The page. Its bar is the top of the window: back and forward, where one is, and what can be done.
//! Under a thin line comes what is in it.

use std::collections::HashMap;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, Global, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px, relative,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{Disableable as _, h_flex, v_flex};

use super::controls::icon_button;
use crate::theme::{self, dp, palette};
use crate::{Route, app, go, icons};

/// How wide what is in a page may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Width {
    /// Frames and tables.
    #[default]
    Wide,
    /// Text and forms.
    Reading,
    /// Boards and pictures: up to the edges.
    Full,
}

/// How far each page was scrolled: going back finds it as it was left.
#[derive(Default)]
struct Scrolls(HashMap<SharedString, ScrollHandle>);

impl Global for Scrolls {}

/// The scroll position that belongs to a key.
pub fn scroll_memory(key: impl Into<SharedString>, cx: &mut App) -> ScrollHandle {
    cx.default_global::<Scrolls>().0.entry(key.into()).or_default().clone()
}

/// Lets the window be moved by an element, as by a title bar. A button in it keeps its press.
pub fn moves_window(element: Div) -> Div {
    element.on_mouse_down(MouseButton::Left, |event, window, _| {
        if window.default_prevented() {
            return;
        }
        if event.click_count == 2 {
            window.titlebar_double_click();
        } else {
            window.start_window_move();
        }
    })
}

/// Hides or shows the sidebar. It is in the sidebar, and in the page's bar while that is hidden.
pub fn sidebar_button(cx: &App) -> AnyElement {
    let state = app(cx);
    let words = if state.read(cx).prefs.menu_hidden {
        "Show the sidebar (⌘B)"
    } else {
        "Hide the sidebar (⌘B)"
    };
    icon_button("sidebar", icons::sidebar(), words)
        .on_click(move |_, _, cx| state.update(cx, |s, cx| s.toggle_menu(cx)))
        .into_any_element()
}

/// See the module's words. Every screen's `render` returns one.
///
/// The bar finds out by itself what is before the title ([`Route::parent`]) and beside it
/// ([`Route::views`]).
#[derive(IntoElement)]
pub struct Page {
    title: SharedString,
    subtitle: Option<SharedString>,
    heading: Option<SharedString>,
    lead: Vec<AnyElement>,
    facts: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    tabs: Option<AnyElement>,
    width: Width,
    fill: bool,
    children: Vec<AnyElement>,
}

impl Page {
    /// `title` is short and stands in the bar: "Approvals", "#42".
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            heading: None,
            lead: Vec::new(),
            facts: Vec::new(),
            actions: Vec::new(),
            tabs: None,
            width: Width::Wide,
            fill: false,
            children: Vec::new(),
        }
    }

    /// A few quiet words behind the title. They give way where there is no room.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// The whole name of the one thing the page is about, over everything in it.
    pub fn heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.heading = Some(heading.into());
        self
    }

    /// Behind the heading, or the title when there is none: the state of what the page is about.
    pub fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead.push(lead.into_any_element());
        self
    }

    /// Facts under the heading: [`super::Person`]s, times, links.
    pub fn facts(mut self, facts: impl IntoIterator<Item = AnyElement>) -> Self {
        self.facts.extend(facts);
        self
    }

    /// At the right of the bar; the primary one last.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    pub fn actions(mut self, actions: impl IntoIterator<Item = AnyElement>) -> Self {
        self.actions.extend(actions);
        self
    }

    /// [`super::tabs`] under the heading, for views of the same thing.
    pub fn tabs(mut self, tabs: AnyElement) -> Self {
        self.tabs = Some(tabs);
        self
    }

    pub fn width(mut self, width: Width) -> Self {
        self.width = width;
        self
    }

    /// The page does not scroll: what is in it takes the room there is and scrolls itself.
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
}

/// Back and forward, with the place each leads to in its tooltip.
fn history(cx: &App) -> [AnyElement; 2] {
    let state = app(cx);
    let s = state.read(cx);
    let words = |verb: &str, to: Option<&Route>, key: &str| match to {
        Some(route) => format!("{verb} to {} ({key})", route.title()),
        None => format!("{verb} ({key})"),
    };
    let (back, forward) = (s.back_to(), s.forward_to());
    let (to_back, to_forward) = (state.clone(), state.clone());
    [
        icon_button("back", icons::back(), words("Back", back, "⌘["))
            .disabled(back.is_none())
            .on_click(move |_, _, cx| to_back.update(cx, |s, cx| s.go_back(cx)))
            .into_any_element(),
        icon_button("forward", icons::forward(), words("Forward", forward, "⌘]"))
            .disabled(forward.is_none())
            .on_click(move |_, _, cx| to_forward.update(cx, |s, cx| s.go_forward(cx)))
            .into_any_element(),
    ]
}

/// A word of the bar that leads somewhere.
fn step(ix: usize, words: SharedString, route: Route, cx: &App) -> AnyElement {
    let p = palette(cx);
    div()
        .id(("bar", ix))
        .flex_none()
        .cursor_pointer()
        .text_color(p.dim)
        .hover(move |s| s.text_color(p.ink))
        .child(words)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(move |_, _, cx| go(route.clone(), cx))
        .into_any_element()
}

impl RenderOnce for Page {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let (route, hidden) = {
            let state = app(cx).read(cx);
            (state.route.clone(), state.prefs.menu_hidden)
        };
        let key = route.page_key();
        let here = |words: SharedString| {
            div()
                .min_w_0()
                .truncate()
                .text_color(p.ink)
                .font_weight(FontWeight::MEDIUM)
                .child(words)
        };

        let views = route.views();
        let mut place: Vec<AnyElement> = Vec::new();
        if views.is_empty() {
            if let Some(parent) = route.parent() {
                place.push(step(0, parent.view_label(), parent, cx));
                place.push(
                    div()
                        .flex_none()
                        .text_color(p.line_strong)
                        .child("/")
                        .into_any_element(),
                );
            }
            place.push(here(self.title).into_any_element());
        } else {
            place.extend(views.into_iter().enumerate().map(|(ix, view)| {
                if view.page_key() == key {
                    here(view.view_label()).flex_none().into_any_element()
                } else {
                    step(ix, view.view_label(), view, cx)
                }
            }));
        }
        let (mut lead, facts) = (self.lead, self.facts);
        let mut heading = None;
        if let Some(words) = self.heading {
            let line = h_flex()
                .w_full()
                .min_w_0()
                .items_start()
                .gap(theme::MD)
                .child(
                    div()
                        .min_w_0()
                        .text_size(theme::TITLE)
                        .line_height(relative(1.35))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(words),
                )
                .children(
                    std::mem::take(&mut lead)
                        .into_iter()
                        .map(|l| h_flex().flex_none().h(dp(23.)).child(l)),
                );
            heading = Some(line);
        }
        let facts = (!facts.is_empty()).then(|| {
            h_flex()
                .w_full()
                .min_w_0()
                .flex_wrap()
                .gap_x(theme::LG)
                .gap_y(theme::XS)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .children(facts)
        });
        let head = (heading.is_some() || facts.is_some() || self.tabs.is_some()).then(|| {
            v_flex()
                .w_full()
                .flex_none()
                .px(theme::SM)
                .gap(dp(6.))
                .children(heading)
                .children(facts)
                .children(self.tabs)
        });

        let bar = moves_window(h_flex())
            .w_full()
            .flex_none()
            .h(theme::BAR)
            .pr(dp(14.))
            .pl(match (hidden, window.is_fullscreen()) {
                (true, false) => theme::LIGHTS,
                _ => px(10.),
            })
            .gap(dp(2.))
            .border_b_1()
            .border_color(p.hairline)
            .when(hidden, |s| s.child(sidebar_button(cx)))
            .children(history(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .pl(dp(6.))
                    .gap(if place.len() > 1 && route.parent().is_none() {
                        theme::LG
                    } else {
                        theme::SM
                    })
                    .text_size(theme::BODY)
                    .children(place)
                    .children(lead)
                    .children(self.subtitle.map(|words| {
                        div()
                            .min_w_0()
                            .truncate()
                            .pl(theme::XS)
                            .text_size(theme::CAPTION)
                            .text_color(p.dim)
                            .child(words)
                    })),
            )
            .child(h_flex().flex_none().pl(theme::MD).gap(theme::SM).children(self.actions));

        let limit = match self.width {
            Width::Wide => Some(theme::PAGE_WIDTH),
            Width::Reading => Some(theme::READING_WIDTH),
            Width::Full => None,
        };
        let body = v_flex()
            .w_full()
            .map(|s| match limit {
                Some(limit) => s
                    .max_w(limit + theme::LG + theme::LG)
                    .mx_auto()
                    .px(theme::LG)
                    .py(theme::XL)
                    .gap(theme::XXL),
                None => s,
            })
            .children(head)
            .children(self.children);
        let page = v_flex().size_full().min_w_0().child(bar);
        if self.fill {
            return page.child(body.flex_1().min_h_0());
        }
        let scroll = scroll_memory(key.clone(), cx);
        page.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id(SharedString::from(key))
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .child(body),
                )
                .vertical_scrollbar(&scroll),
        )
    }
}
