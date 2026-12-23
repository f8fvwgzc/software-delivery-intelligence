//! Things joined by wires: from top to bottom in bands, or from left to right in layers.

use super::card::{Card, marks, measured};
use super::{Ends, LABEL_HIGH, group, label, thing, wire};
use crate::board::geometry::{Area, Pt, area, pt};
use crate::board::scene::{Scene, Tip};
use crate::board::text::Ruler;
use crate::diagrams::chart::{Chart, Sort};
use crate::diagrams::stacked::{self, Member, PAD, PAD_TOP};
use crate::layout::{Node, Route, Spacing, Wire, layered};

const SPACING: Spacing = Spacing {
    layer: 56.,
    node: 22.,
    lane: PAD + PAD_TOP + 26.,
    pin: 0.,
};

const ARROW: Ends = Ends {
    tail: Tip::Plain,
    head: Tip::Arrow,
};

fn put(
    chart: &Chart,
    scene: &mut Scene,
    cards: Vec<Card>,
    areas: &[Area],
    groups: &[Option<Area>],
    routes: Vec<Route>,
    ruler: &Ruler,
) {
    for (of, room) in chart.groups.iter().zip(groups) {
        if let Some(room) = room {
            group(scene, &of.name, *room, ruler);
        }
    }
    for (ix, (join, route)) in chart.joins.iter().zip(routes).enumerate() {
        wire(scene, ix, join, route, ARROW, ruler);
    }
    for (ix, ((of, card), place)) in chart.things.iter().zip(cards).zip(areas).enumerate() {
        let cut = card.cut;
        thing(scene, ix, of, *place, cut, marks(card, of.sort, *place));
    }
}

/// Wider than this a drawing in layers is no longer read from top to bottom.
const LAYERS_WIDEST: f32 = 1500.;

/// Layers from top to bottom: what the layout does from left to right, with the axes changed over.
fn falling(chart: &Chart, cards: &[Card], ruler: &Ruler) -> Option<(Vec<Area>, Vec<Route>)> {
    let nodes: Vec<Node> = cards
        .iter()
        .map(|card| Node {
            w: card.h,
            h: card.w,
            ..Node::default()
        })
        .collect();
    let wires: Vec<Wire> = chart
        .joins
        .iter()
        .map(|join| Wire {
            from: join.from,
            to: join.to,
            label: label(join, ruler).map(|(_, width)| (LABEL_HIGH, width)),
            ..Wire::default()
        })
        .collect();
    let spacing = Spacing {
        layer: 40.,
        node: 36.,
        ..SPACING
    };
    let laid = layered(&nodes, &wires, &spacing);
    let areas: Vec<Area> = laid.areas.iter().map(|a| area(a.y, a.x, a.h, a.w)).collect();
    let turned = |p: Pt| pt(p.y, p.x);
    let routes = laid.routes.into_iter().map(|route| Route {
        points: route.points.into_iter().map(turned).collect(),
        label: route.label.map(turned),
    });
    let width = Area::around(&areas)?.w;
    (width <= LAYERS_WIDEST).then(|| (areas, routes.collect()))
}

pub fn down(chart: &Chart, ruler: &Ruler, scene: &mut Scene) {
    let cards: Vec<Card> = chart.things.iter().map(|t| measured(t, ruler)).collect();
    if chart.groups.is_empty()
        && let Some((areas, routes)) = falling(chart, &cards, ruler)
    {
        put(chart, scene, cards, &areas, &[], routes, ruler);
        return;
    }
    let members: Vec<Member> = chart
        .things
        .iter()
        .zip(&cards)
        .map(|(of, card)| Member {
            w: card.w,
            h: card.h,
            group: of.group,
            actor: of.sort == Sort::Actor,
            store: of.sort == Sort::Store,
        })
        .collect();
    let names: Vec<String> = chart.groups.iter().map(|g| format!("{} {}", g.id, g.name)).collect();
    let links: Vec<stacked::Link> = chart
        .joins
        .iter()
        .map(|join| stacked::Link {
            from: join.from,
            to: join.to,
            label: label(join, ruler).map(|(_, width)| width),
        })
        .collect();
    let bands = stacked::bands(&members, &names, &links);
    let routes = stacked::route(&links, &bands.areas, &bands.rows, &bands.groups);
    put(chart, scene, cards, &bands.areas, &bands.groups, routes, ruler);
}

/// Around the things of each group.
pub fn rooms(chart: &Chart, areas: &[Area]) -> Vec<Option<Area>> {
    let room = |group: usize| {
        let own = chart.things.iter().zip(areas).filter(|(t, _)| t.group == Some(group));
        let inner = Area::around(own.map(|(_, a)| a))?;
        Some(area(
            inner.x - PAD,
            inner.y - PAD_TOP,
            inner.w + PAD * 2.,
            inner.h + PAD + PAD_TOP,
        ))
    };
    (0..chart.groups.len()).map(room).collect()
}

pub fn right(chart: &Chart, ruler: &Ruler, scene: &mut Scene) {
    let cards: Vec<Card> = chart.things.iter().map(|t| measured(t, ruler)).collect();
    let nodes: Vec<Node> = chart
        .things
        .iter()
        .zip(&cards)
        .map(|(of, card)| Node {
            w: card.w,
            h: card.h,
            // What is in no group lies above the groups.
            lane: of.group.map_or(0, |g| g + 1),
            ..Node::default()
        })
        .collect();
    let wires: Vec<Wire> = chart
        .joins
        .iter()
        .map(|join| Wire {
            from: join.from,
            to: join.to,
            label: label(join, ruler).map(|(_, width)| (width, LABEL_HIGH)),
            ..Wire::default()
        })
        .collect();
    let laid = layered(&nodes, &wires, &SPACING);
    let rooms = rooms(chart, &laid.areas);
    put(chart, scene, cards, &laid.areas, &rooms, laid.routes, ruler);
}
