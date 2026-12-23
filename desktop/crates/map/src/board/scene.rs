//! A drawing as a list of marks. The window paints it and the SVG export writes it, so both show the
//! same thing, and a layout never talks to either.

use gpui::SharedString;

use super::geometry::{Area, Pt, area, pt};
use super::text::Face;

/// Colours by what they mean; the palette of the moment says what they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ink {
    /// What the drawing lies on.
    Ground,
    Text,
    Dim,
    /// The line around a node.
    Edge,
    /// The line around an area, lines inside a node.
    Hairline,
    Wire,
    Accent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

impl Dash {
    /// Lengths of line and gap.
    pub fn lengths(self) -> Option<[f32; 2]> {
        match self {
            Self::Solid => None,
            Self::Dashed => Some([5., 4.]),
            Self::Dotted => Some([1.5, 3.5]),
        }
    }
}

/// What a wire ends in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tip {
    #[default]
    Plain,
    Arrow,
    /// Two strokes: an answer.
    Open,
    /// A crow's foot: many of these.
    Many,
    /// A bar: exactly one.
    One,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// A step of an outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    Move(Pt),
    Line(Pt),
    /// Two controls and the end.
    Curve(Pt, Pt, Pt),
    Close,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    Box {
        area: Area,
        radius: f32,
        fill: Option<Ink>,
        line: Option<Ink>,
    },
    Shape {
        steps: Vec<Step>,
        fill: Option<Ink>,
        line: Ink,
    },
    /// Runs along the axes; bends are rounded.
    Wire {
        points: Vec<Pt>,
        dash: Dash,
        ink: Ink,
        tail: Tip,
        head: Tip,
    },
    /// One line of words around the height `at.y`.
    Text {
        text: SharedString,
        at: Pt,
        align: Align,
        face: Face,
        ink: Ink,
    },
}

/// What is painted over what.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Ground,
    Wires,
    Nodes,
    Labels,
}

pub const LAYERS: [Layer; 4] = [Layer::Ground, Layer::Wires, Layer::Nodes, Layer::Labels];

/// What a group of marks belongs to: selecting a node lights what belongs to it and its neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Ground,
    Node(usize),
    Wire(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub owner: Owner,
    pub layer: Layer,
    /// Everything it draws is inside: what is out of view is skipped by this.
    pub bounds: Area,
    pub marks: Vec<Mark>,
}

/// Something that can be pressed.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Stays the same when the drawing is laid out again.
    pub id: SharedString,
    pub area: Area,
    /// Said when the pointer rests on it: what was cut, what it is.
    pub tip: Option<SharedString>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Link {
    pub from: usize,
    pub to: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scene {
    pub items: Vec<Item>,
    pub nodes: Vec<Node>,
    /// The two nodes of every wire.
    pub links: Vec<Link>,
    pub bounds: Area,
}

impl Scene {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn put(&mut self, owner: Owner, layer: Layer, bounds: Area, marks: Vec<Mark>) {
        self.bounds = if self.items.is_empty() {
            bounds
        } else {
            self.bounds.union(&bounds)
        };
        self.items.push(Item {
            owner,
            layer,
            bounds,
            marks,
        });
    }

    pub fn node_at(&self, at: Pt) -> Option<usize> {
        self.nodes.iter().rposition(|node| node.area.contains(at))
    }

    /// Whether `other` is joined to `node`, or is it.
    pub fn near(&self, node: usize) -> Vec<bool> {
        let mut near = vec![false; self.nodes.len()];
        let mut light = |ix: usize| {
            if let Some(spot) = near.get_mut(ix) {
                *spot = true;
            }
        };
        light(node);
        for link in &self.links {
            if link.from == node {
                light(link.to);
            }
            if link.to == node {
                light(link.from);
            }
        }
        near
    }
}

/// Words in a drawing.
pub fn words(text: impl Into<SharedString>, at: Pt, align: Align, face: Face, ink: Ink) -> Mark {
    Mark::Text {
        text: text.into(),
        at,
        align,
        face,
        ink,
    }
}

/// How far a quarter circle's controls are from its ends.
const ROUND: f32 = 0.5523;

/// A store: a drum whose top one looks into.
pub fn drum(a: Area) -> Vec<Mark> {
    let ry = (a.h / 6.).min(6.);
    let (cx, rx) = (a.center().x, a.w / 2.);
    let (kx, ky) = (rx * ROUND, ry * ROUND);
    let half = |y: f32, from: f32, bulge: f32| {
        // Half an ellipse from one side to the other through `y + bulge * ry`.
        let to = -from;
        [
            Step::Curve(
                pt(cx + from * rx, y + bulge * ky),
                pt(cx + from * kx, y + bulge * ry),
                pt(cx, y + bulge * ry),
            ),
            Step::Curve(
                pt(cx + to * kx, y + bulge * ry),
                pt(cx + to * rx, y + bulge * ky),
                pt(cx + to * rx, y),
            ),
        ]
    };
    let (top, bottom) = (a.y + ry, a.bottom() - ry);
    let mut body = vec![Step::Move(pt(a.x, top))];
    body.extend(half(top, -1., -1.));
    body.push(Step::Line(pt(a.right(), bottom)));
    body.extend(half(bottom, 1., 1.));
    body.push(Step::Close);
    let mut lid = vec![Step::Move(pt(a.x, top))];
    lid.extend(half(top, -1., 1.));
    vec![
        Mark::Shape {
            steps: body,
            fill: Some(Ink::Ground),
            line: Ink::Edge,
        },
        Mark::Shape {
            steps: lid,
            fill: None,
            line: Ink::Edge,
        },
    ]
}

/// A box whose ends are pointed: a queue.
pub fn hexagon(a: Area, indent: f32) -> Mark {
    let middle = a.center().y;
    Mark::Shape {
        steps: vec![
            Step::Move(pt(a.x + indent, a.y)),
            Step::Line(pt(a.right() - indent, a.y)),
            Step::Line(pt(a.right(), middle)),
            Step::Line(pt(a.right() - indent, a.bottom())),
            Step::Line(pt(a.x + indent, a.bottom())),
            Step::Line(pt(a.x, middle)),
            Step::Close,
        ],
        fill: Some(Ink::Ground),
        line: Ink::Edge,
    }
}

/// A line inside a node.
pub fn rule(from: Pt, to: Pt, ink: Ink) -> Mark {
    let (w, h) = ((to.x - from.x).max(0.), (to.y - from.y).max(0.));
    Mark::Box {
        area: area(from.x, from.y, w, h),
        radius: 0.,
        fill: None,
        line: Some(ink),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene() -> Scene {
        let node = |id: &'static str, x: f32| Node {
            id: id.into(),
            area: area(x, 0., 10., 10.),
            tip: None,
        };
        Scene {
            nodes: vec![node("a", 0.), node("b", 20.), node("c", 40.)],
            links: vec![Link { from: 0, to: 1 }],
            ..Scene::default()
        }
    }

    #[test]
    fn a_node_is_found_where_it_is() {
        let scene = scene();
        assert_eq!(scene.node_at(pt(25., 5.)), Some(1));
        assert_eq!(scene.node_at(pt(15., 5.)), None);
    }

    #[test]
    fn neighbours_are_what_a_wire_joins() {
        assert_eq!(scene().near(1), vec![true, true, false]);
        assert_eq!(scene().near(2), vec![false, false, true]);
    }

    #[test]
    fn the_bounds_hold_everything_put_in() {
        let mut scene = Scene::default();
        scene.put(Owner::Ground, Layer::Ground, area(5., 5., 10., 10.), Vec::new());
        scene.put(Owner::Ground, Layer::Ground, area(-5., 0., 2., 2.), Vec::new());
        assert_eq!(scene.bounds, area(-5., 0., 20., 15.));
    }

    #[test]
    fn a_drum_stays_in_its_area() {
        let a = area(0., 0., 100., 48.);
        for mark in drum(a) {
            let Mark::Shape { steps, .. } = mark else { continue };
            for step in steps {
                let ends = match step {
                    Step::Move(p) | Step::Line(p) => vec![p],
                    Step::Curve(a, b, c) => vec![a, b, c],
                    Step::Close => vec![],
                };
                assert!(ends.iter().all(|p| a.grow(0.01).contains(*p)), "{ends:?}");
            }
        }
    }
}
