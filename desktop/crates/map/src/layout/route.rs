//! Where the layers lie from left to right, and where the wires between them turn. Every line that
//! has to change its height gets a track of its own in the gap.

use std::collections::HashMap;

use super::{Kind, Node, Pin, Plan, Route, Spacing, Wire};
use crate::board::geometry::{Area, Pt, pt, simplify};

/// Between two tracks.
const TRACK: f32 = 9.;
/// From a node to the first track, and from the last track to the next node: the tip needs room.
const LEAVE: f32 = 22.;
const ENTER: f32 = 24.;
/// How far a wire of a node to itself goes out.
const LOOP: f32 = 14.;

pub struct Columns {
    /// Where each layer begins, and how wide it is.
    pub left: Vec<f32>,
    width: Vec<f32>,
    /// Where each line turns; none for one that runs straight.
    track: Vec<Option<f32>>,
    /// From the first to the last of the nodes that are not pinned.
    pub inner: (f32, f32),
}

/// Room that nodes without wires need: in a layer, and all in all between the pinned ones.
pub struct Least {
    pub width: Vec<f32>,
    pub inner: f32,
}

/// The layers that hold free nodes, from left to right.
pub fn free_layers(plan: &Plan, nodes: &[Node], place_of: &HashMap<usize, usize>) -> Vec<usize> {
    let free = place_of.iter().filter(|(node, _)| nodes[**node].pin == Pin::Free);
    let mut layers: Vec<usize> = free.map(|(_, item)| plan.items[*item].layer).collect();
    layers.sort_unstable();
    layers.dedup();
    layers
}

/// A line in a gap: from one height to one or more others.
struct Net {
    id: usize,
    from: f32,
    to: Vec<f32>,
    top: f32,
    bottom: f32,
}

pub fn columns(
    plan: &Plan,
    tops: &[f32],
    nodes: &[Node],
    place_of: &HashMap<usize, usize>,
    least: &Least,
    spacing: &Spacing,
) -> Columns {
    let depth = plan.layers.len();
    let mut width = least.width.clone();
    for item in &plan.items {
        width[item.layer] = width[item.layer].max(item.w);
    }
    let mut pin_of = vec![Pin::Free; depth];
    for (node, item) in place_of {
        pin_of[plan.items[*item].layer] = nodes[*node].pin;
    }
    let worded = plan.items.iter().any(|item| item.kind == Kind::Label);
    let narrow = if worded { LEAVE + ENTER } else { spacing.layer };
    let free = free_layers(plan, nodes, place_of);

    let mut left = vec![0.; depth];
    let mut track = vec![None; plan.nets];
    // Nothing free has a wire, but rows of them need their room before the pinned ones.
    let rows_first = pin_of.first() == Some(&Pin::Last) && least.inner > 0.;
    let mut x = if rows_first { least.inner + spacing.layer } else { 0. };
    let mut inner = (0., least.inner);
    for layer in 0..depth {
        left[layer] = x;
        x += width[layer];
        if free.first() == Some(&layer) {
            inner = (left[layer], left[layer] + least.inner);
        }
        if free.last() == Some(&layer) {
            x = x.max(inner.1);
            inner.1 = x;
        }
        let nets = nets(plan, tops, layer);
        let (lanes, count) = tracks(&nets);
        let pinned = pin_of.get(layer + 1).is_some_and(|next| *next != pin_of[layer]);
        let taken = LEAVE + ENTER + count.saturating_sub(1) as f32 * TRACK;
        let gap = taken.max(narrow) + if pinned { spacing.pin } else { 0. };
        // In the middle of the gap, but never closer than the tips allow.
        let first = x + LEAVE + (gap - taken) / 2.;
        for (net, lane) in nets.iter().zip(lanes) {
            track[net.id] = lane.map(|lane| first + lane as f32 * TRACK);
        }
        x += gap;
    }
    Columns {
        left,
        width,
        track,
        inner,
    }
}

fn nets(plan: &Plan, tops: &[f32], layer: usize) -> Vec<Net> {
    let mut nets: Vec<Net> = Vec::new();
    let mut at: HashMap<usize, usize> = HashMap::new();
    for piece in plan.pieces.iter().filter(|p| plan.items[p.from].layer == layer) {
        let (from, to) = (tops[piece.from] + piece.out, tops[piece.to] + piece.into);
        let ix = *at.entry(piece.net).or_insert_with(|| {
            nets.push(Net {
                id: piece.net,
                from,
                to: Vec::new(),
                top: from,
                bottom: from,
            });
            nets.len() - 1
        });
        let net = &mut nets[ix];
        net.to.push(to);
        net.top = net.top.min(to);
        net.bottom = net.bottom.max(to);
    }
    nets
}

/// How bad it is when `a` turns to the left of `b`: wires cross, or lie on each other, which would
/// read as a wire that is not there.
fn cost(a: &Net, b: &Net) -> usize {
    let within = |y: f32, net: &Net| y > net.top - 0.5 && y < net.bottom + 0.5;
    let branches = a.to.iter().filter(|y| within(**y, b)).count();
    let source = usize::from(within(b.from, a));
    let shared = a.to.iter().filter(|y| (**y - b.from).abs() < 4.).count();
    branches + source + shared * 50
}

/// The track of every net that has to turn, and how many tracks there are.
fn tracks(nets: &[Net]) -> (Vec<Option<usize>>, usize) {
    let mut turning: Vec<usize> = (0..nets.len())
        .filter(|n| nets[*n].bottom - nets[*n].top > 0.5)
        .collect();
    turning.sort_by(|a, b| nets[*b].from.total_cmp(&nets[*a].from));
    // Neighbours change places while that makes it better.
    for _ in 0..turning.len() {
        let mut better = false;
        for at in 1..turning.len() {
            let (a, b) = (&nets[turning[at - 1]], &nets[turning[at]]);
            if cost(b, a) < cost(a, b) {
                turning.swap(at - 1, at);
                better = true;
            }
        }
        if !better {
            break;
        }
    }
    let mut track: Vec<Option<usize>> = vec![None; nets.len()];
    let mut count = 0;
    for (at, &n) in turning.iter().enumerate() {
        let net = &nets[n];
        // After every line before it that it meets; lines that never meet share a track.
        let first = turning[..at]
            .iter()
            .filter(|o| nets[**o].top < net.bottom + 8. && net.top < nets[**o].bottom + 8.)
            .filter_map(|o| track[*o].map(|t| t + 1))
            .max()
            .unwrap_or(0);
        track[n] = Some(first);
        count = count.max(first + 1);
    }
    (track, count)
}

pub fn routes(plan: &Plan, tops: &[f32], columns: &Columns, areas: &[Area], wires: &[Wire]) -> Vec<Route> {
    wires
        .iter()
        .enumerate()
        .map(|(ix, wire)| {
            if wire.from == wire.to {
                return areas.get(wire.from).map(|a| around(a, wire)).unwrap_or_default();
            }
            let path = &plan.paths[ix];
            let mut points: Vec<Pt> = Vec::with_capacity(path.len() * 2 + 2);
            let mut label = None;
            for (step, piece) in path.iter().map(|p| &plan.pieces[*p]).enumerate() {
                let (from, to) = (plan.items[piece.from], plan.items[piece.to]);
                let (y1, y2) = (tops[piece.from] + piece.out, tops[piece.to] + piece.into);
                if step == 0 {
                    points.push(pt(columns.left[from.layer] + from.w, y1));
                }
                if let Some(x) = columns.track[piece.net] {
                    points.push(pt(x, y1));
                    points.push(pt(x, y2));
                }
                points.push(pt(columns.left[to.layer], y2));
                if to.kind == Kind::Label {
                    label = Some(pt(columns.left[to.layer] + columns.width[to.layer] / 2., y2));
                }
            }
            let mut points = simplify(&points);
            if plan.turned[ix] {
                points.reverse();
            }
            Route { points, label }
        })
        .collect()
}

/// A wire of a node to itself: out at the right and back in.
fn around(a: &Area, wire: &Wire) -> Route {
    let out = a.y + wire.out.unwrap_or(a.h * 0.3);
    let into = a.y + wire.into.unwrap_or(a.h * 0.7);
    // Both at one height would be a line back over itself.
    let into = if (out - into).abs() < 8. { out + 12. } else { into };
    let x = a.right() + LOOP;
    Route {
        points: vec![pt(a.right(), out), pt(x, out), pt(x, into), pt(a.right(), into)],
        label: None,
    }
}
