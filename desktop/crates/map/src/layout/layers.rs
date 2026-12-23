//! Which layer every node is in.

use super::{Node, Pin, Wire};

/// Wires that have to run from right to left: into an earlier part of the drawing, or closing a circle.
pub fn turned(nodes: &[Node], wires: &[Wire], wired: &[bool]) -> Vec<bool> {
    let mut turned: Vec<bool> = wires
        .iter()
        .map(|w| ends(nodes, w).is_some_and(|(from, to)| nodes[from].pin > nodes[to].pin))
        .collect();
    let next = successors(nodes, wires, &turned);
    // Walk along the wires; one that leads back onto the way walked closes a circle.
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        No,
        OnTheWay,
        Done,
    }
    let mut seen = vec![Seen::No; nodes.len()];
    for start in (0..nodes.len()).filter(|n| wired[*n]) {
        if seen[start] != Seen::No {
            continue;
        }
        seen[start] = Seen::OnTheWay;
        let mut way = vec![(start, 0)];
        while let Some((node, at)) = way.last_mut() {
            let Some(&(to, wire)) = next[*node].get(*at) else {
                seen[*node] = Seen::Done;
                way.pop();
                continue;
            };
            *at += 1;
            match seen[to] {
                Seen::OnTheWay => turned[wire] = !turned[wire],
                Seen::Done => {}
                Seen::No => {
                    seen[to] = Seen::OnTheWay;
                    way.push((to, 0));
                }
            }
        }
    }
    turned
}

fn ends(nodes: &[Node], wire: &Wire) -> Option<(usize, usize)> {
    let known = wire.from < nodes.len() && wire.to < nodes.len() && wire.from != wire.to;
    known.then_some((wire.from, wire.to))
}

/// For every node, the nodes its wires lead to and which wires those are.
fn successors(nodes: &[Node], wires: &[Wire], turned: &[bool]) -> Vec<Vec<(usize, usize)>> {
    let mut next = vec![Vec::new(); nodes.len()];
    for (ix, wire) in wires.iter().enumerate() {
        if let Some((from, to)) = ends(nodes, wire) {
            let (from, to) = if turned[ix] { (to, from) } else { (from, to) };
            next[from].push((to, ix));
        }
    }
    next
}

/// The layer of every node: after everything that leads to it, close to what it leads to, and not too
/// many in one. Nodes no wire touches get 0.
pub fn layers(nodes: &[Node], wires: &[Wire], wired: &[bool], turned: &[bool]) -> Vec<usize> {
    let next = successors(nodes, wires, turned);
    let mut before = vec![Vec::new(); nodes.len()];
    for (from, list) in next.iter().enumerate() {
        for (to, _) in list {
            before[*to].push(from);
        }
    }
    let sorted = sorted(&next, &before, wired);
    let mut layer = vec![0_usize; nodes.len()];
    let mut base = 0_usize;
    let mut begins = [0_usize; 3];
    for pin in [Pin::First, Pin::Free, Pin::Last] {
        begins[pin as usize] = base;
        let mut end = base;
        for &n in sorted.iter().filter(|n| nodes[**n].pin == pin) {
            let after = before[n].iter().map(|b| layer[*b] + 1).max().unwrap_or(0);
            layer[n] = after.max(base);
            end = end.max(layer[n] + 1);
        }
        base = end;
    }
    // A node with more wires ahead than behind moves on towards what it uses: shorter wires.
    for _ in 0..4 {
        for &n in sorted.iter().rev().filter(|n| next[**n].len() > before[**n].len()) {
            let limit = next[n].iter().map(|(to, _)| layer[*to]).min().unwrap_or(0);
            let end = match nodes[n].pin {
                Pin::First => begins[Pin::Free as usize],
                Pin::Free => begins[Pin::Last as usize],
                Pin::Last => limit,
            };
            layer[n] = layer[n].max(limit.min(end).saturating_sub(1));
        }
    }
    spread(&mut layer, &next, wired);
    layer
}

/// Nodes so that every one comes after those that lead to it.
fn sorted(next: &[Vec<(usize, usize)>], before: &[Vec<usize>], wired: &[bool]) -> Vec<usize> {
    let mut waits: Vec<usize> = before.iter().map(Vec::len).collect();
    let mut out: Vec<usize> = (0..next.len()).filter(|n| wired[*n] && waits[*n] == 0).collect();
    let mut at = 0;
    while let Some(&node) = out.get(at) {
        at += 1;
        for (to, _) in &next[node] {
            waits[*to] -= 1;
            if waits[*to] == 0 {
                out.push(*to);
            }
        }
    }
    out
}

/// A layer with very many nodes is split in two, those that lead nowhere last: a tower nobody can
/// look at becomes a block.
fn spread(layer: &mut [usize], next: &[Vec<(usize, usize)>], wired: &[bool]) {
    let count = wired.iter().filter(|w| **w).count();
    let most = ((count as f32).sqrt() * 1.5).ceil().max(9.) as usize;
    let mut at = 0;
    while at <= layer.iter().copied().max().unwrap_or(0) {
        let mut here: Vec<usize> = (0..layer.len()).filter(|n| wired[*n] && layer[*n] == at).collect();
        if here.len() > most {
            here.sort_by_key(|n| next[*n].is_empty());
            for (n, l) in layer.iter_mut().enumerate() {
                if wired[n] && *l > at {
                    *l += 1;
                }
            }
            for n in &here[most..] {
                layer[*n] = at + 1;
            }
        }
        at += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layers_of(pins: &[Pin], wires: &[(usize, usize)]) -> (Vec<usize>, Vec<bool>) {
        let nodes: Vec<Node> = pins
            .iter()
            .map(|pin| Node {
                pin: *pin,
                ..Node::default()
            })
            .collect();
        let wires: Vec<Wire> = wires
            .iter()
            .map(|(from, to)| Wire {
                from: *from,
                to: *to,
                ..Wire::default()
            })
            .collect();
        let wired: Vec<bool> = (0..nodes.len())
            .map(|n| wires.iter().any(|w| w.from == n || w.to == n))
            .collect();
        let turned = turned(&nodes, &wires, &wired);
        (layers(&nodes, &wires, &wired, &turned), turned)
    }

    #[test]
    fn a_node_comes_after_all_that_lead_to_it() {
        let (layers, turned) = layers_of(&[Pin::Free; 4], &[(0, 1), (1, 2), (0, 2), (2, 3)]);
        assert_eq!(layers, vec![0, 1, 2, 3]);
        assert!(turned.iter().all(|t| !t));
    }

    #[test]
    fn a_circle_is_opened_at_one_wire() {
        let (layers, turned) = layers_of(&[Pin::Free; 3], &[(0, 1), (1, 2), (2, 0)]);
        assert_eq!(layers, vec![0, 1, 2]);
        assert_eq!(turned, vec![false, false, true]);
    }

    #[test]
    fn pinned_nodes_stay_at_their_ends_even_against_a_wire() {
        let pins = [Pin::Last, Pin::Free, Pin::Free, Pin::First];
        let (layers, turned) = layers_of(&pins, &[(0, 1), (1, 2), (1, 3), (3, 1)]);
        assert_eq!(layers[3], 0);
        assert!(layers[0] > layers[2] && layers[0] > layers[1]);
        assert_eq!(turned, vec![true, false, true, false]);
    }

    #[test]
    fn a_beginning_moves_close_to_what_it_leads_to() {
        // 4 leads only to 3, which is late.
        let (layers, _) = layers_of(&[Pin::Free; 5], &[(0, 1), (1, 2), (2, 3), (4, 3)]);
        assert_eq!(layers[4], layers[3] - 1);
    }

    #[test]
    fn a_tower_becomes_a_block() {
        let wires: Vec<(usize, usize)> = (1..=40).map(|n| (0, n)).collect();
        let (layers, _) = layers_of(&[Pin::Free; 41], &wires);
        let tallest = (0..8).map(|l| layers.iter().filter(|x| **x == l).count()).max();
        assert!(tallest.is_some_and(|t| t <= 10), "{tallest:?}");
    }
}
