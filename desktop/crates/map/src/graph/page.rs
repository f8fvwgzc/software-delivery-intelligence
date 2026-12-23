//! The map on screen: the board with the way back over it, the search and filter in the bar, and the
//! panel at the right while something is selected.

use std::collections::HashSet;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::checkbox::Checkbox;
use gpui_component::popover::Popover;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::NodeKind;
use sdi_ui::parts::{
    Page, Shape, Tone, Width, button, empty, icon_button, note, placeholder, region, search_box, skeleton,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{ProjectTab, Route, go, icons, words as say};

use super::sheet::Scope;
use super::view::MapView;
use super::words;

impl MapView {
    /// The kinds that are in the graph, each with how many nodes are of it.
    fn kinds(&self) -> Vec<(NodeKind, usize)> {
        let count = |kind: NodeKind| self.tree.graph.nodes.iter().filter(|n| n.kind == kind).count();
        words::KINDS
            .iter()
            .map(|k| (*k, count(*k)))
            .filter(|(_, n)| *n > 0)
            .collect()
    }

    fn filter(&self, cx: &mut Context<Self>) -> AnyElement {
        let kinds = self.kinds();
        let (hidden, history) = (self.hidden.clone(), self.history);
        let view = cx.entity();
        Popover::new("shown")
            .anchor(gpui::Anchor::TopRight)
            .trigger(icon_button("filter", icons::filter(), "What the map shows"))
            .content(move |_, _, cx| {
                let p = palette(cx);
                let rows = kinds.iter().map(|(kind, count)| {
                    let (kind, view, hidden) = (*kind, view.clone(), hidden.clone());
                    h_flex()
                        .w_full()
                        .h(dp(26.))
                        .gap(theme::SM)
                        .child(
                            Checkbox::new(SharedString::from(format!("kind-{kind}")))
                                .label(words::label(kind))
                                .checked(!hidden.contains(&kind))
                                .on_change(move |shown, _, cx| {
                                    let mut hidden = hidden.clone();
                                    if *shown {
                                        hidden.remove(&kind);
                                    } else {
                                        hidden.insert(kind);
                                    }
                                    view.update(cx, |this, cx| this.hide(hidden, cx));
                                }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_right()
                                .text_size(theme::CAPTION)
                                .text_color(p.dim)
                                .child(say::number(*count as i64)),
                        )
                });
                let of_history = view.clone();
                v_flex()
                    .w(dp(216.))
                    .text_size(theme::BODY)
                    .children(rows)
                    .child(div().my(theme::SM).h(gpui::px(1.)).bg(p.hairline))
                    .child(
                        h_flex().h(dp(26.)).child(
                            Checkbox::new("history")
                                .label("Relations that ended")
                                .checked(history)
                                .on_change(move |on, _, cx| {
                                    of_history.update(cx, |this, cx| this.show_history(*on, cx));
                                }),
                        ),
                    )
            })
            .into_any_element()
    }

    /// Where one is, from the whole to the part, and a way back to each.
    fn trail(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let step = |id: SharedString, name: String, here: bool| {
            div()
                .id(id)
                .max_w(dp(200.))
                .truncate()
                .text_color(if here { p.ink } else { p.dim })
                .when(here, |s| s.font_weight(FontWeight::MEDIUM))
                .when(!here, |s| s.cursor_pointer().hover(move |s| s.text_color(p.ink)))
                .child(name)
        };
        let whole = self
            .tree
            .codebase
            .map_or("Overview".to_owned(), |ix| self.tree.node(ix).label.clone());
        let mut steps: Vec<AnyElement> = Vec::new();
        if self.sheet.cards.is_empty() {
            // The board itself says that nothing was found.
        } else if let Some(asked) = &self.asked {
            let found = say::counted(self.sheet.cards.len(), "part");
            steps.push(div().child(format!("{found} with “{asked}”")).into_any_element());
        } else {
            let focus = self.sheet.focus;
            let way: Vec<usize> = focus.map(|ix| self.tree.up_from(ix).collect()).unwrap_or_default();
            let mut inner: Vec<usize> = way.into_iter().filter(|ix| Some(*ix) != self.tree.codebase).collect();
            inner.reverse();
            let next = inner.first().copied();
            let root = step("trail-whole".into(), whole, focus.is_none()).when(focus.is_some(), |s| {
                s.on_click(cx.listener(move |this, _, window, cx| this.go(Scope::Overview, next, window, cx)))
            });
            steps.push(root.into_any_element());
            for (at, ix) in inner.iter().copied().enumerate() {
                steps.push(div().text_color(p.line_strong).child("/").into_any_element());
                let node = self.tree.node(ix);
                let (id, here, next) = (node.id.clone(), focus == Some(ix), inner.get(at + 1).copied());
                let place = step(format!("trail-{id}").into(), node.label.clone(), here).when(!here, |s| {
                    s.on_click(cx.listener(move |this, _, window, cx| {
                        this.go(Scope::Inside(id.clone().into()), next, window, cx);
                    }))
                });
                steps.push(place.into_any_element());
            }
        }
        // The node one looks into has no card on its own level, and the repository none at all.
        let about = match (self.asked.is_some(), self.sheet.focus) {
            (true, _) => None,
            (false, Some(focus)) => Some((focus, "About this part")),
            (false, None) => self.tree.codebase.map(|ix| (ix, "About this repository")),
        };
        let about = about.map(|(ix, words)| {
            icon_button("about", icons::info(), words)
                .on_click(cx.listener(move |this, _, _, cx| this.choose_node(ix, cx)))
        });
        h_flex()
            .id("trail")
            .absolute()
            .top(dp(10.))
            .left(theme::LG)
            .max_w_full()
            .h(dp(26.))
            .gap(dp(6.))
            // The drawing may lie under it.
            .bg(p.window)
            .rounded(theme::RADIUS_ROW)
            .text_size(theme::BODY)
            .occlude()
            .children(steps)
            .children(about)
            .into_any_element()
    }

    fn board(&self, cx: &mut Context<Self>) -> AnyElement {
        let nothing = self.sheet.cards.is_empty();
        let middle = if nothing {
            let clear = button("clear", "Show everything").on_click(cx.listener(|this, _, window, cx| {
                this.hide(HashSet::new(), cx);
                this.end_search(window, cx);
            }));
            let text = "No part has these words in its name, or its kind is not shown.";
            placeholder(empty(
                icons::search(),
                "Nothing matches",
                text,
                Some(clear.into_any_element()),
                cx,
            ))
        } else {
            self.board.clone().into_any_element()
        };
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(middle)
            .child(self.trail(cx))
            .into_any_element()
    }

    fn typed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "/" && !event.keystroke.modifiers.platform {
            cx.stop_propagation();
            window.prevent_default();
            self.search.update(cx, |search, cx| search.focus(window, cx));
        }
    }
}

impl Render for MapView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (loaded, error) = {
            let graph = self.graph.read(cx);
            (graph.value().map(|g| g.nodes.len()), graph.error().cloned())
        };
        let page = Page::new("Map").width(Width::Full).fill();
        let Some(count) = loaded else {
            let waiting = region(&self.graph, Shape::Block(dp(420.)), cx, |_, _| skeleton(Shape::Text(3)));
            return page.child(div().size_full().p(theme::XXL).child(waiting));
        };
        if count == 0 {
            let route = Route::project(self.project.clone(), ProjectTab::Understanding);
            let open = button("to-project", "Open the project").on_click(move |_, _, cx| go(route.clone(), cx));
            let text =
                "The map is made from the first scan that succeeds: the parts of the project and how they are joined.";
            let nothing = empty(
                icons::architecture(),
                "No map yet",
                text,
                Some(open.into_any_element()),
                cx,
            );
            return page.child(placeholder(nothing));
        }
        let shown = self.tree.all_shown().count();
        let words = match (shown < count, self.fresh.len()) {
            (true, _) => format!("{} of {} shown", say::number(shown as i64), say::counted(count, "part")),
            (false, 0) => String::new(),
            (false, new) => format!("{} new since you opened it", say::number(new as i64)),
        };
        let stale = error.map(|error| {
            let retry = {
                let graph = self.graph.clone();
                button("retry", "Try again").on_click(move |_, _, cx| graph.update(cx, |graph, cx| graph.refetch(cx)))
            };
            let words = format!("This is the last map; refreshing failed: {error}");
            div()
                .flex_none()
                .p(theme::SM)
                .child(note(Tone::Warn, words, Some(retry.into_any_element()), cx))
        });
        let panel = self.panel(cx);
        page.when(!words.is_empty(), |page| page.subtitle(words))
            .action(search_box(&self.search, cx))
            .action(self.filter(cx))
            .child(
                v_flex()
                    .id("map")
                    .size_full()
                    .on_key_down(cx.listener(|this, event, window, cx| this.typed(event, window, cx)))
                    .children(stale)
                    .child(
                        h_flex()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .items_start()
                            .child(self.board(cx))
                            .children(panel),
                    ),
            )
    }
}
