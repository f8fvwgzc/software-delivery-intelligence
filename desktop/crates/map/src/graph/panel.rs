//! What the panel says about the selected node: what it is, what it touches, what a change reaches.

use std::collections::BTreeMap;

use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::{Sizable as _, h_flex, v_flex};
use sdi_client::models::{ImpactAnalysis, ImpactedNode, Role as Access};
use sdi_ui::parts::{Facts, Off as _, Shape, button, link, mono, region};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Route, needs, words as say};

use super::hierarchy::{Neighbour, neighbours};
use super::sheet::Card;
use super::view::MapView;
use super::words;
use crate::side::{part, quiet, rest, side, touching};

/// Neighbours that are listed before one asks for the rest.
const SHOWN: usize = 7;

/// What a change reaches, the nearest first. The server may name a node it could not find.
fn by_distance(found: &ImpactAnalysis) -> BTreeMap<i64, Vec<&ImpactedNode>> {
    let mut steps: BTreeMap<i64, Vec<&ImpactedNode>> = BTreeMap::new();
    for hit in found.impacted.iter().filter(|hit| hit.node.is_some()) {
        steps.entry(hit.distance).or_default().push(hit);
    }
    steps
}

fn how(neighbour: &Neighbour) -> String {
    let relations = neighbour.relations.join(", ");
    match neighbour.count {
        n if n > neighbour.relations.len() => format!("{relations} ×{}", say::number(n as i64)),
        _ => relations,
    }
}

impl MapView {
    /// The panel, while something is selected.
    pub(super) fn panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let chosen = self.chosen.as_ref()?;
        let card = self.sheet.cards.iter().find(|c| Some(&c.id) == chosen.card.as_ref());
        match &chosen.node {
            Some(id) => Some(self.node_panel(self.tree.find(id)?, card, cx)),
            None => Some(self.group_panel(card?, cx)),
        }
    }

    fn group_panel(&self, card: &Card, cx: &mut Context<Self>) -> AnyElement {
        let id = SharedString::from(format!("members-{}", card.id));
        let shown = if self.whole.contains(&id) {
            usize::MAX
        } else {
            SHOWN * 2
        };
        let mut names: Vec<usize> = card
            .members
            .iter()
            .copied()
            .filter(|m| self.is_top_member(card, *m))
            .collect();
        names.sort_by_key(|ix| self.tree.node(*ix).label.to_lowercase());
        let mut rows: Vec<AnyElement> = names
            .iter()
            .take(shown)
            .map(|ix| {
                let (ix, node) = (*ix, self.tree.node(*ix));
                let detail = words::made_with(node).unwrap_or_default().to_owned();
                let on_click = cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, window, cx| {
                    this.reveal(ix, window, cx);
                });
                touching(format!("member-{}", node.id), node.label.clone(), detail, on_click, cx)
            })
            .collect();
        if names.len() > shown {
            rows.push(self.rest_of(id, names.len() - shown, cx));
        }
        let unfold = {
            let card = card.clone();
            button("unfold", "Show them on the map")
                .on_click(cx.listener(move |this, _, window, cx| this.open_card(&card, window, cx)))
                .into_any_element()
        };
        let parts = vec![
            quiet("They touch no other part, so the map keeps them together.", cx),
            h_flex().child(unfold).into_any_element(),
            part("Parts", Some(names.len()), rows, cx),
        ];
        let close = cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.clear(cx));
        let kind = format!("{} {}", say::number(card.inside as i64), words::plural(card.kind));
        side(&card.id, card.name.clone(), kind, close, parts, cx)
    }

    /// A group stands for its cards and all in them; only the cards are named.
    fn is_top_member(&self, card: &Card, node: usize) -> bool {
        self.tree.up_from(node).skip(1).all(|up| !card.members.contains(&up))
    }

    fn node_panel(&self, ix: usize, card: Option<&Card>, cx: &mut Context<Self>) -> AnyElement {
        let node = self.tree.node(ix);
        let mut parts: Vec<AnyElement> = Vec::new();
        let description = node.description.trim();
        if !description.is_empty() {
            parts.push(quiet(description.to_owned(), cx));
        }
        parts.extend(self.buttons(ix, card, cx));
        // Somebody asked for it: it is the first thing they read.
        parts.extend(self.reached(&node.id, cx));

        let mut facts = Facts::new().label_width(dp(84.));
        let mut any = false;
        if !node.source_path.is_empty() {
            any = true;
            let route = Route::code(self.project.clone(), node.source_path.clone());
            facts = facts.fact("Source", link(route, node.source_path.clone(), cx));
        }
        for (name, value) in node.attributes.iter().filter(|(_, value)| !value.trim().is_empty()) {
            any = true;
            let name = words::upper_first(&words::relation(name));
            facts = facts.fact(
                name,
                div().min_w_0().child(value.replace(',', ", ").replace(",  ", ", ")),
            );
        }
        if any || !node.key.is_empty() {
            facts = facts.maybe(
                "Key",
                (!node.key.is_empty()).then(|| mono(node.key.clone(), cx).min_w_0()),
            );
            parts.push(facts.into_any_element());
        }

        let (used_by, uses) = neighbours(&self.tree, ix);
        if used_by.is_empty() && uses.is_empty() {
            parts.push(quiet("Nothing uses it and it uses nothing the scan could see.", cx));
        }
        for (name, list) in [("Used by", used_by), ("Uses", uses)] {
            if !list.is_empty() {
                parts.push(self.touched(name, &list, cx));
            }
        }
        let close = cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.clear(cx));
        side(&node.id, node.label.clone(), words::label(node.kind), close, parts, cx)
    }

    fn buttons(&self, ix: usize, card: Option<&Card>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.tree.node(ix).id.clone();
        let inside = self.tree.count_inside(ix);
        let here = self.sheet.focus == Some(ix) || self.tree.codebase == Some(ix);
        let open = (inside > 0 && !here && self.tree.find_shown(&id).is_some()).then(|| {
            button("open-part", format!("Open · {} inside", say::number(inside as i64)))
                .small()
                .on_click(cx.listener(move |this, _, window, cx| this.go_inside(ix, window, cx)))
                .into_any_element()
        });
        // A neighbour or a hit of the search: it can be seen among the parts it belongs to.
        let elsewhere = card.is_some_and(|c| {
            self.asked.is_some() || matches!(c.role, super::sheet::Role::UsedBy | super::sheet::Role::Uses)
        });
        let show = elsewhere.then(|| {
            button("show-part", "Show in its place")
                .small()
                .on_click(cx.listener(move |this, _, window, cx| this.reveal(ix, window, cx)))
                .into_any_element()
        });
        let asked = self.impact.as_ref().is_some_and(|(node, _)| *node == id);
        let impact = (!asked).then(|| {
            button("impact", "Impact analysis")
                .small()
                .on_click(cx.listener(move |this, _, _, cx| this.analyze(id.clone(), cx)))
                .off(needs(Access::Member, cx))
        });
        let buttons: Vec<AnyElement> = [open, show, impact].into_iter().flatten().collect();
        (!buttons.is_empty()).then(|| {
            h_flex()
                .w_full()
                .flex_wrap()
                .gap(theme::SM)
                .children(buttons)
                .into_any_element()
        })
    }

    fn rest_of(&self, id: SharedString, more: usize, cx: &mut Context<Self>) -> AnyElement {
        let key = id.clone();
        let on_click = cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, _, cx| {
            this.whole.insert(key.clone());
            cx.notify();
        });
        rest(format!("rest-{id}"), more, on_click, cx)
    }

    fn touched(&self, name: &'static str, list: &[Neighbour], cx: &mut Context<Self>) -> AnyElement {
        let shown = if self.whole.contains(name) { usize::MAX } else { SHOWN };
        let mut rows: Vec<AnyElement> = list
            .iter()
            .take(shown)
            .map(|neighbour| {
                let (ix, node) = (neighbour.node, self.tree.node(neighbour.node));
                let on_click = cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, window, cx| {
                    this.reveal(ix, window, cx);
                });
                let id = format!("{name}-{}", node.id);
                touching(id, node.label.clone(), how(neighbour), on_click, cx)
            })
            .collect();
        if list.len() > shown {
            rows.push(self.rest_of(name.into(), list.len() - shown, cx));
        }
        part(name, Some(list.len()), rows, cx)
    }

    /// What a change to the node reaches, once somebody asked.
    fn reached(&self, node: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (_, query) = self.impact.as_ref().filter(|(asked, _)| asked == node)?;
        let count = query.read(cx).value().map(|found| found.impacted.len());
        let body = region(query, Shape::Text(3), cx, |found, cx| {
            if found.impacted.is_empty() {
                return quiet("No other node is connected to this one. A change here stays local.", cx);
            }
            let summary = found.summary.trim();
            let steps = by_distance(found).into_iter().map(|(distance, hits)| {
                let key = SharedString::from(format!("step-{distance}"));
                let shown = if self.whole.contains(&key) { usize::MAX } else { SHOWN };
                let mut rows: Vec<AnyElement> = Vec::new();
                for hit in hits.iter().take(shown) {
                    let Some(node) = &hit.node else { continue };
                    let id = node.id.clone();
                    let on_click = cx.listener(move |this: &mut Self, _: &gpui::ClickEvent, window, cx| {
                        if let Some(ix) = this.tree.find(&id) {
                            this.reveal(ix, window, cx);
                        }
                    });
                    let via = hit
                        .via
                        .iter()
                        .map(|v| words::relation(v))
                        .collect::<Vec<_>>()
                        .join(" › ");
                    rows.push(touching(
                        format!("hit-{}", node.id),
                        node.label.clone(),
                        via,
                        on_click,
                        cx,
                    ));
                }
                if hits.len() > shown {
                    rows.push(self.rest_of(key, hits.len() - shown, cx));
                }
                part(words::upper_first(&words::hops(distance)), Some(hits.len()), rows, cx)
            });
            let steps: Vec<AnyElement> = steps.collect();
            v_flex()
                .w_full()
                .gap(theme::MD)
                .when(!summary.is_empty(), |s| s.child(quiet(summary.to_owned(), cx)))
                .children(steps)
                .into_any_element()
        });
        Some(part("What a change reaches", count, vec![body], cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdi_client::models::GraphNode;

    #[test]
    fn hits_are_grouped_from_near_to_far() {
        let hit = |distance: i64, known: bool| ImpactedNode {
            distance,
            node: known.then(GraphNode::default),
            ..ImpactedNode::default()
        };
        let found = ImpactAnalysis {
            impacted: vec![hit(2, true), hit(1, true), hit(2, true), hit(3, false)],
            ..ImpactAnalysis::default()
        };
        let steps: Vec<(i64, usize)> = by_distance(&found)
            .into_iter()
            .map(|(d, hits)| (d, hits.len()))
            .collect();
        assert_eq!(steps, [(1, 1), (2, 2)]);
    }

    #[test]
    fn a_count_is_told_when_it_says_more_than_the_words() {
        let neighbour = |count: usize| Neighbour {
            node: 0,
            relations: vec!["calls".into(), "reads from".into()],
            count,
        };
        assert_eq!(how(&neighbour(2)), "calls, reads from");
        assert_eq!(how(&neighbour(5)), "calls, reads from ×5");
    }
}
