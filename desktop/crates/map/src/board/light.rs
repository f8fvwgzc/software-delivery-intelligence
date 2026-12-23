//! What stands out and what steps back: the colours of a drawing while something in it is selected.

use gpui::Hsla;
use sdi_ui::theme::Palette;

use super::scene::{Ink, Owner, Scene};

/// How a node or a wire is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Plain,
    /// The selected node.
    Chosen,
    /// What touches it.
    Near,
    /// The pointer is on it.
    Under,
    Faded,
    /// The frame of a group around what stands out and what fades: its line steps back, its name can
    /// still be read.
    Behind,
}

/// Which nodes and wires stand out. None of it is in the drawing, so selecting lays nothing out again.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lights {
    chosen: Option<usize>,
    under: Option<usize>,
    /// Nodes that stay lit; `None` while nothing is selected and everything is plain.
    lit: Option<Vec<bool>>,
}

impl Lights {
    /// `kept` stays lit besides the neighbours of the chosen node: what a change to it reaches.
    pub fn new(scene: &Scene, chosen: Option<usize>, under: Option<usize>, kept: &[usize]) -> Self {
        let lit = chosen.map(|node| {
            let mut near = scene.near(node);
            for ix in kept {
                if let Some(spot) = near.get_mut(*ix) {
                    *spot = true;
                }
            }
            near
        });
        Self { chosen, under, lit }
    }

    pub fn of(&self, owner: Owner, scene: &Scene) -> Light {
        match owner {
            Owner::Ground if self.chosen.is_some() => Light::Behind,
            Owner::Ground => Light::Plain,
            Owner::Node(node) => match &self.lit {
                _ if self.chosen == Some(node) => Light::Chosen,
                Some(lit) if lit.get(node).copied().unwrap_or_default() => Light::Near,
                Some(_) => Light::Faded,
                None if self.under == Some(node) => Light::Under,
                None => Light::Plain,
            },
            Owner::Wire(wire) => {
                let touches = |node: Option<usize>| {
                    let link = scene.links.get(wire);
                    node.is_some_and(|node| link.is_some_and(|l| l.from == node || l.to == node))
                };
                match self.chosen {
                    Some(_) if touches(self.chosen) => Light::Near,
                    Some(_) => Light::Faded,
                    None if touches(self.under) => Light::Under,
                    None => Light::Plain,
                }
            }
        }
    }
}

/// `over` at `share` on `ground`, without letting what is under it show through: wires that lie on
/// each other would add up.
fn mixed(ground: Hsla, over: Hsla, share: f32) -> Hsla {
    ground.blend(Hsla {
        a: over.a * share,
        ..over
    })
}

pub fn tint(ink: Ink, light: Light, p: &Palette) -> Hsla {
    let ground = p.window;
    let grey = |share: f32| mixed(ground, p.ink, share);
    let color = match (ink, light) {
        (Ink::Ground, _) => return ground,
        (Ink::Edge, Light::Chosen) => p.accent,
        (Ink::Edge, Light::Near | Light::Under) => grey(0.45),
        (Ink::Edge, _) => grey(if p.dark { 0.24 } else { 0.18 }),
        (Ink::Wire, Light::Near) => p.accent,
        (Ink::Wire, Light::Under) => grey(0.7),
        (Ink::Wire, _) => grey(if p.dark { 0.36 } else { 0.3 }),
        (Ink::Hairline, _) => p.line_strong,
        (Ink::Text, _) => p.ink,
        (Ink::Dim, _) => p.dim,
        (Ink::Accent, _) => p.accent,
    };
    let share = match (light, ink) {
        (Light::Faded, _) => 0.38,
        (Light::Behind, Ink::Edge | Ink::Hairline) => 0.5,
        _ => return color,
    };
    mixed(ground, color, share)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::geometry::Area;
    use crate::board::scene::{Link, Node};

    fn scene() -> Scene {
        let node = |id: &'static str| Node {
            id: id.into(),
            area: Area::default(),
            tip: None,
        };
        Scene {
            nodes: vec![node("a"), node("b"), node("c")],
            links: vec![Link { from: 0, to: 1 }, Link { from: 1, to: 2 }],
            ..Scene::default()
        }
    }

    #[test]
    fn the_chosen_node_and_its_neighbours_stand_out() {
        let scene = scene();
        let lights = Lights::new(&scene, Some(0), Some(2), &[]);
        let nodes = [0, 1, 2].map(|n| lights.of(Owner::Node(n), &scene));
        assert_eq!(nodes, [Light::Chosen, Light::Near, Light::Faded]);
        let wires = [0, 1].map(|w| lights.of(Owner::Wire(w), &scene));
        assert_eq!(wires, [Light::Near, Light::Faded]);
        assert_eq!(lights.of(Owner::Ground, &scene), Light::Behind);
        let kept = Lights::new(&scene, Some(0), None, &[2]);
        assert_eq!(kept.of(Owner::Node(2), &scene), Light::Near);
    }

    #[test]
    fn nothing_fades_while_nothing_is_chosen() {
        let scene = scene();
        let lights = Lights::new(&scene, None, Some(1), &[]);
        assert_eq!(lights.of(Owner::Node(0), &scene), Light::Plain);
        assert_eq!(lights.of(Owner::Node(1), &scene), Light::Under);
        assert_eq!(lights.of(Owner::Wire(0), &scene), Light::Under);
    }

    #[test]
    fn lines_are_opaque_so_that_wires_on_each_other_do_not_darken() {
        for p in [Palette::light(), Palette::dark()] {
            for ink in [Ink::Edge, Ink::Wire, Ink::Text, Ink::Dim, Ink::Accent] {
                for light in [Light::Plain, Light::Near, Light::Faded] {
                    assert!(tint(ink, light, &p).a > 0.99);
                }
            }
        }
    }
}
