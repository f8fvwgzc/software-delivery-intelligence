//! What every layout has to keep, whatever the graph: nothing on anything, lines along the axes.

use std::time::Instant;

use super::*;

const SPACING: Spacing = Spacing {
    layer: 72.,
    node: 20.,
    lane: 70.,
    pin: 24.,
};

fn card(lane: usize, pin: Pin) -> Node {
    Node {
        w: 200.,
        h: 48.,
        pin,
        lane,
    }
}

fn wire(from: usize, to: usize) -> Wire {
    Wire {
        from,
        to,
        ..Wire::default()
    }
}

/// Numbers that look thrown but are the same every time.
fn thrown(seed: &mut u32, limit: usize) -> usize {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 8) as usize % limit
}

fn graph(nodes: usize, wires: usize) -> (Vec<Node>, Vec<Wire>) {
    let mut seed = 7;
    let pairs = (0..wires).map(|_| {
        let to = 1 + thrown(&mut seed, nodes - 1);
        wire(thrown(&mut seed, to), to)
    });
    let wires = pairs.collect();
    (vec![card(0, Pin::Free); nodes], wires)
}

fn check(nodes: &[Node], wires: &[Wire], layout: &Layout) {
    for (ix, a) in layout.areas.iter().enumerate() {
        for (other, b) in layout.areas.iter().enumerate().skip(ix + 1) {
            assert!(!a.overlaps(b), "nodes {ix} and {other} lie on each other: {a:?} {b:?}");
        }
    }
    assert_eq!(layout.areas.len(), nodes.len());
    assert_eq!(layout.routes.len(), wires.len());
    for (wire, route) in wires.iter().zip(&layout.routes) {
        assert!(route.points.len() >= 2, "{wire:?} has no line");
        for run in route.points.windows(2) {
            assert!(
                (run[0].x - run[1].x).abs() < 0.1 || (run[0].y - run[1].y).abs() < 0.1,
                "{wire:?} runs askew: {run:?}"
            );
            let (a, b) = (run[0], run[1]);
            let along = area(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs()).grow(0.1);
            for (node, place) in layout.areas.iter().enumerate() {
                assert!(
                    !place.grow(-1.).overlaps(&along),
                    "{wire:?} runs through node {node}: {run:?} {place:?}"
                );
            }
        }
        let (start, end) = (route.points[0], route.points[route.points.len() - 1]);
        assert!(layout.areas[wire.from].grow(0.1).contains(start));
        assert!(layout.areas[wire.to].grow(0.1).contains(end));
    }
}

#[test]
fn nothing_lies_on_anything() {
    for (n, w) in [(2, 1), (6, 8), (20, 30), (60, 90)] {
        let (nodes, wires) = graph(n, w);
        check(&nodes, &wires, &layered(&nodes, &wires, &SPACING));
    }
}

#[test]
fn circles_loops_and_lonely_nodes_are_fine() {
    let nodes = vec![card(0, Pin::Free); 7];
    let wires = [wire(0, 1), wire(1, 2), wire(2, 0), wire(1, 0), wire(3, 3)];
    let layout = layered(&nodes, &wires, &SPACING);
    check(&nodes, &wires, &layout);
    assert!(layout.areas[4].y > layout.areas[0].bottom());
    check(&[], &[], &layered(&[], &[], &SPACING));
}

#[test]
fn a_chain_is_a_straight_line() {
    let nodes = vec![card(0, Pin::Free); 4];
    let wires = [wire(0, 1), wire(1, 2), wire(2, 3)];
    let layout = layered(&nodes, &wires, &SPACING);
    assert!(layout.routes.iter().all(|r| r.points.len() == 2), "{:?}", layout.routes);
}

#[test]
fn wires_of_one_node_leave_on_one_line() {
    let nodes = vec![card(0, Pin::Free); 5];
    let wires = [wire(0, 1), wire(0, 2), wire(0, 3), wire(0, 4)];
    let layout = layered(&nodes, &wires, &SPACING);
    check(&nodes, &wires, &layout);
    let turns: Vec<f32> = layout
        .routes
        .iter()
        .filter(|r| r.points.len() > 2)
        .map(|r| r.points[1].x)
        .collect();
    assert!(turns.windows(2).all(|t| t[0] == t[1]), "{turns:?}");
    let middle = layout.areas[0].center().y;
    let children = Area::around(&layout.areas[1..]).map(|a| a.center().y);
    assert!(
        children.is_some_and(|y| (y - middle).abs() < 1.),
        "{children:?} {middle}"
    );
}

#[test]
fn lanes_lie_under_each_other() {
    let (mut nodes, wires) = graph(24, 30);
    for (ix, node) in nodes.iter_mut().enumerate() {
        node.lane = ix % 3;
    }
    let layout = layered(&nodes, &wires, &SPACING);
    check(&nodes, &wires, &layout);
    let lanes: Vec<Area> = layout.lanes.iter().filter_map(|l| *l).collect();
    assert_eq!(lanes.len(), 3);
    assert!(lanes[0].bottom() < lanes[1].y && lanes[1].bottom() < lanes[2].y);
}

#[test]
fn pinned_nodes_are_beside_the_others() {
    let nodes = [
        card(0, Pin::First),
        card(0, Pin::Free),
        card(0, Pin::Free),
        card(0, Pin::Last),
        card(0, Pin::Free),
    ];
    let wires = [wire(0, 1), wire(1, 2), wire(1, 3), wire(3, 2)];
    let layout = layered(&nodes, &wires, &SPACING);
    check(&nodes, &wires, &layout);
    let x = |n: usize| layout.areas[n].x;
    assert!(x(0) < x(1) && x(3) > x(2) && x(4) >= x(1));
}

#[test]
fn words_have_a_place_of_their_own() {
    let (nodes, mut wires) = graph(12, 16);
    wires.iter_mut().for_each(|w| w.label = Some((70., 18.)));
    let layout = layered(&nodes, &wires, &SPACING);
    check(&nodes, &wires, &layout);
    let labels: Vec<Area> = layout
        .routes
        .iter()
        .filter_map(|r| r.label.map(|l| area(l.x - 35., l.y - 9., 70., 18.)))
        .collect();
    assert_eq!(labels.len(), 16);
    for (ix, a) in labels.iter().enumerate() {
        assert!(!layout.areas.iter().any(|n| n.overlaps(a)));
        assert!(!labels[ix + 1..].iter().any(|b| a.overlaps(b)));
    }
}

#[test]
fn a_port_keeps_its_height() {
    let nodes = [card(0, Pin::Free), card(0, Pin::Free)];
    let wires = [Wire {
        out: Some(40.),
        into: Some(12.),
        ..wire(0, 1)
    }];
    let layout = layered(&nodes, &wires, &SPACING);
    let points = &layout.routes[0].points;
    assert_eq!(points[0].y, layout.areas[0].y + 40.);
    assert_eq!(points[points.len() - 1].y, layout.areas[1].y + 12.);
}

/// Far more than a board shows at once. The limit is for a slow debug build on a busy machine.
#[test]
fn five_hundred_nodes_are_laid_out_in_a_moment() {
    let (nodes, wires) = graph(500, 700);
    let begin = Instant::now();
    let layout = layered(&nodes, &wires, &SPACING);
    let took = begin.elapsed();
    assert_eq!(layout.areas.len(), 500);
    assert!(took.as_secs_f32() < 3., "{took:?}");
}
