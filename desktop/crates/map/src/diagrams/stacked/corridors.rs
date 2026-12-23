//! The free space between rows, cut into lanes: wires that run beside each other take one each.

use crate::board::geometry::Area;

use super::bands::Row;

pub const LANE: f32 = 12.;
/// Wires that pass a row outside of it keep this far from it.
const OUTSIDE: f32 = 26.;

/// A stretch of a wire along a channel or a corridor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Run {
    pub from: f32,
    pub to: f32,
    /// Where it lies across: set once every run is known.
    pub at: f32,
}

impl Run {
    pub fn new(from: f32, to: f32) -> Self {
        Self {
            from: from.min(to),
            to: from.max(to),
            at: 0.,
        }
    }

    fn beside(&self, other: &Run) -> bool {
        self.from < other.to && other.from < self.to
    }
}

/// The lowest lane for each run that no run beside it has; and how many lanes there are.
fn lanes(runs: &[Run]) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = (0..runs.len()).collect();
    order.sort_by(|a, b| runs[*a].from.total_cmp(&runs[*b].from));
    let mut lanes: Vec<Option<usize>> = vec![None; runs.len()];
    let mut count = 0;
    for ix in order {
        let taken = |lane: usize| {
            let mut others = lanes.iter().enumerate().filter(|(_, l)| **l == Some(lane));
            others.any(|(other, _)| runs[ix].beside(&runs[other]))
        };
        let lane = (0..).find(|lane| !taken(*lane)).unwrap_or_default();
        lanes[ix] = Some(lane);
        count = count.max(lane + 1);
    }
    (lanes.into_iter().map(Option::unwrap_or_default).collect(), count)
}

/// Between two rows, over the first, or under the last.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub middle: f32,
    /// How much of it wires may use.
    span: f32,
    pub runs: Vec<Run>,
}

impl Channel {
    /// Lays the runs beside each other around the middle.
    pub fn settle(&mut self) {
        let (lanes, count) = lanes(&self.runs);
        let last = count.saturating_sub(1) as f32;
        let gap = if last > 0. { LANE.min(self.span / last) } else { 0. };
        for (run, lane) in self.runs.iter_mut().zip(lanes) {
            run.at = self.middle + (lane as f32 - last / 2.) * gap;
        }
    }
}

/// How much a channel keeps free beside its rows.
const INSET: f32 = 14.;
/// Over the first row and under the last there is as much room as one likes.
const OPEN: f32 = 34.;

pub fn channels(rows: &[Row]) -> Vec<Channel> {
    let middle = |ix: usize| match (ix.checked_sub(1).and_then(|above| rows.get(above)), rows.get(ix)) {
        (Some(above), Some(below)) => {
            let (from, to) = (above.y + above.h, below.y);
            ((from + to) / 2., (to - from - INSET * 2.).max(LANE))
        }
        (None, Some(below)) => (below.y - OPEN, OPEN),
        (Some(above), None) => (above.y + above.h + OPEN, OPEN),
        (None, None) => (0., 0.),
    };
    (0..=rows.len())
        .map(|ix| {
            let (middle, span) = middle(ix);
            Channel {
                middle,
                span,
                runs: Vec::new(),
            }
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    /// Between two things of every row it passes.
    Between,
    Left,
    Right,
}

/// A way down through rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Corridor {
    side: Side,
    pub x: f32,
    pub runs: Vec<Run>,
}

impl Corridor {
    pub fn settle(&mut self) {
        let (lanes, count) = lanes(&self.runs);
        for (run, lane) in self.runs.iter_mut().zip(lanes) {
            let lane = lane as f32;
            run.at = match self.side {
                Side::Between => self.x + (lane - count.saturating_sub(1) as f32 / 2.) * LANE,
                Side::Left => self.x - OUTSIDE - lane * LANE,
                Side::Right => self.x + OUTSIDE + lane * LANE,
            };
        }
    }
}

/// The free stretches of a row: between its things, and beyond the first and the last.
fn gaps(row: &Row, areas: &[Area]) -> Vec<(f32, f32)> {
    let mut taken: Vec<Area> = row.nodes.iter().filter_map(|ix| areas.get(*ix)).copied().collect();
    taken.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut from = f32::NEG_INFINITY;
    let mut gaps = Vec::with_capacity(taken.len() + 1);
    for a in taken {
        gaps.push((from, a.x));
        from = a.right();
    }
    gaps.push((from, f32::INFINITY));
    gaps
}

/// The corridor through `rows` that is the least way round for a wire that would like to go down at
/// `ideal`. Corridors are shared: `all` holds those there are.
pub fn through(rows: &[Row], areas: &[Area], ideal: f32, all: &mut Vec<Corridor>) -> usize {
    let mut free = vec![(f32::NEG_INFINITY, f32::INFINITY)];
    for row in rows {
        let gaps = gaps(row, areas);
        free = free
            .iter()
            .flat_map(|a| gaps.iter().map(move |b| (a.0.max(b.0), a.1.min(b.1))))
            .filter(|(from, to)| to - from >= LANE * 2.)
            .collect();
    }
    let left = areas.iter().map(|a| a.x).fold(f32::INFINITY, f32::min);
    let right = areas.iter().map(Area::right).fold(f32::NEG_INFINITY, f32::max);
    let edge = if ideal < (left + right) / 2. {
        (Side::Left, left)
    } else {
        (Side::Right, right)
    };
    let nearest = free
        .iter()
        .filter(|(from, to)| from.is_finite() && to.is_finite())
        .map(|(from, to)| (from + to) / 2.)
        .min_by(|a, b| (a - ideal).abs().total_cmp(&(b - ideal).abs()));
    let (side, x) = match nearest {
        Some(x) if (x - ideal).abs() <= (edge.1 - ideal).abs() + OUTSIDE => (Side::Between, x),
        _ => edge,
    };
    let known = all.iter().position(|c| c.side == side && (c.x - x).abs() < 1.);
    known.unwrap_or_else(|| {
        all.push(Corridor {
            side,
            x,
            runs: Vec::new(),
        });
        all.len() - 1
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::geometry::area;

    #[test]
    fn runs_beside_each_other_take_different_lanes() {
        let runs = [
            Run::new(0., 10.),
            Run::new(20., 5.),
            Run::new(12., 30.),
            Run::new(40., 50.),
        ];
        let (lanes, count) = lanes(&runs);
        assert_eq!((lanes, count), (vec![0, 1, 0, 0], 2));
    }

    #[test]
    fn a_crowded_channel_squeezes_its_lanes() {
        let mut channel = Channel {
            middle: 100.,
            span: 24.,
            runs: vec![Run::new(0., 10.); 5],
        };
        channel.settle();
        let at: Vec<f32> = channel.runs.iter().map(|r| r.at).collect();
        assert_eq!(at, [88., 94., 100., 106., 112.]);
    }

    #[test]
    fn a_wire_goes_through_the_nearest_gap_or_round_the_outside() {
        let areas = [
            area(0., 0., 100., 40.),
            area(140., 0., 100., 40.),
            area(0., 80., 240., 40.),
        ];
        let row = |nodes: &[usize], y: f32| Row {
            nodes: nodes.to_vec(),
            y,
            h: 40.,
        };
        let mut all = Vec::new();
        let first = through(&[row(&[0, 1], 0.)], &areas, 100., &mut all);
        assert_eq!((all[first].side, all[first].x), (Side::Between, 120.));
        assert_eq!(through(&[row(&[0, 1], 0.)], &areas, 130., &mut all), first);
        let round = through(&[row(&[0, 1], 0.), row(&[2], 80.)], &areas, 100., &mut all);
        assert_eq!((all[round].side, all[round].x), (Side::Left, 0.));
    }
}
