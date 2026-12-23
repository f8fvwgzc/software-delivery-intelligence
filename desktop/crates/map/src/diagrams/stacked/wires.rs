//! The wires of a top-down diagram. Each leaves its thing at the bottom or the top, runs along the
//! channel between two rows, goes down a corridor when rows are in its way, and never cuts through a
//! thing. Wires in the same place lie beside each other.

use crate::board::geometry::{Area, Pt, area, pt, simplify};
use crate::layout::Route;

use super::bands::{Link, PAD_TOP, Row};
use super::corridors::{Channel, Corridor, Run, channels, through};

/// How near to a corner of its thing a wire may leave.
const INSET: f32 = 12.;
const LABEL: f32 = 18.;
/// Words that would lie on something else are moved by this until they do not.
const NUDGE: f32 = 13.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// Where a run is: which channel or corridor, and its number in there.
type Place = (usize, usize);

#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// From side to side, between neighbours.
    Across,
    /// Along one channel.
    Along(Place),
    /// Along a channel, down a corridor, and along another channel.
    Down(Place, Place, Place),
}

struct Plan {
    link: usize,
    way: Way,
}

/// A wire's end at a thing: wires at one side are spread by where they come from.
struct Port {
    link: usize,
    /// Whether it is the beginning of the wire.
    begins: bool,
    node: usize,
    side: Side,
    towards: f32,
}

#[derive(Default)]
struct Planner {
    channels: Vec<Channel>,
    corridors: Vec<Corridor>,
    ports: Vec<Port>,
    plans: Vec<Plan>,
}

impl Planner {
    fn along(&mut self, channel: usize, from: f32, to: f32) -> Place {
        let runs = &mut self.channels[channel].runs;
        runs.push(Run::new(from, to));
        (channel, runs.len() - 1)
    }

    fn port(&mut self, link: usize, begins: bool, node: usize, side: Side, towards: f32) {
        self.ports.push(Port {
            link,
            begins,
            node,
            side,
            towards,
        });
    }

    /// Decides which way a wire takes, before anybody knows how many others take it too.
    fn plan(&mut self, link: usize, wire: &Link, areas: &[Area], rows: &[Row]) -> Option<()> {
        let row_of = |node: usize| rows.iter().position(|row| row.nodes.contains(&node));
        let (from, to) = (areas.get(wire.from)?.center(), areas.get(wire.to)?.center());
        let (from_row, to_row) = (row_of(wire.from)?, row_of(wire.to)?);
        let way = if from_row == to_row {
            let between = |ix: &&usize| {
                let x = areas[**ix].center().x;
                x > from.x.min(to.x) && x < from.x.max(to.x)
            };
            if rows[from_row].nodes.iter().find(between).is_none() {
                let (out, into) = if to.x > from.x {
                    (Side::Right, Side::Left)
                } else {
                    (Side::Left, Side::Right)
                };
                self.port(link, true, wire.from, out, to.y);
                self.port(link, false, wire.to, into, from.y);
                Way::Across
            } else {
                self.port(link, true, wire.from, Side::Bottom, to.x);
                self.port(link, false, wire.to, Side::Bottom, from.x);
                Way::Along(self.along(from_row + 1, from.x, to.x))
            }
        } else {
            let down = to_row > from_row;
            let (out, into) = if down {
                (Side::Bottom, Side::Top)
            } else {
                (Side::Top, Side::Bottom)
            };
            let (first, last) = if down {
                (from_row + 1, to_row)
            } else {
                (from_row, to_row + 1)
            };
            self.port(link, true, wire.from, out, to.x);
            self.port(link, false, wire.to, into, from.x);
            if first == last {
                Way::Along(self.along(first, from.x, to.x))
            } else {
                let passed = &rows[from_row.min(to_row) + 1..from_row.max(to_row)];
                let corridor = through(passed, areas, (from.x + to.x) / 2., &mut self.corridors);
                let x = self.corridors[corridor].x;
                let run = Run::new(self.channels[first].middle, self.channels[last].middle);
                self.corridors[corridor].runs.push(run);
                let through = (corridor, self.corridors[corridor].runs.len() - 1);
                Way::Down(self.along(first, from.x, x), through, self.along(last, x, to.x))
            }
        };
        self.plans.push(Plan { link, way });
        Some(())
    }

    /// The two ends of every wire.
    fn ends(&mut self, count: usize, areas: &[Area]) -> Vec<(Pt, Pt)> {
        let mut ends = vec![(Pt::default(), Pt::default()); count];
        self.ports.sort_by(|a, b| a.towards.total_cmp(&b.towards));
        for (node, a) in areas.iter().enumerate() {
            for side in [Side::Top, Side::Bottom, Side::Left, Side::Right] {
                let ports: Vec<&Port> = self.ports.iter().filter(|p| p.node == node && p.side == side).collect();
                let level = matches!(side, Side::Top | Side::Bottom);
                let room = (if level { a.w } else { a.h }) - INSET * 2.;
                for (ix, port) in ports.iter().enumerate() {
                    let along = INSET + room * (ix + 1) as f32 / (ports.len() + 1) as f32;
                    let at = match side {
                        Side::Top => pt(a.x + along, a.y),
                        Side::Bottom => pt(a.x + along, a.bottom()),
                        Side::Left => pt(a.x, a.y + along),
                        Side::Right => pt(a.right(), a.y + along),
                    };
                    let end = &mut ends[port.link];
                    *(if port.begins { &mut end.0 } else { &mut end.1 }) = at;
                }
            }
        }
        ends
    }
}

/// Moves words up and down until they lie on nothing else; where they are when there is no room.
fn free_place(at: Pt, width: f32, taken: &[Area]) -> Area {
    let place = |step: f32| area(at.x - width / 2., at.y - LABEL / 2. + step * NUDGE, width, LABEL);
    let steps = [0., -1., 1., -2., 2., -3., 3.];
    let free = steps
        .into_iter()
        .map(place)
        .find(|p| !taken.iter().any(|t| t.overlaps(p)));
    free.unwrap_or_else(|| place(0.))
}

/// `groups` have their names at the top, where no words of a wire may lie.
pub fn route(links: &[Link], areas: &[Area], rows: &[Row], groups: &[Option<Area>]) -> Vec<Route> {
    let mut planner = Planner {
        channels: channels(rows),
        ..Planner::default()
    };
    for (ix, link) in links.iter().enumerate().filter(|(_, link)| link.from != link.to) {
        // One whose end is in no row is left out.
        let _ = planner.plan(ix, link, areas, rows);
    }
    planner.channels.iter_mut().for_each(Channel::settle);
    planner.corridors.iter_mut().for_each(Corridor::settle);
    let ends = planner.ends(links.len(), areas);
    let names = groups.iter().flatten().map(|g| area(g.x, g.y, g.w, PAD_TOP));
    let mut taken: Vec<Area> = areas.iter().copied().chain(names).collect();
    let mut routes = vec![Route::default(); links.len()];
    for plan in &planner.plans {
        let link = &links[plan.link];
        let (start, end) = ends[plan.link];
        let in_channel = |(channel, run): Place| planner.channels[channel].runs[run].at;
        let (between, label): (Vec<Pt>, Pt) = match plan.way {
            Way::Across => {
                let x = (start.x + end.x) / 2.;
                (vec![pt(x, start.y), pt(x, end.y)], pt(x, (start.y + end.y) / 2.))
            }
            Way::Along(run) => {
                let y = in_channel(run);
                (vec![pt(start.x, y), pt(end.x, y)], pt((start.x + end.x) / 2., y))
            }
            Way::Down(first, (corridor, run), last) => {
                let (above, below) = (in_channel(first), in_channel(last));
                let x = planner.corridors[corridor].runs[run].at;
                let longer = if (start.x - x).abs() >= (end.x - x).abs() {
                    pt((start.x + x) / 2., above)
                } else {
                    pt((end.x + x) / 2., below)
                };
                (
                    vec![pt(start.x, above), pt(x, above), pt(x, below), pt(end.x, below)],
                    longer,
                )
            }
        };
        let points: Vec<Pt> = [start].into_iter().chain(between).chain([end]).collect();
        let label = link.label.map(|width| {
            let place = free_place(label, width, &taken);
            taken.push(place);
            place.center()
        });
        routes[plan.link] = Route {
            points: simplify(&points),
            label,
        };
    }
    routes
}

#[cfg(test)]
mod tests {
    use super::super::bands::{Member, bands};
    use super::*;

    fn link(from: usize, to: usize) -> Link {
        Link {
            from,
            to,
            label: Some(60.),
        }
    }

    /// Three groups with four, one and four things.
    fn laid(links: &[Link]) -> (Vec<Area>, Vec<Route>) {
        let groups = [0, 0, 0, 0, 1, 2, 2, 2, 2];
        let members: Vec<Member> = groups
            .iter()
            .map(|g| Member {
                w: 160.,
                h: 48.,
                group: Some(*g),
                ..Member::default()
            })
            .collect();
        let names = ["entry", "core", "store"].map(str::to_owned);
        let bands = bands(&members, &names, links);
        let routes = route(links, &bands.areas, &bands.rows, &bands.groups);
        (bands.areas, routes)
    }

    #[test]
    fn wires_run_along_the_axes_and_through_nothing() {
        let links = [
            link(0, 4),
            link(1, 4),
            link(4, 5),
            link(0, 8),
            link(3, 6),
            link(0, 3),
            link(7, 1),
            link(1, 2),
        ];
        let (areas, routes) = laid(&links);
        for (link, route) in links.iter().zip(&routes) {
            assert!(route.points.len() >= 2, "{link:?}");
            for pair in route.points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(a.x == b.x || a.y == b.y, "{link:?} {pair:?}");
                let run = area(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs());
                for (ix, node) in areas.iter().enumerate() {
                    let inside = node.grow(-1.);
                    assert!(!run.grow(0.1).overlaps(&inside), "{link:?} cuts {ix}: {pair:?}");
                }
            }
        }
    }

    #[test]
    fn words_lie_on_no_thing_and_not_on_each_other() {
        let links = [link(0, 4), link(1, 4), link(2, 4), link(4, 5), link(4, 6)];
        let (areas, routes) = laid(&links);
        let words: Vec<Area> = routes
            .iter()
            .filter_map(|r| r.label)
            .map(|c| area(c.x - 30., c.y - 9., 60., 18.))
            .collect();
        assert_eq!(words.len(), links.len());
        for (ix, a) in words.iter().enumerate() {
            assert!(!areas.iter().any(|node| node.overlaps(a)));
            assert!(!words[ix + 1..].iter().any(|b| b.overlaps(a)));
        }
    }

    #[test]
    fn a_thing_under_another_is_joined_by_a_straight_wire() {
        let areas = [area(0., 0., 100., 40.), area(0., 100., 100., 40.)];
        let row = |node: usize, y: f32| Row {
            nodes: vec![node],
            y,
            h: 40.,
        };
        let routes = route(&[link(0, 1)], &areas, &[row(0, 0.), row(1, 100.)], &[]);
        assert_eq!(routes[0].points, [pt(50., 40.), pt(50., 100.)]);
    }

    #[test]
    fn a_wire_to_itself_is_left_out() {
        let (_, routes) = laid(&[link(0, 0)]);
        assert_eq!(routes, [Route::default()]);
    }
}
