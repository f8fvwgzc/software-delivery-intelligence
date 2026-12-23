//! Draws a chart. Every kind has a layout of its own; what a thing, a wire and a group look like is
//! the same in all, and the same as on the map.

mod card;
mod flow;
mod steps;
mod tables;

use super::chart::{Chart, Join, Thing, Way};
use crate::board::geometry::{Area, Pt, area, pt};
use crate::board::scene::{Align, Dash, Ink, Layer, Link, Mark, Node, Owner, Scene, Tip, words};
use crate::board::text::{Face, Letters, Ruler, face};
use crate::layout::Route;

const NAME: Face = face(Letters::Medium, 12.5);
const SMALL: Face = face(Letters::Regular, 11.);
const TITLE: Face = face(Letters::Medium, 11.5);

/// Words on a wire: longer ones are cut, the panel has them whole.
const LABEL_MOST: f32 = 190.;
const LABEL_HIGH: f32 = 18.;
const LABEL_PAD: f32 = 6.;

pub fn draw(chart: &Chart, ruler: &Ruler) -> Scene {
    let mut scene = Scene {
        links: chart.joins.iter().map(|j| Link { from: j.from, to: j.to }).collect(),
        ..Scene::default()
    };
    match chart.way {
        Way::Down => flow::down(chart, ruler, &mut scene),
        Way::Right => flow::right(chart, ruler, &mut scene),
        Way::Tables => tables::draw(chart, ruler, &mut scene),
        Way::Steps => steps::draw(chart, ruler, &mut scene),
    }
    scene
}

/// The words of a wire as they are shown, and the room they take.
fn label(join: &Join, ruler: &Ruler) -> Option<(String, f32)> {
    if join.label.is_empty() {
        return None;
    }
    let shown = ruler.fit(&join.label, SMALL, LABEL_MOST);
    let width = ruler.width(&shown, SMALL) + LABEL_PAD * 2.;
    Some((shown, width))
}

/// Words that interrupt the wire they lie on.
fn label_marks(shown: String, width: f32, middle: Pt) -> (Area, Vec<Mark>) {
    let place = area(middle.x - width / 2., middle.y - LABEL_HIGH / 2., width, LABEL_HIGH);
    let ground = Mark::Box {
        area: place,
        radius: 4.,
        fill: Some(Ink::Ground),
        line: None,
    };
    (
        place,
        vec![ground, words(shown, middle, Align::Center, SMALL, Ink::Dim)],
    )
}

struct Ends {
    tail: Tip,
    head: Tip,
}

fn wire(scene: &mut Scene, ix: usize, join: &Join, route: Route, ends: Ends, ruler: &Ruler) {
    let Some(bounds) = Area::around_points(&route.points) else {
        return;
    };
    let mark = Mark::Wire {
        points: route.points,
        dash: if join.dashed { Dash::Dashed } else { Dash::Solid },
        ink: Ink::Wire,
        tail: ends.tail,
        head: ends.head,
    };
    scene.put(Owner::Wire(ix), Layer::Wires, bounds.grow(6.), vec![mark]);
    if let (Some((shown, width)), Some(middle)) = (label(join, ruler), route.label) {
        let (place, marks) = label_marks(shown, width, middle);
        scene.put(Owner::Wire(ix), Layer::Labels, place, marks);
    }
}

/// The line around a group, with its name.
fn group(scene: &mut Scene, name: &str, room: Area, ruler: &Ruler) {
    let line = Mark::Box {
        area: room,
        radius: 14.,
        fill: None,
        line: Some(Ink::Hairline),
    };
    scene.put(Owner::Ground, Layer::Ground, room, vec![line]);
    let title = ruler.fit(name, TITLE, room.w - 36.);
    let at = pt(room.x + 18., room.y + 19.);
    // Wires that go into the group pass behind its name.
    let place = area(at.x - 4., at.y - 8., ruler.width(&title, TITLE) + 8., 16.);
    let ground = Mark::Box {
        area: place,
        radius: 4.,
        fill: Some(Ink::Ground),
        line: None,
    };
    let title = words(title, at, Align::Left, TITLE, Ink::Dim);
    scene.put(Owner::Ground, Layer::Labels, place, vec![ground, title]);
}

/// Something one can press. `cut` when its name is not whole in the drawing.
fn thing(scene: &mut Scene, ix: usize, thing: &Thing, place: Area, cut: bool, marks: Vec<Mark>) {
    scene.put(Owner::Node(ix), Layer::Nodes, place.grow(4.), marks);
    let said = [if cut { thing.name.as_str() } else { "" }, thing.about.as_str()];
    let said: Vec<&str> = said.into_iter().filter(|t| !t.is_empty()).collect();
    scene.nodes.push(Node {
        id: thing.id.clone().into(),
        area: place,
        tip: (!said.is_empty()).then(|| said.join("\n").into()),
    });
}

#[cfg(test)]
mod tests {
    use super::super::chart::{Group, Role, Sort};
    use super::*;

    pub fn thing(id: &str, sort: Sort, group: Option<usize>) -> Thing {
        Thing {
            id: id.into(),
            sort,
            name: format!("{id} with a rather long name that wraps"),
            group,
            ..Thing::default()
        }
    }

    pub fn join(from: usize, to: usize, label: &str) -> Join {
        Join {
            from,
            to,
            label: label.into(),
            ..Join::default()
        }
    }

    pub fn chart(way: Way) -> Chart {
        let group = |name: &str| Group {
            id: name.into(),
            name: name.into(),
        };
        Chart {
            way,
            things: vec![
                thing("user", Sort::Actor, None),
                thing("api", Sort::Service, Some(0)),
                thing("queue", Sort::Queue, Some(0)),
                thing("db", Sort::Store, Some(1)),
                thing("bank", Sort::External, None),
            ],
            groups: vec![group("Core"), group("Store")],
            joins: vec![
                join(0, 1, "POST /charges"),
                join(1, 2, ""),
                join(1, 3, "insert"),
                Join {
                    role: Role::Answer,
                    dashed: true,
                    ..join(3, 1, "id")
                },
                join(1, 4, "authorise"),
            ],
            proven: true,
        }
    }

    #[test]
    fn everything_can_be_pressed_and_stands_apart_in_every_layout() {
        for way in [Way::Down, Way::Right, Way::Tables, Way::Steps] {
            let chart = chart(way);
            let scene = draw(&chart, &Ruler::even());
            assert_eq!(scene.nodes.len(), chart.things.len(), "{way:?}");
            assert_eq!(scene.links.len(), chart.joins.len());
            for (ix, node) in scene.nodes.iter().enumerate() {
                assert_eq!(node.id.as_ref(), chart.things[ix].id);
                assert!(scene.bounds.contains(node.area.center()));
                let mut others = scene.nodes[ix + 1..].iter();
                assert!(!others.any(|o| o.area.overlaps(&node.area)), "{way:?} {}", node.id);
            }
        }
    }

    #[test]
    fn every_wire_is_drawn_with_its_words() {
        for way in [Way::Down, Way::Right, Way::Tables, Way::Steps] {
            let scene = draw(&chart(way), &Ruler::even());
            for ix in 0..5 {
                let of = |layer: Layer| {
                    scene
                        .items
                        .iter()
                        .any(|i| i.owner == Owner::Wire(ix) && i.layer == layer)
                };
                assert!(of(Layer::Wires), "{way:?} {ix}");
                assert_eq!(of(Layer::Labels), ix != 1, "{way:?} {ix}");
            }
        }
    }

    #[test]
    fn words_stay_in_their_thing() {
        let ruler = Ruler::even();
        for way in [Way::Down, Way::Right, Way::Tables, Way::Steps] {
            let scene = draw(&chart(way), &ruler);
            for item in &scene.items {
                let Owner::Node(ix) = item.owner else { continue };
                let room = scene.nodes[ix].area;
                for mark in &item.marks {
                    let Mark::Text {
                        text, at, align, face, ..
                    } = mark
                    else {
                        continue;
                    };
                    let wide = ruler.width(text, *face);
                    let from = match align {
                        Align::Left => at.x,
                        Align::Center => at.x - wide / 2.,
                        Align::Right => at.x - wide,
                    };
                    assert!(from >= room.x && from + wide <= room.right(), "{way:?} {text}");
                    assert!(at.y > room.y && at.y < room.bottom(), "{way:?} {text}");
                }
            }
        }
    }

    #[test]
    fn an_empty_chart_is_an_empty_scene() {
        for way in [Way::Down, Way::Right, Way::Tables, Way::Steps] {
            let chart = Chart {
                way,
                ..Chart::default()
            };
            assert!(draw(&chart, &Ruler::even()).is_empty());
        }
    }
}
