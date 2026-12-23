//! Who tells whom what: the ones who talk beside each other, a line down from each, and one message
//! under the other.

use super::{NAME, SMALL, label_marks, thing};
use crate::board::geometry::{Area, area, pt};
use crate::board::scene::{Align, Dash, Ink, Layer, Mark, Owner, Scene, Tip, words};
use crate::board::text::Ruler;
use crate::diagrams::chart::{Chart, Join, Role, Sort, Thing};

const WIDTH: f32 = 156.;
const HEIGHT: f32 = 46.;
const PAD: f32 = 12.;
const GAP: f32 = 28.;
/// Between two messages; the words of one stand over its line.
const STEP: f32 = 40.;
const NOTE: f32 = 34.;
const TOP: f32 = 18.;
const BOTTOM: f32 = 22.;
/// Longer words do not push the lifelines further apart.
const SPAN_MOST: f32 = 330.;
/// A message to oneself loops out to the right.
const LOOP: f32 = 30.;
const LOOP_HIGH: f32 = 16.;
/// The bar on a lifeline from a question to its answer.
const BAR: f32 = 7.;

/// How much room from one lifeline to another the words of a message need.
fn needed(join: &Join, ruler: &Ruler) -> f32 {
    let around = if join.from == join.to { LOOP + 12. } else { BAR + 26. };
    (ruler.width(&join.label, SMALL) + around).min(SPAN_MOST)
}

/// The lifelines: as near to each other as names and words allow.
fn lifelines(count: usize, joins: &[Join], ruler: &Ruler) -> Vec<f32> {
    let mut gaps = vec![WIDTH + GAP; count.saturating_sub(1)];
    let mut spans: Vec<(usize, usize, f32)> = joins
        .iter()
        .map(|join| {
            let (a, b) = (join.from.min(join.to), join.from.max(join.to));
            (a, if a == b { b + 1 } else { b }, needed(join, ruler))
        })
        // The words of the last one to itself run out into the open.
        .filter(|(_, b, _)| *b < count)
        .collect();
    // Near ones first: what they need, those that reach over them can use.
    spans.sort_by_key(|(a, b, _)| b - a);
    for (a, b, needed) in spans {
        let there: f32 = gaps[a..b].iter().sum();
        let more = (needed - there).max(0.) / (b - a) as f32;
        gaps[a..b].iter_mut().for_each(|gap| *gap += more);
    }
    let mut x = WIDTH / 2.;
    let mut lines = Vec::with_capacity(count);
    for ix in 0..count {
        lines.push(x);
        x += gaps.get(ix).copied().unwrap_or_default();
    }
    lines
}

/// Which answer belongs to which question: the first one back that no earlier question has.
fn answered(joins: &[Join]) -> Vec<(usize, usize)> {
    let mut taken = vec![false; joins.len()];
    let mut pairs = Vec::new();
    for (ix, call) in joins.iter().enumerate() {
        if matches!(call.role, Role::Answer | Role::Note) || call.from == call.to {
            continue;
        }
        let back = |(at, join): &(usize, &Join)| {
            !taken[*at] && join.role == Role::Answer && join.from == call.to && join.to == call.from
        };
        if let Some((at, _)) = joins.iter().enumerate().skip(ix + 1).find(back) {
            taken[at] = true;
            pairs.push((ix, at));
        }
    }
    pairs
}

pub fn draw(chart: &Chart, ruler: &Ruler, scene: &mut Scene) {
    if chart.things.is_empty() {
        return;
    }
    let lines = lifelines(chart.things.len(), &chart.joins, ruler);
    let mut y = HEIGHT + TOP;
    let rows: Vec<f32> = chart
        .joins
        .iter()
        .map(|join| {
            let high = if join.role == Role::Note { NOTE } else { STEP };
            y += high;
            y - high / 2. + if join.role == Role::Note { 0. } else { 6. }
        })
        .collect();
    let end = y + BOTTOM;
    for (ix, (of, x)) in chart.things.iter().zip(&lines).enumerate() {
        let down = Mark::Wire {
            points: vec![pt(*x, HEIGHT), pt(*x, end)],
            dash: Dash::Dotted,
            ink: Ink::Edge,
            tail: Tip::Plain,
            head: Tip::Plain,
        };
        scene.put(
            Owner::Ground,
            Layer::Ground,
            area(x - 1., HEIGHT, 2., end - HEIGHT),
            vec![down],
        );
        let place = area(x - WIDTH / 2., 0., WIDTH, HEIGHT);
        let (marks, cut) = head(of, place, ruler);
        thing(scene, ix, of, place, cut, marks);
    }
    for (question, answer) in answered(&chart.joins) {
        let who = chart.joins[question].to;
        let bar = area(
            lines[who] - BAR / 2.,
            rows[question],
            BAR,
            rows[answer] - rows[question],
        );
        let mark = Mark::Box {
            area: bar,
            radius: 2.,
            fill: Some(Ink::Ground),
            line: Some(Ink::Edge),
        };
        scene.put(Owner::Node(who), Layer::Nodes, bar, vec![mark]);
    }
    for (ix, (join, y)) in chart.joins.iter().zip(&rows).enumerate() {
        let (from, to) = (lines[join.from], lines[join.to]);
        if join.role == Role::Note {
            note(scene, join, from, to, *y, ruler);
        } else {
            message(scene, ix, join, (from, to), *y, ruler);
        }
    }
}

fn head(of: &Thing, a: Area, ruler: &Ruler) -> (Vec<Mark>, bool) {
    let round = matches!(of.sort, Sort::Actor | Sort::External);
    let pad = if round { 18. } else { PAD };
    let room = a.w - pad * 2.;
    let mut marks = vec![Mark::Box {
        area: a,
        radius: if round { a.h / 2. } else { 9. },
        fill: Some(Ink::Ground),
        line: Some(Ink::Edge),
    }];
    let x = a.center().x;
    let under = ruler.fit(&of.caption, SMALL, room);
    // Without small words a long name has two lines.
    let lines = ruler.wrap(&of.name, NAME, room, if under.is_empty() { 2 } else { 1 });
    let cut = lines.last().is_some_and(|line| line.ends_with('…'));
    let count = lines.len() + usize::from(!under.is_empty());
    let mut y = a.center().y - (count as f32 - 1.) * 8.;
    for line in lines {
        marks.push(words(line, pt(x, y), Align::Center, NAME, Ink::Text));
        y += 16.;
    }
    if !under.is_empty() {
        marks.push(words(under, pt(x, y), Align::Center, SMALL, Ink::Dim));
    }
    (marks, cut)
}

fn message(scene: &mut Scene, ix: usize, join: &Join, (from, to): (f32, f32), y: f32, ruler: &Ruler) {
    let answer = join.role == Role::Answer;
    let itself = join.from == join.to;
    let points = if itself {
        let (near, far) = (from + BAR / 2., from + LOOP);
        let (top, bottom) = (y - LOOP_HIGH / 2., y + LOOP_HIGH / 2.);
        vec![pt(near, top), pt(far, top), pt(far, bottom), pt(near, bottom)]
    } else {
        // The bars are half as wide on either side of the lines.
        let side = BAR / 2. * (to - from).signum();
        vec![pt(from + side, y), pt(to - side, y)]
    };
    let bounds = Area::around_points(&points).unwrap_or_default();
    let mark = Mark::Wire {
        points,
        dash: if join.dashed { Dash::Dashed } else { Dash::Solid },
        ink: Ink::Wire,
        tail: Tip::Plain,
        head: if answer { Tip::Open } else { Tip::Arrow },
    };
    scene.put(Owner::Wire(ix), Layer::Wires, bounds.grow(6.), vec![mark]);
    if join.label.is_empty() {
        return;
    }
    let room = if itself {
        SPAN_MOST
    } else {
        (to - from).abs() - BAR - 14.
    };
    let shown = ruler.fit(&join.label, SMALL, room);
    let width = ruler.width(&shown, SMALL) + 4.;
    let middle = if itself {
        pt(from + LOOP + 6. + width / 2., y)
    } else {
        pt((from + to) / 2., y - 11.)
    };
    let (place, marks) = label_marks(shown, width, middle);
    scene.put(Owner::Wire(ix), Layer::Labels, place, marks);
}

/// Words that belong to no message: a band from the first lifeline they are about to the last.
fn note(scene: &mut Scene, join: &Join, from: f32, to: f32, y: f32, ruler: &Ruler) {
    let room = area(from - WIDTH / 2., y - 11., to - from + WIDTH, 22.);
    let shown = ruler.fit(&join.label, SMALL, room.w - 20.);
    let band = Mark::Box {
        area: room,
        radius: 6.,
        fill: Some(Ink::Ground),
        line: Some(Ink::Hairline),
    };
    let text = words(shown, room.center(), Align::Center, SMALL, Ink::Dim);
    scene.put(Owner::Ground, Layer::Labels, room, vec![band, text]);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{chart, join};
    use super::*;
    use crate::diagrams::chart::Way;

    #[test]
    fn long_words_push_the_lifelines_apart() {
        let ruler = Ruler::even();
        let near = lifelines(3, &[join(0, 1, "ok")], &ruler);
        assert_eq!(near[1] - near[0], WIDTH + GAP);
        let long = "a message with rather many words in it, more than usual";
        let far = lifelines(3, &[join(1, 0, long)], &ruler);
        assert!(far[1] - far[0] > ruler.width(long, SMALL).min(SPAN_MOST - 40.));
        assert_eq!(far[2] - far[1], WIDTH + GAP);
    }

    #[test]
    fn a_question_is_joined_with_its_own_answer() {
        let answer = |from, to| Join {
            role: Role::Answer,
            ..join(from, to, "")
        };
        let joins = [
            join(0, 1, ""),
            join(1, 2, ""),
            answer(2, 1),
            join(1, 2, ""),
            answer(2, 1),
            answer(1, 0),
        ];
        assert_eq!(answered(&joins), [(0, 5), (1, 2), (3, 4)]);
    }

    #[test]
    fn messages_go_down_in_their_order() {
        let scene = {
            let mut scene = Scene::default();
            draw(&chart(Way::Steps), &Ruler::even(), &mut scene);
            scene
        };
        let mut last = HEIGHT;
        for ix in 0..5 {
            let wire = scene
                .items
                .iter()
                .find(|i| i.owner == Owner::Wire(ix) && i.layer == Layer::Wires)
                .unwrap();
            assert!(wire.bounds.center().y > last);
            last = wire.bounds.center().y;
        }
    }
}
