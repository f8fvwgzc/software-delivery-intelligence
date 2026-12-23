//! The page of a diagram: the drawing, its source, and what it was made from.

use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Diagram, DiagramKind, Role};
use sdi_ui::parts::{
    Off as _, Page, Pick, Shape, Tone, Width, button, empty, icon_button, menu_button, note, placeholder, region,
    skeleton, tabs,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{icons, needs, words as say};

use super::actions::DELETE;
use super::view::{DiagramView, REGENERATE, Tab};
use super::words;

const TABS: [(Tab, &str); 3] = [
    (Tab::Drawing, "Drawing"),
    (Tab::Source, "Source"),
    (Tab::About, "About"),
];

impl DiagramView {
    fn tab_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let at = TABS.iter().position(|(tab, _)| *tab == self.tab).unwrap_or_default();
        let labels = TABS.map(|(_, label)| (gpui::SharedString::from(label), None));
        let pick = cx.listener(|this, at: &usize, window, cx| {
            if let Some((tab, _)) = TABS.get(*at) {
                this.show(*tab, window, cx);
            }
        });
        tabs(
            "diagram-tabs",
            labels,
            at,
            move |at, window, cx| pick(&at, window, cx),
            cx,
        )
    }

    fn menu(&self, diagram: &Diagram, cx: &mut Context<Self>) -> AnyElement {
        let off = needs(Role::Member, cx);
        let view = cx.entity();
        let pick = |label: &'static str, act: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let view = view.clone();
            Pick::new(label, move |window, cx| {
                view.update(cx, |this, cx| act(this, window, cx))
            })
        };
        let nothing = self.board.read(cx).scene().is_empty();
        let source = diagram.mermaid.as_deref().is_some_and(|m| !m.is_empty());
        let more = icon_button("more", icons::more(), "More").loading(self.is_busy(DELETE));
        menu_button(
            more,
            vec![
                pick("Rename…", Self::rename).off(off.clone()),
                pick("Save as SVG…", Self::export).disabled(nothing),
                pick("Copy the Mermaid source", Self::copy_source).disabled(!source),
                pick("Delete…", Self::delete).danger().off(off),
            ],
        )
    }

    fn drawing(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.chart.things.is_empty() {
            let (text, label, tab) = match &self.trouble {
                Some(trouble) => (trouble.to_string(), "Open the source", Tab::Source),
                None => (
                    "The scan found nothing for this kind. Try another kind, or draw it again after the next scan."
                        .into(),
                    "What it was made from",
                    Tab::About,
                ),
            };
            let open =
                button("open-tab", label).on_click(cx.listener(move |this, _, window, cx| this.show(tab, window, cx)));
            let nothing = empty(
                icons::diagrams(),
                "Nothing to draw",
                text,
                Some(open.into_any_element()),
                cx,
            );
            return placeholder(nothing);
        }
        let stale = self.trouble.clone().map(|trouble| {
            let words = format!("The source cannot be drawn here, so this is what was generated before. {trouble}");
            div()
                .flex_none()
                .w_full()
                .p(theme::SM)
                .child(note(Tone::Warn, words, None, cx))
        });
        let inferred = self.chart.joins.iter().any(|j| j.dashed && self.chart.is_inferred(j));
        let panel = self.panel(cx);
        v_flex()
            .size_full()
            .children(stale)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .items_start()
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(self.board.clone())
                            .when(inferred, |s| s.child(dashes(cx))),
                    )
                    .children(panel),
            )
            .into_any_element()
    }
}

/// What a dashed wire means, in the corner where nobody looks unless they want to know.
fn dashes(cx: &gpui::App) -> impl IntoElement + use<> {
    let p = palette(cx);
    h_flex()
        .absolute()
        .left(theme::LG)
        .bottom(theme::LG)
        .gap(theme::SM)
        .px(theme::XS)
        .bg(p.window)
        .text_size(theme::CAPTION)
        .text_color(p.dim)
        .child(
            div()
                .w(dp(22.))
                .h(px(0.))
                .border_t_1()
                .border_dashed()
                .border_color(p.dim),
        )
        .child("Inferred: no file shows it")
}

impl Render for DiagramView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::new("Diagram").width(Width::Full).fill();
        let Some(diagram) = self.diagram.read(cx).value().cloned() else {
            let waiting = region(&self.diagram, Shape::Block(dp(420.)), cx, |_, _| {
                skeleton(Shape::Text(3))
            });
            return page.child(div().size_full().p(theme::XXL).child(waiting));
        };
        // The server would ask for the words it was made from, and nobody kept them.
        let custom = (diagram.kind == DiagramKind::Custom)
            .then(|| "It was made from somebody's words or source: make a new one for other words".into());
        let regenerate = button("regenerate", "Draw again")
            .loading(self.is_busy(REGENERATE))
            .tooltip("Makes a new diagram of this kind from the last scan. This one stays.")
            .on_click(cx.listener(|this, _, window, cx| this.regenerate(window, cx)))
            .off(needs(Role::Member, cx).or(custom));
        let content = match self.tab {
            Tab::Drawing => self.drawing(cx),
            Tab::Source => self.source.clone().into_any_element(),
            Tab::About => self.about(&diagram, cx),
        };
        let error = self.diagram.read(cx).error().cloned();
        let stale = error.map(|error| {
            let words = format!("This is the last answer; refreshing failed: {error}");
            div()
                .flex_none()
                .w_full()
                .p(theme::SM)
                .child(note(Tone::Warn, words, None, cx))
        });
        let changed = format!("{} · {}", words::kind(diagram.kind), say::ago(diagram.updated_at));
        Page::new(diagram.title.clone())
            .width(Width::Full)
            .fill()
            .subtitle(changed)
            .action(regenerate)
            .action(self.menu(&diagram, cx))
            .tabs(self.tab_bar(cx))
            .child(
                v_flex()
                    .size_full()
                    .children(stale)
                    .child(div().flex_1().min_h_0().w_full().child(content)),
            )
    }
}
