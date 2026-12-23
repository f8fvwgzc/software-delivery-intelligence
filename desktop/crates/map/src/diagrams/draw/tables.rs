//! Tables with their columns. A relation leaves from the column that holds the key and goes to the
//! column it means, so one can follow it with the finger.

use super::flow::rooms;
use super::{Ends, LABEL_HIGH, NAME, SMALL, group, label, thing, wire};
use crate::board::geometry::{Area, pt};
use crate::board::scene::{Align, Ink, Mark, Scene, Tip, rule, words};
use crate::board::text::{Face, Letters, Ruler, face};
use crate::diagrams::chart::{Chart, Join, Many, Thing};
use crate::diagrams::columns::Column;
use crate::diagrams::stacked::{PAD, PAD_TOP};
use crate::layout::{Node, Spacing, Wire, layered};

const COLUMN: Face = face(Letters::Mono, 11.);
const KEY: Face = face(Letters::Medium, 9.);

const HEAD: f32 = 32.;
const ROW: f32 = 21.;
const FOOT: f32 = 5.;
const SIDE: f32 = 12.;
/// Where PK and FK stand.
const KEYS: f32 = 22.;
/// Between a column and its type.
const GAP: f32 = 20.;
const NARROWEST: f32 = 160.;
const WIDEST: f32 = 300.;

const SPACING: Spacing = Spacing {
    layer: 70.,
    node: 28.,
    lane: PAD + PAD_TOP + 28.,
    pin: 0.,
};

struct Table {
    w: f32,
    h: f32,
    /// What is under the columns: how many are not listed.
    rest: Option<String>,
}

fn rest(of: &Thing) -> Option<String> {
    let columns = &of.columns;
    match (columns.list.is_empty(), columns.more, columns.count) {
        (true, _, Some(count)) => Some(format!("{count} columns")),
        (true, _, None) => None,
        (false, 0, _) => None,
        (false, more, _) => Some(format!("{more} more")),
    }
}

fn measured(of: &Thing, ruler: &Ruler) -> Table {
    let rest = rest(of);
    let row = |c: &Column| KEYS + ruler.width(&c.name, COLUMN) + GAP + ruler.width(&c.kind, SMALL);
    let widest = of
        .columns
        .list
        .iter()
        .map(row)
        .fold(ruler.width(&of.name, NAME), f32::max);
    let rows = of.columns.list.len() + usize::from(rest.is_some());
    Table {
        w: (widest + SIDE * 2.).ceil().clamp(NARROWEST, WIDEST),
        h: HEAD + rows as f32 * ROW + if rows > 0 { FOOT } else { 0. },
        rest,
    }
}

/// The middle of a column's row, from the top of its table.
fn row(at: usize) -> f32 {
    HEAD + ROW * (at as f32 + 0.5) + 1.
}

/// The column that holds the key of a relation: the one it is named after, else the one that points
/// at the other table.
fn holder(join: &Join, from: &Thing, to: &Thing) -> Option<usize> {
    let list = &from.columns.list;
    let points = |c: &Column| {
        let table = c.points.as_deref().and_then(|p| p.split('.').next());
        table.is_some_and(|table| !table.is_empty() && table == to.name)
    };
    list.iter()
        .position(|c| c.name == join.label)
        .or_else(|| list.iter().position(points))
}

/// The column it means: the one that is named, else the key.
fn meant(holder: Option<&Column>, to: &Thing) -> Option<usize> {
    let named = holder.and_then(|c| c.points.as_deref()).and_then(|p| p.split_once('.'));
    let list = &to.columns.list;
    let named = named.and_then(|(_, column)| list.iter().position(|c| c.name == column));
    named.or_else(|| list.iter().position(|c| c.key))
}

fn tip(many: Many) -> Tip {
    match many {
        Many::One => Tip::One,
        Many::Many => Tip::Many,
    }
}

pub fn draw(chart: &Chart, ruler: &Ruler, scene: &mut Scene) {
    let tables: Vec<Table> = chart.things.iter().map(|t| measured(t, ruler)).collect();
    let nodes: Vec<Node> = chart
        .things
        .iter()
        .zip(&tables)
        .map(|(of, table)| Node {
            w: table.w,
            h: table.h,
            lane: of.group.map_or(0, |g| g + 1),
            ..Node::default()
        })
        .collect();
    let mut joins = chart.joins.clone();
    let wires: Vec<Wire> = joins
        .iter_mut()
        .map(|join| {
            let (from, to) = (&chart.things[join.from], &chart.things[join.to]);
            let holder = holder(join, from, to);
            let column = holder.map(|at| &from.columns.list[at]);
            // The wire begins at that very column: its name need not be said twice.
            if column.is_some_and(|c| c.name == join.label) {
                join.label.clear();
            }
            Wire {
                from: join.from,
                to: join.to,
                label: label(join, ruler).map(|(_, width)| (width, LABEL_HIGH)),
                out: Some(holder.map_or(HEAD / 2., row)),
                into: Some(meant(column, to).map_or(HEAD / 2., row)),
            }
        })
        .collect();
    let laid = layered(&nodes, &wires, &SPACING);
    for (of, room) in chart.groups.iter().zip(rooms(chart, &laid.areas)) {
        if let Some(room) = room {
            group(scene, &of.name, room, ruler);
        }
    }
    for (ix, (join, route)) in joins.iter().zip(laid.routes).enumerate() {
        let (from, to) = join.ends.unwrap_or((Many::Many, Many::One));
        let ends = Ends {
            tail: tip(from),
            head: tip(to),
        };
        wire(scene, ix, join, route, ends, ruler);
    }
    for (ix, ((of, table), place)) in chart.things.iter().zip(&tables).zip(&laid.areas).enumerate() {
        let (marks, cut) = marks(of, table, *place, ruler);
        thing(scene, ix, of, *place, cut, marks);
    }
}

fn marks(of: &Thing, table: &Table, a: Area, ruler: &Ruler) -> (Vec<Mark>, bool) {
    let (left, right) = (a.x + SIDE, a.right() - SIDE);
    let name = ruler.fit(&of.name, NAME, right - left);
    let cut = name != of.name;
    let mut marks = vec![
        Mark::Box {
            area: a,
            radius: 9.,
            fill: Some(Ink::Ground),
            line: Some(Ink::Edge),
        },
        words(name, pt(left, a.y + HEAD / 2.), Align::Left, NAME, Ink::Text),
    ];
    if !of.columns.list.is_empty() || table.rest.is_some() {
        marks.push(rule(pt(a.x, a.y + HEAD), pt(a.right(), a.y + HEAD), Ink::Hairline));
    }
    // Only when a column is a key do all of them move to the right for it.
    let keys = of.columns.list.iter().any(|c| c.key || c.points.is_some());
    let from = left + if keys { KEYS } else { 0. };
    for (at, column) in of.columns.list.iter().enumerate() {
        let y = a.y + row(at);
        let key = if column.key {
            "PK"
        } else if column.points.is_some() {
            "FK"
        } else {
            ""
        };
        if !key.is_empty() {
            marks.push(words(key, pt(left, y), Align::Left, KEY, Ink::Dim));
        }
        // The type gives way first, then the name.
        let kind = ruler.width(&column.kind, SMALL).min(44.);
        let room = right - from - if column.kind.is_empty() { 0. } else { kind + GAP };
        let name = ruler.fit(&column.name, COLUMN, room);
        let room = right - from - ruler.width(&name, COLUMN) - GAP;
        marks.push(words(name, pt(from, y), Align::Left, COLUMN, Ink::Text));
        if !column.kind.is_empty() {
            let kind = ruler.fit(&column.kind, SMALL, room);
            marks.push(words(kind, pt(right, y), Align::Right, SMALL, Ink::Dim));
        }
    }
    if let Some(rest) = &table.rest {
        let y = a.y + row(of.columns.list.len());
        marks.push(words(rest.clone(), pt(from, y), Align::Left, SMALL, Ink::Dim));
    }
    (marks, cut)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagrams::columns::columns;

    fn table(name: &str, described: &str) -> Thing {
        Thing {
            id: name.into(),
            name: name.into(),
            columns: columns(described, ""),
            ..Thing::default()
        }
    }

    #[test]
    fn a_relation_goes_from_the_key_to_the_column_it_means() {
        let charges = table(
            "charges",
            "id uuid PK\namount bigint\nmerchant uuid FK → merchants.code",
        );
        let merchants = table("merchants", "id uuid PK\ncode text UNIQUE");
        let join = Join {
            label: "references".into(),
            ..Join::default()
        };
        let from = holder(&join, &charges, &merchants);
        assert_eq!(from, Some(2));
        assert_eq!(meant(from.map(|at| &charges.columns.list[at]), &merchants), Some(1));
        assert_eq!(meant(None, &merchants), Some(0));
        let named = Join {
            label: "amount".into(),
            ..Join::default()
        };
        assert_eq!(holder(&named, &charges, &merchants), Some(1));
    }

    #[test]
    fn a_table_says_what_it_does_not_list() {
        assert_eq!(rest(&table("a", "id uuid\n(+4 more)")).as_deref(), Some("4 more"));
        let mut only = table("a", "");
        assert_eq!(rest(&only), None);
        only.columns.count = Some(17);
        assert_eq!(rest(&only).as_deref(), Some("17 columns"));
    }

    #[test]
    fn a_long_column_never_runs_into_its_type() {
        let ruler = Ruler::even();
        let of = table(
            "a",
            "a_column_with_a_name_nobody_would_write_in_one_line character varying(255) PK",
        );
        let size = measured(&of, &ruler);
        let (marks, _) = marks(
            &of,
            &size,
            Area {
                x: 0.,
                y: 0.,
                w: size.w,
                h: size.h,
            },
            &ruler,
        );
        let mut ends = Vec::new();
        for mark in &marks {
            if let Mark::Text {
                text, at, align, face, ..
            } = mark
                && at.y > HEAD
            {
                let wide = ruler.width(text, *face);
                ends.push(if *align == Align::Right {
                    (at.x - wide, at.x)
                } else {
                    (at.x, at.x + wide)
                });
            }
        }
        ends.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(ends.len(), 3);
        assert!(ends.windows(2).all(|pair| pair[0].1 < pair[1].0), "{ends:?}");
    }
}
