//! The order of the items in a layer, so that few wires cross: every item goes to the middle of what
//! it is joined to, layer by layer, forth and back, and the best order seen is kept.

use super::Plan;

const ROUNDS: usize = 16;
/// Rounds without a better order until it stops.
const PATIENCE: usize = 5;

/// For every item: what it is joined to in one direction, with where the line begins at the other end.
type Joined = Vec<Vec<(usize, f32)>>;

pub fn order(plan: &mut Plan) {
    let (before, after) = joined(plan);
    let mut layers = first_order(plan, &after);
    let lane = |item: usize| plan.items[item].lane;
    for layer in &mut layers {
        layer.sort_by_key(|item| lane(*item));
    }
    let mut spot = spots(&layers, plan.items.len());
    let mut best = (crossings(plan, &spot), layers.clone());
    let mut patience = PATIENCE;
    for round in 0..ROUNDS {
        if best.0 == 0 || patience == 0 {
            break;
        }
        let forth = round % 2 == 0;
        let towards = if forth { &before } else { &after };
        let count = layers.len();
        for step in 0..count {
            let ix = if forth { step } else { count - 1 - step };
            let layer = &mut layers[ix];
            let mut wanted: Vec<(usize, f32, usize)> = layer
                .iter()
                .enumerate()
                .map(|(at, item)| (lane(*item), middle(&towards[*item], &spot).unwrap_or(at as f32), *item))
                .collect();
            if round % 4 >= 2 {
                // Equals change places every other time, which gets out of a dead end.
                wanted.reverse();
            }
            wanted.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            for (at, (.., item)) in wanted.iter().enumerate() {
                layer[at] = *item;
                spot[*item] = at as f32;
            }
        }
        exchange(plan, &mut layers, &mut spot, &before, &after);
        let crossed = crossings(plan, &spot);
        if crossed < best.0 {
            best = (crossed, layers.clone());
            patience = PATIENCE;
        } else {
            patience -= 1;
        }
    }
    plan.layers = best.1;
}

fn joined(plan: &Plan) -> (Joined, Joined) {
    let mut before = vec![Vec::new(); plan.items.len()];
    let mut after = vec![Vec::new(); plan.items.len()];
    for piece in &plan.pieces {
        before[piece.to].push((piece.from, share(plan, piece.from, piece.out)));
        after[piece.from].push((piece.to, share(plan, piece.to, piece.into)));
    }
    (before, after)
}

/// Where on its item a line is, from 0 to under 1: it decides between two lines of one item.
fn share(plan: &Plan, item: usize, port: f32) -> f32 {
    port / (plan.items[item].h + 1.) * 0.9
}

/// Every item follows the one that leads to it, so that branches begin untangled.
fn first_order(plan: &Plan, after: &Joined) -> Vec<Vec<usize>> {
    let mut layers = vec![Vec::new(); plan.layers.len()];
    let mut seen = vec![false; plan.items.len()];
    let mut starts: Vec<usize> = (0..plan.items.len()).collect();
    starts.sort_by_key(|item| plan.items[*item].layer);
    for start in starts {
        let mut way = vec![start];
        while let Some(item) = way.pop() {
            if std::mem::replace(&mut seen[item], true) {
                continue;
            }
            layers[plan.items[item].layer].push(item);
            way.extend(after[item].iter().rev().map(|(next, _)| *next));
        }
    }
    layers
}

fn spots(layers: &[Vec<usize>], items: usize) -> Vec<f32> {
    let mut spot = vec![0.; items];
    for layer in layers {
        for (at, item) in layer.iter().enumerate() {
            spot[*item] = at as f32;
        }
    }
    spot
}

fn middle(joined: &[(usize, f32)], spot: &[f32]) -> Option<f32> {
    let sum: f32 = joined.iter().map(|(item, share)| spot[*item] + share).sum();
    (!joined.is_empty()).then(|| sum / joined.len() as f32)
}

fn crossings(plan: &Plan, spot: &[f32]) -> usize {
    let mut gaps: Vec<Vec<(f32, f32)>> = vec![Vec::new(); plan.layers.len()];
    for piece in &plan.pieces {
        gaps[plan.items[piece.from].layer].push((
            spot[piece.from] + share(plan, piece.from, piece.out),
            spot[piece.to] + share(plan, piece.to, piece.into),
        ));
    }
    let mut count = 0;
    for gap in &mut gaps {
        gap.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut ends: Vec<f32> = Vec::with_capacity(gap.len());
        for (_, end) in gap {
            let at = ends.partition_point(|e| *e <= *end);
            count += ends.len() - at;
            ends.insert(at, *end);
        }
    }
    count
}

/// Two neighbours change places when their own wires cross less that way.
fn exchange(plan: &Plan, layers: &mut [Vec<usize>], spot: &mut [f32], before: &Joined, after: &Joined) {
    let crossed = |upper: usize, lower: usize, spot: &[f32]| {
        [before, after]
            .iter()
            .flat_map(|side| {
                let ends = side[lower].iter().map(|(item, share)| spot[*item] + share);
                ends.map(|end| side[upper].iter().filter(|(i, s)| spot[*i] + s > end).count())
            })
            .sum::<usize>()
    };
    for _ in 0..4 {
        let mut better = false;
        for layer in layers.iter_mut() {
            for at in 1..layer.len() {
                let (upper, lower) = (layer[at - 1], layer[at]);
                if plan.items[upper].lane != plan.items[lower].lane {
                    continue;
                }
                if crossed(lower, upper, spot) < crossed(upper, lower, spot) {
                    layer.swap(at - 1, at);
                    spot[upper] = at as f32;
                    spot[lower] = (at - 1) as f32;
                    better = true;
                }
            }
        }
        if !better {
            break;
        }
    }
}
