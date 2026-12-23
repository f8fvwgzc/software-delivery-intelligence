//! How high every item lies. An item is drawn to the height of what it is joined to; wires that pass
//! several layers pull hardest, so that they run straight.

use super::{Item, Kind, Piece, Plan, Spacing};

const ROUNDS: usize = 10;
/// A step in a wire smaller than this looks like a mistake; it is taken out when there is room.
const KINK: f32 = 18.;
/// How much of a gap may be given up for a straight wire: nobody sees it, but everybody sees a kink.
const SQUEEZE: f32 = 5.;

/// The top of every item, each lane from 0, and how high each lane is.
pub fn place(plan: &Plan, spacing: &Spacing, lanes: usize) -> (Vec<f32>, Vec<Option<f32>>) {
    let mut tops = vec![0.; plan.items.len()];
    let mut heights = Vec::with_capacity(lanes);
    for lane in 0..lanes {
        let layers: Vec<Vec<usize>> = plan
            .layers
            .iter()
            .map(|layer| layer.iter().copied().filter(|i| plan.items[*i].lane == lane).collect())
            .collect();
        let inside = |p: &&Piece| plan.items[p.from].lane == lane && plan.items[p.to].lane == lane;
        let pieces: Vec<Piece> = plan.pieces.iter().filter(inside).copied().collect();
        place_lane(plan, &layers, &pieces, spacing, &mut tops);
        let items = || layers.iter().flatten().copied();
        let top = items().map(|i| tops[i]).reduce(f32::min);
        let bottom = items().map(|i| tops[i] + plan.items[i].h).reduce(f32::max);
        if let Some(top) = top {
            items().for_each(|i| tops[i] -= top);
        }
        heights.push(top.zip(bottom).map(|(top, bottom)| bottom - top));
    }
    (tops, heights)
}

/// Between the bottom of one item and the top of the next.
fn gap(upper: &Item, lower: &Item, spacing: &Spacing) -> f32 {
    match (upper.kind, lower.kind) {
        (Kind::Node, Kind::Node) => spacing.node,
        (Kind::Pass, Kind::Pass) => 9.,
        (Kind::Label, Kind::Label) => 6.,
        _ => 13.,
    }
}

/// The least gap when a wire becomes straight by it.
fn tight(upper: &Item, lower: &Item, spacing: &Spacing) -> f32 {
    let gap = gap(upper, lower, spacing);
    if (upper.kind, lower.kind) == (Kind::Node, Kind::Node) {
        gap - SQUEEZE
    } else {
        gap
    }
}

/// An item, where on it the line is, the other item, where the line is there, and how hard it pulls.
type Pull = (usize, f32, f32, f32);

fn place_lane(plan: &Plan, layers: &[Vec<usize>], pieces: &[Piece], spacing: &Spacing, tops: &mut [f32]) {
    let mut before: Vec<Vec<Pull>> = vec![Vec::new(); plan.items.len()];
    let mut after: Vec<Vec<Pull>> = vec![Vec::new(); plan.items.len()];
    for p in pieces {
        let long = |i: usize| plan.items[i].kind != Kind::Node;
        let weight = match (long(p.from), long(p.to)) {
            (true, true) => 8.,
            (false, false) => 1.,
            _ => 2.,
        };
        before[p.to].push((p.from, p.out, p.into, weight));
        after[p.from].push((p.to, p.into, p.out, weight));
    }
    for layer in layers {
        let wanted: Vec<(f32, f32)> = layer.iter().map(|_| (0., 1.)).collect();
        settle(plan, layer, &wanted, spacing, tops);
    }
    for round in 0..ROUNDS {
        // The last rounds look both ways, so that neither side is left crooked.
        let both = round + 3 >= ROUNDS;
        let forth = round % 2 == 0;
        for step in 0..layers.len() {
            let layer = &layers[if forth { step } else { layers.len() - 1 - step }];
            let wanted: Vec<(f32, f32)> = layer
                .iter()
                .map(|&item| {
                    let near = if forth { &before } else { &after };
                    let far = if forth { &after } else { &before };
                    let far = far[item].iter().filter(|_| both || near[item].is_empty());
                    let (mut sum, mut weight) = (0., 0.);
                    for (other, there, here, pull) in near[item].iter().chain(far) {
                        sum += (tops[*other] + there - here) * pull;
                        weight += pull;
                    }
                    if weight > 0. {
                        (sum / weight, weight)
                    } else {
                        (tops[item], 0.1)
                    }
                })
                .collect();
            settle(plan, layer, &wanted, spacing, tops);
        }
    }
    straighten(plan, layers, &before, &after, spacing, tops);
}

/// Puts the items of a layer as close to where they want to be as their order and gaps allow. Items
/// that push each other become a block, which lies where it is best for all in it.
fn settle(plan: &Plan, layer: &[usize], wanted: &[(f32, f32)], spacing: &Spacing, tops: &mut [f32]) {
    struct Block {
        sum: f32,
        weight: f32,
        items: usize,
    }
    let mut blocks: Vec<Block> = Vec::with_capacity(layer.len());
    // How far each item lies under the first when they touch.
    let mut below = Vec::with_capacity(layer.len());
    let mut depth = 0.;
    for (at, item) in layer.iter().enumerate() {
        if let Some(upper) = at.checked_sub(1).map(|a| &plan.items[layer[a]]) {
            depth += upper.h + gap(upper, &plan.items[*item], spacing);
        }
        below.push(depth);
        let (want, weight) = wanted[at];
        let mut block = Block {
            sum: (want - depth) * weight,
            weight,
            items: 1,
        };
        while let Some(last) = blocks.pop_if(|last| last.sum / last.weight >= block.sum / block.weight) {
            block.sum += last.sum;
            block.weight += last.weight;
            block.items += last.items;
        }
        blocks.push(block);
    }
    let mut at = 0;
    for block in blocks {
        for _ in 0..block.items {
            tops[layer[at]] = block.sum / block.weight + below[at];
            at += 1;
        }
    }
}

/// Takes small steps out of wires where the item can move without pushing another. Going back, only
/// items move that have no straight wire to lose.
fn straighten(
    plan: &Plan,
    layers: &[Vec<usize>],
    before: &[Vec<Pull>],
    after: &[Vec<Pull>],
    spacing: &Spacing,
    tops: &mut [f32],
) {
    let nearest = |pulls: &[Pull], item: usize, tops: &[f32]| {
        let steps = pulls
            .iter()
            .map(|(other, there, here, _)| tops[*other] + there - here - tops[item]);
        steps.min_by(|a, b| a.abs().total_cmp(&b.abs()))
    };
    let forth = layers.iter().map(|layer| (layer, true));
    let back = layers.iter().rev().map(|layer| (layer, false));
    for (layer, forth) in forth.chain(back) {
        for (at, &item) in layer.iter().enumerate() {
            let pulls = if forth { &before[item] } else { &after[item] };
            let Some(step) = nearest(pulls, item, tops).filter(|s| s.abs() < KINK) else {
                continue;
            };
            if !forth && nearest(&before[item], item, tops).is_some_and(|step| step.abs() < 0.1) {
                continue;
            }
            let here = &plan.items[item];
            let upper = at.checked_sub(1).and_then(|a| layer.get(a));
            let highest = upper.map_or(f32::MIN, |u| {
                let upper = &plan.items[*u];
                tops[*u] + upper.h + tight(upper, here, spacing)
            });
            let lowest = layer
                .get(at + 1)
                .map_or(f32::MAX, |l| tops[*l] - tight(here, &plan.items[*l], spacing) - here.h);
            let to = tops[item] + step;
            if to >= highest - 0.01 && to <= lowest + 0.01 {
                tops[item] = to;
            }
        }
    }
}
