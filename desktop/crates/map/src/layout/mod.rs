//! Lays nodes and wires out from left to right: a wire leaves its node at the right and enters the
//! next at the left, in straight runs along the axes. The map, table diagrams and wide diagrams use it.
//!
//! Four steps, each in its file: which layer a node is in ([`layers`]), which order the nodes of a
//! layer have so that few wires cross ([`order`]), how high each lies so that wires are straight
//! ([`place`]), and where the wires turn ([`route`]). Wires that leave a node at the same place share
//! one line until they part, so a node that uses forty others is one line with branches.

mod layers;
mod order;
mod place;
mod route;
mod shelf;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use crate::board::geometry::{Area, Pt, area};

pub use shelf::shelve;

/// Where a node has to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Pin {
    First,
    #[default]
    Free,
    Last,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Node {
    pub w: f32,
    pub h: f32,
    pub pin: Pin,
    /// Nodes of one lane lie together, and no other lane is beside them.
    pub lane: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Wire {
    pub from: usize,
    pub to: usize,
    /// Width and height of the words on it.
    pub label: Option<(f32, f32)>,
    /// How far under its node's top it leaves and enters; the middle when it does not matter.
    pub out: Option<f32>,
    pub into: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// Between two layers, at least.
    pub layer: f32,
    /// Between two nodes of a layer.
    pub node: f32,
    /// Between two lanes: their borders and names are in it.
    pub lane: f32,
    /// More room where the pinned nodes begin.
    pub pin: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Route {
    /// From the start of the wire to its end; empty when it could not be laid out.
    pub points: Vec<Pt>,
    /// The middle of its words.
    pub label: Option<Pt>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Layout {
    pub areas: Vec<Area>,
    pub routes: Vec<Route>,
    /// Around the nodes of each lane.
    pub lanes: Vec<Option<Area>>,
}

/// One thing in a layer: a node, the words of a wire, or a wire passing through.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Item {
    layer: usize,
    lane: usize,
    kind: Kind,
    w: f32,
    h: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Node,
    Label,
    Pass,
}

/// A piece of wire between two neighbouring layers. Pieces that leave an item at the same height are
/// one net: one line that branches.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Piece {
    from: usize,
    to: usize,
    out: f32,
    into: f32,
    net: usize,
}

/// The wires cut into pieces, and everything a layer holds.
#[derive(Debug, Default)]
struct Plan {
    items: Vec<Item>,
    pieces: Vec<Piece>,
    /// Items of each layer from top to bottom.
    layers: Vec<Vec<usize>>,
    /// The pieces of every wire from left to right; empty for one that is not laid out here.
    paths: Vec<Vec<usize>>,
    /// Wires that run from right to left.
    turned: Vec<bool>,
    nets: usize,
}

pub fn layered(nodes: &[Node], wires: &[Wire], spacing: &Spacing) -> Layout {
    let known = |w: &Wire| w.from < nodes.len() && w.to < nodes.len();
    let mut wired = vec![false; nodes.len()];
    for w in wires.iter().filter(|w| known(w) && w.from != w.to) {
        wired[w.from] = true;
        wired[w.to] = true;
    }
    let lanes = nodes.iter().map(|n| n.lane + 1).max().unwrap_or(0);
    let mut plan = Plan::new(nodes, wires, &wired);
    order::order(&mut plan);
    let (mut tops, heights) = place::place(&plan, spacing, lanes);
    let place_of = node_items(&wired);

    // One lane under the other. Where wires turn only depends on which lane is above which, so the
    // rows of nodes that no wire touches can push the lanes further down afterwards.
    let mut starts = Vec::with_capacity(lanes);
    let mut y = 0.;
    for height in &heights {
        starts.push(y);
        y += height.map_or(0., |h| h + spacing.lane);
    }
    for (top, item) in tops.iter_mut().zip(&plan.items) {
        *top += starts[item.lane];
    }
    // Wires to a lane further down run between the columns, so rows stand in the columns too. Under
    // the last lane nothing runs, and rows are as wide as they like.
    let last = nodes.iter().map(|n| n.lane).max();
    let rows = |lane: usize| {
        (0..nodes.len())
            .filter(|n| nodes[*n].lane == lane && !wired[*n])
            .collect::<Vec<_>>()
    };
    let sizes = |loose: &[usize]| loose.iter().map(|n| (nodes[*n].w, nodes[*n].h)).collect::<Vec<_>>();
    let free = route::free_layers(&plan, nodes, &place_of);
    let stands = |at: usize| (free[at % free.len()], at / free.len());
    let mut least = route::Least {
        width: vec![0.; plan.layers.len()],
        inner: 0.,
    };
    for lane in 0..lanes {
        let loose = rows(lane);
        if Some(lane) == last || free.is_empty() {
            least.inner = shelve(&sizes(&loose), 0., spacing.node).1.max(least.inner);
        } else {
            for (at, node) in loose.iter().enumerate() {
                let width = &mut least.width[stands(at).0];
                *width = width.max(nodes[*node].w);
            }
        }
    }
    let columns = route::columns(&plan, &tops, nodes, &place_of, &least, spacing);
    let (left, right) = columns.inner;
    let mut areas = vec![Area::default(); nodes.len()];
    let mut down = 0.;
    for (lane, height) in heights.iter().enumerate() {
        for (top, _) in tops.iter_mut().zip(&plan.items).filter(|(_, item)| item.lane == lane) {
            *top += down;
        }
        let loose = rows(lane);
        if loose.is_empty() {
            continue;
        }
        let from = starts[lane] + down + height.map_or(0., |h| h + spacing.node);
        let mut high = 0_f32;
        if Some(lane) == last || free.is_empty() {
            let (spots, _, h) = shelve(&sizes(&loose), right - left, spacing.node);
            for (n, spot) in loose.iter().zip(spots) {
                areas[*n] = area(left + spot.x, from + spot.y, nodes[*n].w, nodes[*n].h);
            }
            high = h;
        } else {
            let tallest = loose.iter().map(|n| nodes[*n].h).fold(0., f32::max);
            for (at, n) in loose.iter().enumerate() {
                let (layer, row) = stands(at);
                let y = row as f32 * (tallest + spacing.node);
                areas[*n] = area(columns.left[layer], from + y, nodes[*n].w, nodes[*n].h);
                high = high.max(y + tallest);
            }
        }
        down += high + if height.is_some() { spacing.node } else { spacing.lane };
    }
    for (node, item) in &place_of {
        let it = plan.items[*item];
        areas[*node] = area(columns.left[it.layer], tops[*item], it.w, it.h);
    }
    let routes = route::routes(&plan, &tops, &columns, &areas, wires);
    let lanes = (0..lanes)
        .map(|lane| Area::around(areas.iter().zip(nodes).filter(|(_, n)| n.lane == lane).map(|(a, _)| a)))
        .collect();
    Layout { areas, routes, lanes }
}

/// Which item stands for each wired node: they are the first items, in order.
fn node_items(wired: &[bool]) -> HashMap<usize, usize> {
    let nodes = wired.iter().enumerate().filter(|(_, wired)| **wired).map(|(n, _)| n);
    nodes.enumerate().map(|(item, node)| (node, item)).collect()
}

impl Plan {
    fn new(nodes: &[Node], wires: &[Wire], wired: &[bool]) -> Self {
        let turned = layers::turned(nodes, wires, wired);
        let mut layer_of = layers::layers(nodes, wires, wired, &turned);
        // Words get layers of their own between the nodes, so that they never lie on anything.
        let worded = wires.iter().any(|w| w.label.is_some());
        if worded {
            layer_of.iter_mut().for_each(|l| *l *= 2);
        }
        let depth = layer_of
            .iter()
            .zip(wired)
            .filter(|(_, wired)| **wired)
            .map(|(l, _)| l + 1)
            .max()
            .unwrap_or(0);
        let mut plan = Plan {
            turned,
            layers: vec![Vec::new(); depth],
            ..Plan::default()
        };
        let mut item_of = HashMap::new();
        for (ix, node) in nodes.iter().enumerate().filter(|(ix, _)| wired[*ix]) {
            item_of.insert(ix, plan.items.len());
            plan.items.push(Item {
                layer: layer_of[ix],
                lane: node.lane,
                kind: Kind::Node,
                w: node.w,
                h: node.h,
            });
        }
        let mut builder = Builder::default();
        for (ix, wire) in wires.iter().enumerate() {
            let ends = (item_of.get(&wire.from), item_of.get(&wire.to));
            let path = match ends {
                (Some(from), Some(to)) if from != to => builder.path(&mut plan, wire, ix, (*from, *to)),
                _ => Vec::new(),
            };
            plan.paths.push(path);
        }
        plan.nets = builder.nets.len();
        plan
    }
}

/// Where a line leaves an item. In tenths, so that it can be a key.
type Port = (usize, i32, bool);

#[derive(Default)]
struct Builder {
    /// The passing item of a line in a layer.
    passes: HashMap<(Port, usize), usize>,
    pieces: HashMap<(usize, usize, i32), usize>,
    nets: HashMap<Port, usize>,
}

impl Builder {
    fn path(&mut self, plan: &mut Plan, wire: &Wire, ix: usize, (from, to): (usize, usize)) -> Vec<usize> {
        let turned = plan.turned[ix];
        // Left to right, whichever way the wire points.
        let (left, right) = if turned { (to, from) } else { (from, to) };
        let (a, b) = (plan.items[left], plan.items[right]);
        // A wire that runs back has its own place under the middle, or it would look like one ahead.
        let middle = |h: f32| h / 2. + if turned { (h / 4.).min(10.) } else { 0. };
        let (out, into) = if turned {
            (wire.into, wire.out)
        } else {
            (wire.out, wire.into)
        };
        let (out, into) = (out.unwrap_or(middle(a.h)), into.unwrap_or(middle(b.h)));
        let mut port: Port = (left, tenths(out), turned);
        let mut last = (left, out);
        let mut path = Vec::new();
        for layer in a.layer + 1..b.layer {
            let label = wire.label.filter(|_| layer + 1 == b.layer);
            let next = match label {
                Some((w, h)) => {
                    let label = Item {
                        layer,
                        lane: a.lane,
                        kind: Kind::Label,
                        w,
                        h,
                    };
                    plan.items.push(label);
                    plan.items.len() - 1
                }
                None => *self.passes.entry((port, layer)).or_insert_with(|| {
                    let pass = Item {
                        layer,
                        lane: a.lane,
                        kind: Kind::Pass,
                        w: 0.,
                        h: 0.,
                    };
                    plan.items.push(pass);
                    plan.items.len() - 1
                }),
            };
            let height = plan.items[next].h / 2.;
            path.push(self.piece(plan, last, (next, height), turned));
            last = (next, height);
            if label.is_some() {
                port = (next, tenths(height), turned);
            }
        }
        path.push(self.piece(plan, last, (right, into), turned));
        path
    }

    fn piece(&mut self, plan: &mut Plan, from: (usize, f32), to: (usize, f32), turned: bool) -> usize {
        let nets = self.nets.len();
        let net = *self.nets.entry((from.0, tenths(from.1), turned)).or_insert(nets);
        *self.pieces.entry((net, to.0, tenths(to.1))).or_insert_with(|| {
            plan.pieces.push(Piece {
                from: from.0,
                to: to.0,
                out: from.1,
                into: to.1,
                net,
            });
            plan.pieces.len() - 1
        })
    }
}

fn tenths(v: f32) -> i32 {
    (v * 10.).round() as i32
}
