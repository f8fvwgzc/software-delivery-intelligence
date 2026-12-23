//! A thing in a flow: its name in one or two lines, and in small words what it is.

use super::{NAME, SMALL};
use crate::board::geometry::{Area, pt};
use crate::board::scene::{Align, Ink, Mark, Step, drum, hexagon, rule, words};
use crate::board::text::Ruler;
use crate::diagrams::chart::{Sort, Thing};

const NARROWEST: f32 = 140.;
/// A longer name is wrapped, and cut after two lines.
const TEXT_WIDEST: f32 = 188.;
const LINE: f32 = 16.;
const UNDER: f32 = 16.;
const PAD: f32 = 8.;

#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub w: f32,
    pub h: f32,
    lines: Vec<String>,
    under: String,
    /// From the sides to the words.
    left: f32,
    right: f32,
    /// A drum's lid takes room from the words.
    sink: f32,
    pub cut: bool,
}

fn sides(sort: Sort) -> (f32, f32) {
    match sort {
        // The head and shoulders stand before the name.
        Sort::Actor => (35., 20.),
        Sort::External => (20., 20.),
        Sort::Queue => (20., 20.),
        Sort::Choice => (26., 26.),
        Sort::Infra => (19., 19.),
        _ => (13., 13.),
    }
}

/// What the small words say: what the diagram says itself, else what it is.
fn under(thing: &Thing) -> &str {
    match thing.sort {
        _ if !thing.caption.is_empty() => &thing.caption,
        Sort::Part | Sort::Choice | Sort::Actor => "",
        sort => sort.label(),
    }
}

pub fn measured(thing: &Thing, ruler: &Ruler) -> Card {
    let lines = ruler.wrap(&thing.name, NAME, TEXT_WIDEST, 2);
    let under = ruler.fit(under(thing), SMALL, TEXT_WIDEST);
    let (left, right) = sides(thing.sort);
    let sink = if thing.sort == Sort::Store { 6. } else { 0. };
    let widest = lines
        .iter()
        .map(|line| ruler.width(line, NAME))
        .fold(ruler.width(&under, SMALL), f32::max);
    let w = (widest + left + right).ceil().max(NARROWEST);
    // A short name stands in the middle together with the figure.
    let spare = if thing.sort == Sort::Actor {
        (w - widest - left - right) / 2.
    } else {
        0.
    };
    let high = lines.len().max(1) as f32 * LINE + if under.is_empty() { 0. } else { UNDER };
    let whole: String = lines.join(" ");
    Card {
        w,
        h: (high + PAD * 2. + sink).max(36.),
        cut: whole.ends_with('…') && !thing.name.ends_with('…'),
        lines,
        under,
        left: left + spare,
        right,
        sink,
    }
}

/// A head over shoulders.
fn person(x: f32, y: f32) -> Vec<Mark> {
    const K: f32 = 0.5523;
    let (r, head) = (3.4, pt(x, y - 3.6));
    let k = r * K;
    let circle = vec![
        Step::Move(pt(head.x + r, head.y)),
        Step::Curve(
            pt(head.x + r, head.y + k),
            pt(head.x + k, head.y + r),
            pt(head.x, head.y + r),
        ),
        Step::Curve(
            pt(head.x - k, head.y + r),
            pt(head.x - r, head.y + k),
            pt(head.x - r, head.y),
        ),
        Step::Curve(
            pt(head.x - r, head.y - k),
            pt(head.x - k, head.y - r),
            pt(head.x, head.y - r),
        ),
        Step::Curve(
            pt(head.x + k, head.y - r),
            pt(head.x + r, head.y - k),
            pt(head.x + r, head.y),
        ),
        Step::Close,
    ];
    let shoulders = vec![
        Step::Move(pt(x - 6., y + 7.)),
        Step::Curve(pt(x - 6., y + 1.), pt(x + 6., y + 1.), pt(x + 6., y + 7.)),
    ];
    let line = |steps: Vec<Step>| Mark::Shape {
        steps,
        fill: None,
        line: Ink::Dim,
    };
    vec![line(circle), line(shoulders)]
}

pub fn marks(card: Card, sort: Sort, a: Area) -> Vec<Mark> {
    let plain = |radius: f32| Mark::Box {
        area: a,
        radius,
        fill: Some(Ink::Ground),
        line: Some(Ink::Edge),
    };
    let mut marks = match sort {
        Sort::Store => drum(a),
        Sort::External => vec![plain(a.h.min(48.) / 2.)],
        Sort::Actor => {
            let mut marks = vec![plain(a.h.min(48.) / 2.)];
            marks.extend(person(a.x + card.left - 15., a.center().y));
            marks
        }
        Sort::Queue => vec![hexagon(a, 10.)],
        Sort::Choice => vec![hexagon(a, 18.)],
        Sort::Infra => {
            let side = |x: f32| rule(pt(x, a.y), pt(x, a.bottom()), Ink::Edge);
            vec![plain(4.), side(a.x + 7.), side(a.right() - 7.)]
        }
        _ => vec![plain(9.)],
    };
    let under = if card.under.is_empty() { 0. } else { UNDER };
    let high = card.lines.len() as f32 * LINE + under;
    let mut y = a.y + card.sink + (a.h - card.sink - high) / 2. + LINE / 2.;
    // A person's name follows the figure; all others are in the middle of what the shape leaves.
    let (x, align) = if sort == Sort::Actor {
        (a.x + card.left, Align::Left)
    } else {
        ((a.x + card.left + a.right() - card.right) / 2., Align::Center)
    };
    for line in card.lines {
        marks.push(words(line, pt(x, y), align, NAME, Ink::Text));
        y += LINE;
    }
    if !card.under.is_empty() {
        marks.push(words(card.under, pt(x, y), align, SMALL, Ink::Dim));
    }
    marks
}
