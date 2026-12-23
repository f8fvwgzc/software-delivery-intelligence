//! Draws a sheet of the map: white cards with a thin line, joined by grey wires. A kind shows in the
//! shape where the shape is known by everybody (a drum keeps data, a pill is somebody else's), else
//! in the small words.

use std::collections::HashSet;

use sdi_client::models::NodeKind;

use super::sheet::{Card, Role, Sheet};
use crate::board::geometry::{Area, area, pt};
use crate::board::scene::{Align, Dash, Ink, Layer, Link, Mark, Node, Owner, Scene, Tip, drum, words};
use crate::board::text::{Face, Letters, Ruler, face};
use crate::layout::{self, Pin, Spacing, Wire, layered};

const NAME: Face = face(Letters::Medium, 12.5);
const DETAIL: Face = face(Letters::Regular, 11.);
const TITLE: Face = face(Letters::Medium, 11.5);

const WIDTH: f32 = 196.;
/// What lies beside the node one looks into is not the subject.
const BESIDE: f32 = 172.;
const HEIGHT: f32 = 48.;
const PAD: f32 = 13.;

const SPACING: Spacing = Spacing {
    layer: 76.,
    node: 18.,
    lane: 60.,
    pin: 34.,
};

/// Around the parts of the node one looks into: the sides, and the top with its name.
const ROOM: f32 = 22.;
const ROOM_TOP: f32 = 42.;

fn pin(card: &Card) -> Pin {
    match (card.role, card.kind) {
        (Role::UsedBy, _) => Pin::First,
        (Role::Uses, _) => Pin::Last,
        // What the code stands on is at the end of the overview.
        (Role::Part, NodeKind::Datastore | NodeKind::ExternalApi) => Pin::Last,
        _ => Pin::Free,
    }
}

/// `fresh` are nodes that a scan added while one looked.
pub fn draw(
    sheet: &Sheet,
    title: Option<&str>,
    about: impl Fn(usize) -> String,
    fresh: &HashSet<usize>,
    ruler: &Ruler,
) -> Scene {
    let inside = sheet.focus.is_some();
    let nodes: Vec<layout::Node> = sheet
        .cards
        .iter()
        .map(|card| layout::Node {
            w: if matches!(card.role, Role::UsedBy | Role::Uses) {
                BESIDE
            } else {
                WIDTH
            },
            h: HEIGHT,
            pin: if inside && card.role == Role::Part {
                Pin::Free
            } else {
                pin(card)
            },
            lane: 0,
        })
        .collect();
    let wires: Vec<Wire> = sheet
        .lines
        .iter()
        .map(|line| Wire {
            from: line.from,
            to: line.to,
            ..Wire::default()
        })
        .collect();
    let laid = layered(&nodes, &wires, &SPACING);

    let mut scene = Scene::default();
    if let Some(title) = title.filter(|_| inside) {
        bands(&mut scene, sheet, &laid.areas, title, ruler);
    }
    for (ix, (line, route)) in sheet.lines.iter().zip(laid.routes).enumerate() {
        scene.links.push(Link {
            from: line.from,
            to: line.to,
        });
        let Some(bounds) = Area::around_points(&route.points) else {
            continue;
        };
        let wire = Mark::Wire {
            points: route.points,
            dash: if line.ended { Dash::Dashed } else { Dash::Solid },
            ink: Ink::Wire,
            tail: Tip::Plain,
            head: Tip::Arrow,
        };
        scene.put(Owner::Wire(ix), Layer::Wires, bounds.grow(4.), vec![wire]);
    }
    for (ix, (card, place)) in sheet.cards.iter().zip(laid.areas).enumerate() {
        let is_new = card.members.iter().any(|m| fresh.contains(m));
        let (marks, cut) = card_marks(card, place, is_new, ruler);
        scene.put(Owner::Node(ix), Layer::Nodes, place.grow(4.), marks);
        let about = card.node.map(&about).unwrap_or_default();
        let tip = [if cut { card.name.as_str() } else { "" }, about.as_str()];
        let tip: Vec<&str> = tip.into_iter().filter(|t| !t.is_empty()).collect();
        scene.nodes.push(Node {
            id: card.id.clone(),
            area: place,
            tip: (!tip.is_empty()).then(|| tip.join("\n").into()),
        });
    }
    scene
}

/// The area with the parts of the node one looks into, and the names of what is beside it.
fn bands(scene: &mut Scene, sheet: &Sheet, areas: &[Area], title: &str, ruler: &Ruler) {
    let of = |roles: &[Role]| {
        let cards = sheet
            .cards
            .iter()
            .zip(areas)
            .filter(|(card, _)| roles.contains(&card.role));
        Area::around(cards.map(|(_, place)| place))
    };
    let mut name = |text: String, x: f32, y: f32, room: f32| {
        let words = words(ruler.fit(&text, TITLE, room), pt(x, y), Align::Left, TITLE, Ink::Dim);
        scene.put(Owner::Ground, Layer::Labels, area(x, y - 8., room, 16.), vec![words]);
    };
    for (role, text) in [(Role::UsedBy, "Used by"), (Role::Uses, "Uses")] {
        if let Some(column) = of(&[role]) {
            name(text.to_owned(), column.x + 1., column.y - 18., column.w);
        }
    }
    let has_parts = sheet.cards.iter().any(|c| matches!(c.role, Role::Part | Role::Group));
    let Some(parts) = of(&[Role::Part, Role::Group, Role::Itself]).filter(|_| has_parts) else {
        return;
    };
    let room = area(
        parts.x - ROOM,
        parts.y - ROOM_TOP,
        parts.w + ROOM * 2.,
        parts.h + ROOM + ROOM_TOP,
    );
    name(format!("Inside {title}"), room.x + ROOM + 1., room.y + 21., parts.w);
    let line = Mark::Box {
        area: room,
        radius: 14.,
        fill: None,
        line: Some(Ink::Hairline),
    };
    scene.put(Owner::Ground, Layer::Ground, room, vec![line]);
}

/// The marks of a card, and whether its name had to be cut.
fn card_marks(card: &Card, a: Area, is_new: bool, ruler: &Ruler) -> (Vec<Mark>, bool) {
    let plain = |area: Area, radius: f32| Mark::Box {
        area,
        radius,
        fill: Some(Ink::Ground),
        line: Some(Ink::Edge),
    };
    let mut pad = PAD;
    let mut sink = 0.;
    let mut marks = match (card.role, card.kind) {
        // One more line under it: there are several.
        (Role::Group, _) => vec![plain(area(a.x + 5., a.y + 5., a.w - 10., a.h - 1.), 8.), plain(a, 9.)],
        (_, NodeKind::Datastore) => {
            sink = 3.;
            drum(a)
        }
        (_, NodeKind::ExternalApi) => {
            pad = 20.;
            vec![plain(a, a.h / 2.)]
        }
        _ => vec![plain(a, 9.)],
    };
    let (left, right) = (a.x + pad, a.right() - pad);
    let (upper, lower) = (a.y + 16.5 + sink, a.y + 32.5 + sink);
    let mut room = right - left;
    if is_new {
        marks.push(words("New", pt(right, upper), Align::Right, DETAIL, Ink::Accent));
        room -= ruler.width("New", DETAIL) + 8.;
    }
    let name = ruler.fit(&card.name, NAME, room);
    let cut = name != card.name;
    marks.push(words(name, pt(left, upper), Align::Left, NAME, Ink::Text));
    let mut room = right - left;
    if card.inside > 0 {
        let count = sdi_ui::words::number(card.inside as i64);
        // The name of a group says what it is full of.
        let count = if card.role == Role::Group {
            count
        } else {
            format!("{count} inside")
        };
        room -= ruler.width(&count, DETAIL) + 10.;
        marks.push(words(count, pt(right, lower), Align::Right, DETAIL, Ink::Dim));
    }
    let detail = ruler.fit(&card.detail, DETAIL, room);
    marks.push(words(detail, pt(left, lower), Align::Left, DETAIL, Ink::Dim));
    (marks, cut)
}

#[cfg(test)]
mod tests {
    use super::super::hierarchy::{Hierarchy, sample::shop};
    use super::super::sheet::{Scope, sheet};
    use super::*;

    fn scene(scope: &Scope) -> (Sheet, Scene) {
        let tree = Hierarchy::new(shop(), &HashSet::new());
        let sheet = sheet(&tree, scope, &HashSet::new());
        let scene = draw(&sheet, Some("api"), |_| String::new(), &HashSet::new(), &Ruler::even());
        (sheet, scene)
    }

    #[test]
    fn every_card_can_be_pressed_and_every_line_is_known() {
        let (sheet, scene) = scene(&Scope::Overview);
        assert_eq!(scene.nodes.len(), sheet.cards.len());
        assert_eq!(scene.links.len(), sheet.lines.len());
        let db = sheet.cards.iter().position(|c| c.name == "db").unwrap();
        let others = scene.nodes.iter().enumerate().filter(|(ix, _)| *ix != db);
        assert!(
            others
                .clone()
                .filter(|(_, n)| n.area.x < scene.nodes[db].area.x)
                .count()
                >= 2
        );
    }

    #[test]
    fn the_parts_lie_in_their_area_and_the_neighbours_beside_it() {
        let (sheet, scene) = scene(&Scope::Inside("api".into()));
        let room = scene
            .items
            .iter()
            .find(|i| i.layer == Layer::Ground)
            .map(|i| i.bounds)
            .unwrap();
        for (card, node) in sheet.cards.iter().zip(&scene.nodes) {
            let beside = matches!(card.role, Role::UsedBy | Role::Uses);
            assert_eq!(room.overlaps(&node.area), !beside, "{}", card.name);
        }
    }

    #[test]
    fn words_never_leave_their_card() {
        let ruler = Ruler::even();
        let card = Card {
            id: "x".into(),
            role: Role::Part,
            node: Some(0),
            kind: NodeKind::ExternalApi,
            name: "a-very-long-name-that-no-card-can-hold-in-one-line".into(),
            detail: "External API · something long that goes on and on".into(),
            inside: 1200,
            members: vec![0],
        };
        let place = area(0., 0., WIDTH, HEIGHT);
        let (marks, cut) = card_marks(&card, place, true, &ruler);
        assert!(cut);
        let mut spans: Vec<(f32, f32, f32)> = Vec::new();
        for mark in marks {
            if let Mark::Text {
                text, at, align, face, ..
            } = mark
            {
                let wide = ruler.width(&text, face);
                let from = if align == Align::Right { at.x - wide } else { at.x };
                assert!(from >= 0. && from + wide <= WIDTH);
                assert!(
                    !spans
                        .iter()
                        .any(|(y, a, b)| *y == at.y && *a < from + wide && from < *b)
                );
                spans.push((at.y, from, from + wide));
            }
        }
        assert_eq!(spans.len(), 4);
    }
}
