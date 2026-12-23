//! Table diagrams: tables with their columns, and how many rows of one belong to a row of the other.

use super::super::chart::{Chart, Join, Many, Role, Sort, Way};
use super::super::columns::Column;
use super::scan::{Cast, Scan, plain};
use super::{Line, Trouble};

const LEFT: [(&str, Many); 4] = [
    ("|o", Many::One),
    ("||", Many::One),
    ("}o", Many::Many),
    ("}|", Many::Many),
];
const RIGHT: [(&str, Many); 4] = [
    ("o|", Many::One),
    ("||", Many::One),
    ("o{", Many::Many),
    ("|{", Many::Many),
];

pub fn read(lines: &[Line]) -> Result<Chart, Trouble> {
    let mut cast = Cast::default();
    let mut joins = Vec::new();
    // The table whose columns are being read, and where it began.
    let mut open: Option<(usize, usize)> = None;
    let mut paths: Vec<(&str, &str)> = Vec::new();
    for (number, line) in lines {
        if let Some(comment) = line.strip_prefix("%%") {
            paths.extend(comment.split_once(':').map(|(name, path)| (name.trim(), path.trim())));
            continue;
        }
        if let Some((table, _)) = open {
            if *line == "}" {
                open = None;
            } else {
                let column = column(line).ok_or_else(|| Trouble::at(*number, "A column is written as “type name”."))?;
                cast.things[table].columns.list.push(column);
            }
            continue;
        }
        let mut scan = Scan::new(line);
        let table =
            table(&mut scan, &mut cast).ok_or_else(|| Trouble::at(*number, format!("“{line}” is not understood.")))?;
        scan.space();
        if scan.rest.is_empty() {
            continue;
        }
        if scan.eat("{") {
            scan.space();
            if !scan.eat("}") {
                open = Some((table, *number));
            }
            continue;
        }
        let join = relation(table, &mut scan, &mut cast)
            .ok_or_else(|| Trouble::at(*number, format!("“{}” is no relation between two tables.", scan.rest)))?;
        joins.push(join);
    }
    if let Some((table, number)) = open {
        let name = &cast.things[table].name;
        return Err(Trouble::at(
            number,
            format!("The columns of “{name}” have no closing bracket."),
        ));
    }
    for (name, path) in paths {
        if let Some(ix) = cast.known(name) {
            cast.things[ix].path = path.to_owned();
        }
    }
    Ok(Chart {
        way: Way::Tables,
        things: cast.things,
        groups: Vec::new(),
        joins,
        // Which file shows a relation is not in this kind of source.
        proven: false,
    })
}

fn table(scan: &mut Scan, cast: &mut Cast) -> Option<usize> {
    scan.space();
    let id = if scan.eat("\"") { scan.until("\"")? } else { scan.name() };
    if id.is_empty() {
        return None;
    }
    let ix = cast.get(id, Sort::Table);
    if scan.eat("[") {
        cast.things[ix].name = plain(scan.words("]")?).0;
    }
    Some(ix)
}

/// `type name PK, FK "not null"`
fn column(line: &str) -> Option<Column> {
    let (line, comment) = line.split_once('"').unwrap_or((line, ""));
    let mut words = line
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|w| !w.is_empty());
    let (kind, name) = (words.next()?, words.next()?);
    let marks: Vec<&str> = words.collect();
    let comment = comment.to_lowercase();
    Some(Column {
        name: name.to_owned(),
        kind: kind.to_owned(),
        key: marks.contains(&"PK"),
        points: marks.contains(&"FK").then(String::new),
        required: comment.contains("not null"),
        unique: marks.contains(&"UK") || comment.contains("unique"),
    })
}

/// `}o--|| parent : words`. The side with many rows holds the key, so the wire begins there.
fn relation(left: usize, scan: &mut Scan, cast: &mut Cast) -> Option<Join> {
    let (_, from) = LEFT.iter().find(|(token, _)| scan.eat(token))?;
    let dashed = scan.eat("..");
    if !dashed && !scan.eat("--") {
        return None;
    }
    let (_, to) = RIGHT.iter().find(|(token, _)| scan.eat(token))?;
    let right = table(scan, cast)?;
    scan.space();
    let label = if scan.eat(":") {
        plain(scan.rest).0
    } else {
        String::new()
    };
    let turned = (*from, *to) == (Many::One, Many::Many);
    let ((a, a_many), (b, b_many)) = if turned {
        ((right, *to), (left, *from))
    } else {
        ((left, *from), (right, *to))
    };
    Some(Join {
        from: a,
        to: b,
        label,
        role: Role::Data,
        dashed,
        evidence: None,
        ends: Some((a_many, b_many)),
    })
}

#[cfg(test)]
mod tests {
    use super::super::read;
    use super::*;

    #[test]
    fn tables_with_columns_and_relations_are_read() {
        let chart = read(
            r#"erDiagram
    %% charges: crates/store/migrations/0001_init.sql
    charges {
        uuid id PK "not null"
        uuid merchant_id FK "not null"
        text reference UK
    }
    merchants["Merchants"] {
    }
    charges }o--|| merchants : merchant_id
    CUSTOMER ||..o{ charges : "pays with"
"#,
        );
        // An empty body closes on its own line.
        let chart = chart.unwrap();
        let charges = &chart.things[0];
        assert_eq!(charges.columns.list.len(), 3);
        assert!(charges.columns.list[0].key && charges.columns.list[0].required);
        assert_eq!(charges.columns.list[1].points.as_deref(), Some(""));
        assert!(charges.columns.list[2].unique);
        assert_eq!(charges.path, "crates/store/migrations/0001_init.sql");
        assert_eq!(chart.things[1].name, "Merchants");
        let joins: Vec<_> = chart
            .joins
            .iter()
            .map(|j| (j.from, j.to, j.label.as_str(), j.dashed, j.ends))
            .collect();
        let ends = Some((Many::Many, Many::One));
        assert_eq!(
            joins,
            [(0, 1, "merchant_id", false, ends), (0, 2, "pays with", true, ends)]
        );
    }

    #[test]
    fn mistakes_are_told_with_their_line() {
        for (source, line) in [
            ("erDiagram\n a -> b", Some(2)),
            ("erDiagram\n a {\n uuid\n }", Some(3)),
            ("erDiagram\n b\n a {\n uuid id", Some(3)),
        ] {
            assert_eq!(read(source).unwrap_err().line, line, "{source}");
        }
    }
}
