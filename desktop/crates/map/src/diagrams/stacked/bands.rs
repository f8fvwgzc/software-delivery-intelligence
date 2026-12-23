//! Where the things of a top-down diagram stand: people above everything, then one band for each
//! group, its things in rows of at most four. Groups with a single row share a band while they fit,
//! so a small diagram does not become a tower.

use std::collections::HashMap;

use crate::board::geometry::{Area, area};
use crate::layout::{Node, Spacing, Wire, layered};

const ROW_MOST: usize = 4;
const ROW_WIDEST: f32 = 900.;
const NODE_GAP: f32 = 40.;
/// What is seen of a wire on both sides of its words, together.
const BESIDE_WORDS: f32 = 32.;
/// Between two rows of a group: the wires between them run here.
const ROW_GAP: f32 = 60.;
/// Between two bands: long wires and their words run here.
const BAND_GAP: f32 = 100.;
const ACTOR_GAP: f32 = 84.;
const GROUP_GAP: f32 = 40.;
const BAND_WIDEST: f32 = 960.;
/// Around the things of a group, and above them, where its name is.
pub const PAD: f32 = 18.;
pub const PAD_TOP: f32 = 38.;

/// The order work mostly flows in, told by words in a group's name. A group with none of them comes
/// after what does the work and before what it talks to.
const ROLES: [&[&str]; 5] = [
    &["bootstrap", "config", "entry", "boot", "setup", "cli"],
    &["execution", "core", "runtime", "domain", "engine", "worker", "pipeline"],
    &["integration", "adapter", "client", "external", "vendor", "provider"],
    &[
        "monitor",
        "observ",
        "ui",
        "api",
        "http",
        "web",
        "interface",
        "frontend",
        "gateway",
    ],
    &[
        "state", "storage", "store", "persist", "history", "data", "database", "db",
    ],
];

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Member {
    pub w: f32,
    pub h: f32,
    pub group: Option<usize>,
    pub actor: bool,
    /// Stores come last: everything flows into them.
    pub store: bool,
}

/// A wire, as far as it matters for where things stand.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Link {
    pub from: usize,
    pub to: usize,
    /// How wide its words are, when it has any.
    pub label: Option<f32>,
}

/// What is laid out.
struct Kit<'a> {
    members: &'a [Member],
    links: &'a [Link],
    /// The widest words between two things, the lower number first: asked for again and again.
    words: HashMap<(usize, usize), f32>,
    /// What each thing is joined with.
    near: Vec<Vec<usize>>,
}

impl<'a> Kit<'a> {
    fn new(members: &'a [Member], links: &'a [Link]) -> Self {
        let mut words: HashMap<(usize, usize), f32> = HashMap::new();
        let mut near = vec![Vec::new(); members.len()];
        for link in links.iter().filter(|l| l.from != l.to) {
            near[link.from].push(link.to);
            near[link.to].push(link.from);
            if let Some(width) = link.label {
                let widest = words
                    .entry((link.from.min(link.to), link.from.max(link.to)))
                    .or_default();
                *widest = widest.max(width);
            }
        }
        Self {
            members,
            links,
            words,
            near,
        }
    }

    /// Between two neighbours: the words of a wire between them have to fit.
    fn gap(&self, left: usize, right: usize) -> f32 {
        let words = self.words.get(&(left.min(right), left.max(right)));
        words.map_or(NODE_GAP, |width| NODE_GAP.max(width + BESIDE_WORDS))
    }

    fn width(&self, row: &[usize]) -> f32 {
        let gaps: f32 = row.windows(2).map(|pair| self.gap(pair[0], pair[1])).sum();
        row.iter().map(|ix| self.members[*ix].w).sum::<f32>() + gaps
    }
}

/// Things beside each other, from left to right.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub nodes: Vec<usize>,
    pub y: f32,
    pub h: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bands {
    pub areas: Vec<Area>,
    /// Around the things of each group; none for a group without any.
    pub groups: Vec<Option<Area>>,
    pub rows: Vec<Row>,
}

/// The rows of one group, or of the things in none.
#[derive(Debug, Clone, PartialEq)]
struct Cell {
    group: Option<usize>,
    rows: Vec<Vec<usize>>,
}

/// Cells beside each other.
struct Band {
    cells: Vec<Cell>,
    actors: bool,
}

fn role(name: &str) -> Option<usize> {
    let name = name.to_lowercase();
    ROLES
        .iter()
        .position(|words| words.iter().any(|word| name.contains(word)))
}

/// What sends comes before what gets. Where groups send to each other in a circle, or not at all,
/// those that people use come first, and then their names decide.
fn group_order(names: &[String], kit: &Kit) -> Vec<usize> {
    let Kit { members, links, .. } = kit;
    let mut order: Vec<usize> = (0..names.len()).collect();
    // Twice the role, so that "none" fits between two of them.
    order.sort_by_key(|g| {
        let used = |l: &&Link| members[l.from].actor && members[l.to].group == Some(*g);
        let people = links.iter().filter(used).count();
        (std::cmp::Reverse(people), role(&names[*g]).map_or(5, |role| role * 2))
    });
    let sends = |a: usize, b: usize| {
        let between = |from: usize, to: usize| {
            let is = |ix: usize, group: usize| members[ix].group == Some(group);
            links.iter().filter(|l| is(l.from, from) && is(l.to, to)).count()
        };
        between(a, b) > between(b, a)
    };
    let mut done: Vec<usize> = Vec::new();
    while !order.is_empty() {
        let waits = |g: usize| order.iter().any(|other| *other != g && sends(*other, g));
        let next = order.iter().position(|g| !waits(*g)).unwrap_or(0);
        done.push(order.remove(next));
    }
    done
}

/// What sends comes first, and callers stay near what they call.
fn reading_order(ids: &[usize], kit: &Kit) -> Vec<usize> {
    let nodes = vec![
        Node {
            w: 1.,
            h: 1.,
            ..Node::default()
        };
        ids.len()
    ];
    let at = |ix: usize| ids.iter().position(|id| *id == ix);
    let own: Vec<Wire> = kit
        .links
        .iter()
        .filter_map(|link| {
            Some(Wire {
                from: at(link.from)?,
                to: at(link.to)?,
                ..Wire::default()
            })
        })
        .collect();
    let even = Spacing {
        layer: 1.,
        node: 1.,
        lane: 1.,
        pin: 0.,
    };
    let laid = layered(&nodes, &own, &even);
    let wired = |at: usize| own.iter().any(|w| w.from == at || w.to == at);
    let mut order: Vec<usize> = (0..ids.len()).collect();
    order.sort_by(|a, b| {
        let key = |at: usize| (kit.members[ids[at]].store, !wired(at));
        let (left, right) = (laid.areas[*a], laid.areas[*b]);
        key(*a)
            .cmp(&key(*b))
            .then(left.x.total_cmp(&right.x))
            .then(left.y.total_cmp(&right.y))
    });
    order.into_iter().map(|at| ids[at]).collect()
}

fn wrapped(ids: &[usize], kit: &Kit) -> Vec<Vec<usize>> {
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for ix in ids {
        let fits = rows
            .last()
            .is_some_and(|row| row.len() < ROW_MOST && kit.width(row) + NODE_GAP + kit.members[*ix].w <= ROW_WIDEST);
        match rows.last_mut() {
            Some(row) if fits => row.push(*ix),
            _ => rows.push(vec![*ix]),
        }
    }
    rows
}

impl Cell {
    fn width(&self, kit: &Kit) -> f32 {
        let widest = self.rows.iter().map(|row| kit.width(row)).fold(0., f32::max);
        widest + if self.group.is_some() { PAD * 2. } else { 0. }
    }
}

impl Band {
    fn width(&self, kit: &Kit) -> f32 {
        let gaps = self.cells.len().saturating_sub(1) as f32 * GROUP_GAP;
        self.cells.iter().map(|cell| cell.width(kit)).sum::<f32>() + gaps
    }
}

fn plan(names: &[String], kit: &Kit) -> Vec<Band> {
    let Kit { members, links, .. } = kit;
    let of = |wanted: &dyn Fn(&Member) -> bool| -> Vec<usize> {
        (0..members.len()).filter(|ix| wanted(&members[*ix])).collect()
    };
    let mut bands = Vec::new();
    let actors = of(&|m| m.actor && m.group.is_none());
    if !actors.is_empty() {
        bands.push(Band {
            cells: vec![Cell {
                group: None,
                rows: wrapped(&actors, kit),
            }],
            actors: true,
        });
    }
    // What is in no group stands before them when it uses something, and after them when it is only
    // used: somebody else's system, mostly.
    let uses = |ix: &usize| links.iter().any(|l| l.from == *ix) || !links.iter().any(|l| l.to == *ix);
    let (first, last): (Vec<usize>, Vec<usize>) = of(&|m| !m.actor && m.group.is_none()).into_iter().partition(uses);
    let band_of = |ids: &[usize]| Band {
        cells: vec![Cell {
            group: None,
            rows: wrapped(&reading_order(ids, kit), kit),
        }],
        actors: false,
    };
    if !first.is_empty() {
        bands.push(band_of(&first));
    }
    for group in group_order(names, kit) {
        let ids = of(&|m| m.group == Some(group));
        if ids.is_empty() {
            continue;
        }
        let cell = Cell {
            group: Some(group),
            rows: wrapped(&reading_order(&ids, kit), kit),
        };
        let shares = bands.last().is_some_and(|band| {
            let low = |c: &Cell| c.group.is_some() && c.rows.len() == 1;
            low(&cell) && band.cells.iter().all(low) && band.width(kit) + GROUP_GAP + cell.width(kit) <= BAND_WIDEST
        });
        match bands.last_mut() {
            Some(band) if shares => band.cells.push(cell),
            _ => bands.push(Band {
                cells: vec![cell],
                actors: false,
            }),
        }
    }
    if !last.is_empty() {
        bands.push(band_of(&last));
    }
    bands
}

fn placed(bands: &[Band], kit: &Kit, groups: usize) -> Bands {
    let members = kit.members;
    let axis = bands.iter().map(|band| band.width(kit)).fold(0., f32::max) / 2.;
    let mut out = Bands {
        areas: vec![Area::default(); members.len()],
        groups: vec![None; groups],
        rows: Vec::new(),
    };
    let mut top = 0.;
    for band in bands {
        let mut left = axis - band.width(kit) / 2.;
        let grouped = band.cells.iter().any(|cell| cell.group.is_some());
        let mut y = top + if grouped { PAD_TOP } else { 0. };
        // Cells that share a band have one row each, and it is the same row for the wires.
        for at in 0..band.cells.iter().map(|cell| cell.rows.len()).max().unwrap_or(0) {
            let nodes: Vec<usize> = band
                .cells
                .iter()
                .filter_map(|cell| cell.rows.get(at))
                .flatten()
                .copied()
                .collect();
            let h = nodes.iter().map(|ix| members[*ix].h).fold(0., f32::max);
            let mut cell_left = left;
            for cell in &band.cells {
                let wide = cell.width(kit);
                let Some(row) = cell.rows.get(at) else { continue };
                let mut x = cell_left + (wide - kit.width(row)) / 2.;
                for (at, ix) in row.iter().enumerate() {
                    let size = members[*ix];
                    out.areas[*ix] = area(x, y + (h - size.h) / 2., size.w, size.h);
                    x += size.w + row.get(at + 1).map_or(0., |next| kit.gap(*ix, *next));
                }
                cell_left += wide + GROUP_GAP;
            }
            out.rows.push(Row { nodes, y, h });
            y += h + ROW_GAP;
        }
        let bottom = y - ROW_GAP + if grouped { PAD } else { 0. };
        for cell in &band.cells {
            let wide = cell.width(kit);
            if let Some(group) = cell.group {
                out.groups[group] = Some(area(left, top, wide, bottom - top));
            }
            left += wide + GROUP_GAP;
        }
        top = bottom + if band.actors { ACTOR_GAP } else { BAND_GAP };
    }
    out
}

/// Brings the things of every row nearer to what they are joined with: going down each row follows
/// the rows above it, going up those below. One row at a time, else two rows would swap for ever.
fn settled(bands: &mut [Band], kit: &Kit, groups: usize) -> Bands {
    let mut out = placed(bands, kit, groups);
    let mut spots: Vec<(usize, usize, usize)> = Vec::new();
    for (b, band) in bands.iter().enumerate() {
        for (c, cell) in band.cells.iter().enumerate() {
            spots.extend((0..cell.rows.len()).map(|r| (b, c, r)));
        }
    }
    for down in [true, false, true] {
        for at in 0..spots.len() {
            let (b, c, r) = spots[if down { at } else { spots.len() - 1 - at }];
            let wanted = |ix: usize| {
                let here = out.areas[ix].center();
                let others = kit.near[ix].iter().map(|other| out.areas[*other].center());
                let before: Vec<f32> = others
                    .filter(|o| if down { o.y < here.y } else { o.y > here.y })
                    .map(|o| o.x)
                    .collect();
                if before.is_empty() {
                    here.x
                } else {
                    before.iter().sum::<f32>() / before.len() as f32
                }
            };
            let mut row: Vec<(f32, usize)> = bands[b].cells[c].rows[r].iter().map(|ix| (wanted(*ix), *ix)).collect();
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            bands[b].cells[c].rows[r] = row.into_iter().map(|(_, ix)| ix).collect();
            out = placed(bands, kit, groups);
        }
    }
    out
}

/// `names` are those of the groups.
pub fn bands(members: &[Member], names: &[String], links: &[Link]) -> Bands {
    let kit = Kit::new(members, links);
    settled(&mut plan(names, &kit), &kit, names.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(group: Option<usize>) -> Member {
        Member {
            w: 160.,
            h: 48.,
            group,
            ..Member::default()
        }
    }

    fn links(ends: &[(usize, usize)]) -> Vec<Link> {
        let link = |(from, to): &(usize, usize)| Link {
            from: *from,
            to: *to,
            label: None,
        };
        ends.iter().map(link).collect()
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| (*n).to_owned()).collect()
    }

    #[test]
    fn without_wires_the_names_of_groups_say_their_order() {
        let names = names(&["Database", "Something", "Core", "Entry points"]);
        assert_eq!(group_order(&names, &Kit::new(&[], &[])), [3, 2, 1, 0]);
    }

    #[test]
    fn what_is_only_used_stands_under_the_groups() {
        let members = [member(None), member(Some(0)), member(None)];
        let laid = bands(&members, &names(&["Core"]), &links(&[(1, 0), (2, 1)]));
        let y = |ix: usize| laid.areas[ix].y;
        assert!(y(2) < y(1) && y(1) < y(0));
    }

    #[test]
    fn groups_go_by_who_sends() {
        let members = [member(Some(0)), member(Some(1)), member(Some(2))];
        let names = names(&["one", "two", "three"]);
        let order = |ends: &[(usize, usize)]| group_order(&names, &Kit::new(&members, &links(ends)));
        assert_eq!(order(&[(2, 1), (1, 0)]), [2, 1, 0]);
        // Two that send to each other still get a place.
        assert_eq!(order(&[(0, 1), (1, 2), (2, 0)]).len(), 3);
    }

    #[test]
    fn a_long_group_becomes_rows_and_stores_come_last() {
        let mut members = vec![member(Some(0)); 6];
        members[0].store = true;
        let laid = bands(&members, &names(&["Core"]), &links(&[(1, 0), (1, 2)]));
        assert_eq!(laid.rows.iter().map(|r| r.nodes.len()).collect::<Vec<_>>(), [4, 2]);
        assert!(laid.rows[1].nodes.contains(&0));
        let room = laid.groups[0].unwrap();
        assert!(laid.areas.iter().all(|a| room.contains(a.center())));
        for (ix, a) in laid.areas.iter().enumerate() {
            assert!(laid.areas[ix + 1..].iter().all(|b| !a.overlaps(b)));
        }
    }

    #[test]
    fn small_groups_share_a_band_and_people_stand_above() {
        let mut members = vec![member(Some(0)), member(Some(0)), member(Some(1)), member(None)];
        members[3].actor = true;
        let laid = bands(&members, &names(&["one", "two"]), &[]);
        assert_eq!(laid.rows.len(), 2);
        assert_eq!(laid.rows[0].nodes, [3]);
        let (one, two) = (laid.groups[0].unwrap(), laid.groups[1].unwrap());
        assert_eq!(one.y, two.y);
        assert!(!one.overlaps(&two));
    }

    #[test]
    fn neighbours_leave_room_for_the_words_between_them() {
        let link = Link {
            from: 0,
            to: 1,
            label: Some(90.),
        };
        let laid = bands(&[member(Some(0)), member(Some(0))], &names(&["Core"]), &[link]);
        let (left, right) = (&laid.areas[0], &laid.areas[1]);
        assert_eq!(right.x - left.right(), 90. + BESIDE_WORDS);
    }

    #[test]
    fn a_thing_stands_under_what_it_is_joined_with() {
        let members = vec![
            member(Some(0)),
            member(Some(0)),
            member(Some(1)),
            member(Some(1)),
            member(Some(0)),
            member(Some(0)),
            member(Some(0)),
        ];
        let laid = bands(&members, &names(&["core", "store"]), &links(&[(0, 3), (1, 2)]));
        let x = |ix: usize| laid.areas[ix].x;
        assert_eq!(x(0) < x(1), x(3) < x(2));
    }
}
