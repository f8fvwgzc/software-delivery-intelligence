//! Flowcharts: things in brackets whose form says what they are, joined by arrows, some in groups.

use super::super::chart::{Chart, Group, Join, Role, Sort, Way};
use super::scan::{Cast, Scan, decoded, evidence, plain};
use super::{Line, Trouble};

/// Brackets, longest first; what they mean in the service's own source, and in anybody's.
const BRACKETS: [(&str, &str, Sort, Sort); 13] = [
    ("(((", ")))", Sort::Part, Sort::Part),
    ("([", "])", Sort::Actor, Sort::Part),
    ("[[", "]]", Sort::Infra, Sort::Part),
    ("[(", ")]", Sort::Store, Sort::Store),
    ("((", "))", Sort::Part, Sort::Part),
    ("{{", "}}", Sort::Job, Sort::Part),
    ("[/", "/]", Sort::Queue, Sort::Part),
    ("[\\", "\\]", Sort::Part, Sort::Part),
    ("[", "]", Sort::Part, Sort::Part),
    ("(", ")", Sort::Part, Sort::Part),
    ("{", "}", Sort::Choice, Sort::Choice),
    (">", "]", Sort::External, Sort::Part),
    ("@{", "}", Sort::Part, Sort::Part),
];

/// Only about how it looks, or how a browser behaves.
const SKIPPED: [&str; 7] = [
    "classDef",
    "class",
    "style",
    "linkStyle",
    "direction",
    "accTitle",
    "accDescr",
];

struct Reader<'a> {
    ours: bool,
    cast: Cast,
    groups: Vec<Group>,
    /// Groups that are open, the inner one last.
    open: Vec<usize>,
    joins: Vec<Join>,
    proof: Option<Option<String>>,
    lines: &'a [Line<'a>],
}

struct Arrow {
    label: String,
    dashed: bool,
    /// Only keeps things apart in the source.
    hidden: bool,
}

pub fn read(direction: &str, lines: &[Line], ours: bool) -> Result<Chart, Trouble> {
    let mut reader = Reader {
        ours,
        cast: Cast::default(),
        groups: Vec::new(),
        open: Vec::new(),
        joins: Vec::new(),
        proof: None,
        lines,
    };
    for (number, line) in reader.lines {
        reader.line(*number, line)?;
    }
    if let Some(group) = reader.open.last() {
        let name = &reader.groups[*group].name;
        return Err(Trouble {
            line: None,
            words: format!("The subgraph “{name}” has no end."),
        });
    }
    let way = match direction {
        "LR" | "RL" => Way::Right,
        _ => Way::Down,
    };
    Ok(Chart {
        proven: ours,
        ..reader.chart(way)
    })
}

impl Reader<'_> {
    fn line(&mut self, number: usize, line: &str) -> Result<(), Trouble> {
        if let Some(proof) = evidence(line) {
            self.proof = Some(proof);
            return Ok(());
        }
        let first = line.split_whitespace().next().unwrap_or_default();
        if line.starts_with("%%") || SKIPPED.contains(&first) {
            return Ok(());
        }
        match first {
            "subgraph" => self.group(&line["subgraph".len()..]),
            "end" => {
                if self.open.pop().is_none() {
                    return Err(Trouble::at(number, "This “end” has no subgraph."));
                }
            }
            "click" => self.click(&line["click".len()..]),
            _ => return self.statement(line).map_err(|words| Trouble::at(number, words)),
        }
        Ok(())
    }

    fn group(&mut self, words: &str) {
        let mut scan = Scan::new(words);
        let id = scan.name();
        scan.space();
        let label = if scan.eat("[") { scan.words("]") } else { None };
        let (id, name) = match label {
            Some(label) => (id, plain(label).0),
            // Without brackets all of it is the name.
            None => (words.trim(), plain(words).0),
        };
        self.groups.push(Group {
            id: id.to_owned(),
            name,
        });
        self.open.push(self.groups.len() - 1);
    }

    /// The service links a thing to its code.
    fn click(&mut self, words: &str) {
        let mut scan = Scan::new(words);
        let id = scan.name();
        let path = words.split_once("/code/").and_then(|(_, rest)| rest.split('"').next());
        if let (Some(ix), Some(path)) = (self.cast.known(id), path) {
            self.cast.things[ix].path = decoded(path);
        }
    }

    /// `a & b --> c -->|words| d`
    fn statement(&mut self, line: &str) -> Result<(), String> {
        let mut scan = Scan::new(line);
        let mut from = self.several(&mut scan)?;
        loop {
            scan.space();
            if scan.rest.is_empty() {
                self.proof = None;
                return Ok(());
            }
            let arrow = arrow(&mut scan).ok_or_else(|| format!("“{}” is not understood.", scan.rest))?;
            let to = self.several(&mut scan)?;
            if !arrow.hidden {
                for (from, to) in from.iter().flat_map(|f| to.iter().map(move |t| (*f, *t))) {
                    self.joins.push(Join {
                        from,
                        to,
                        label: arrow.label.clone(),
                        role: Role::Call,
                        dashed: arrow.dashed,
                        evidence: self.proof.clone().flatten(),
                        ends: None,
                    });
                }
            }
            from = to;
        }
    }

    fn several(&mut self, scan: &mut Scan) -> Result<Vec<usize>, String> {
        let mut all = vec![self.thing(scan)?];
        loop {
            scan.space();
            if !scan.eat("&") {
                return Ok(all);
            }
            all.push(self.thing(scan)?);
        }
    }

    fn thing(&mut self, scan: &mut Scan) -> Result<usize, String> {
        scan.space();
        let id = scan.name();
        if id.is_empty() {
            let here = if scan.rest.is_empty() { "the end" } else { scan.rest };
            return Err(format!("A name is missing before “{here}”."));
        }
        let ix = self.cast.get(id, Sort::Part);
        let bracket = BRACKETS.iter().find(|(open, ..)| scan.rest.starts_with(open));
        if let Some((open, close, ours, anybodys)) = bracket {
            scan.eat(open);
            let words = scan
                .words(close)
                .ok_or_else(|| format!("The bracket “{open}” of “{id}” is not closed."))?;
            // `@{ … }` only says how it looks.
            if *open != "@{" {
                let (name, caption) = plain(words);
                let thing = &mut self.cast.things[ix];
                thing.sort = if self.ours { *ours } else { *anybodys };
                thing.caption = caption;
                if !name.is_empty() {
                    thing.name = name;
                }
            }
        }
        if scan.eat(":::") {
            scan.name();
        }
        let thing = &mut self.cast.things[ix];
        if thing.group.is_none() {
            thing.group = self.open.last().copied();
        }
        Ok(ix)
    }

    /// A wire may go to a group as a whole; here it goes to the first thing in it.
    fn chart(mut self, way: Way) -> Chart {
        let stands_for = |ix: usize| {
            let thing = &self.cast.things[ix];
            let group = self.groups.iter().position(|g| g.id == thing.id)?;
            self.cast
                .things
                .iter()
                .position(|t| t.group == Some(group) && t.id != thing.id)
        };
        let instead: Vec<Option<usize>> = (0..self.cast.things.len()).map(stands_for).collect();
        let mut place = Vec::with_capacity(instead.len());
        let mut things = Vec::new();
        for (thing, instead) in self.cast.things.into_iter().zip(&instead) {
            place.push(things.len());
            if instead.is_none() {
                things.push(thing);
            }
        }
        for join in &mut self.joins {
            join.from = place[instead[join.from].unwrap_or(join.from)];
            join.to = place[instead[join.to].unwrap_or(join.to)];
        }
        Chart {
            way,
            things,
            groups: self.groups,
            joins: self.joins,
            proven: false,
        }
    }
}

/// `-->`, `---`, `-.->`, `==>`, `--x`, with words as `-- words -->` or `-->|words|`.
fn arrow(scan: &mut Scan) -> Option<Arrow> {
    let line = |c: char| matches!(c, '<' | '-' | '=' | '.' | '~' | '>');
    let run = scan.while_in(line);
    if run.len() < 2 {
        return None;
    }
    let mut dashed = run.contains('.');
    let mut label = String::new();
    // `--x` and `--o` end in a cross or a ring when a space follows.
    let ring = ["x ", "o "].iter().any(|end| scan.rest.starts_with(end));
    if ring && !run.ends_with('>') {
        scan.rest = &scan.rest[1..];
    } else if !run.ends_with('>') && run.trim_start_matches('<').len() == 2 {
        let end = ["--", "==", ".-"].iter().filter_map(|end| scan.rest.find(end)).min()?;
        label = plain(&scan.rest[..end]).0;
        scan.rest = &scan.rest[end..];
        dashed |= scan.while_in(line).contains('.');
        if ["x ", "o "].iter().any(|end| scan.rest.starts_with(end)) {
            scan.rest = &scan.rest[1..];
        }
    }
    scan.space();
    if scan.eat("|") {
        label = plain(scan.words("|")?).0;
    }
    Some(Arrow {
        label,
        dashed,
        hidden: run.starts_with("~~"),
    })
}

#[cfg(test)]
mod tests {
    use super::super::read;
    use super::*;

    fn joins(chart: &Chart) -> Vec<(&str, &str, &str, bool)> {
        let id = |ix: usize| chart.things[ix].id.as_str();
        chart
            .joins
            .iter()
            .map(|j| (id(j.from), id(j.to), j.label.as_str(), j.dashed))
            .collect()
    }

    #[test]
    fn what_the_service_writes_is_read_back() {
        let chart = read(
            r#"flowchart LR
    n_user(["Merchant"])
    subgraph g_core["Core"]
        n_api["payments-api<br/><small>Axum</small>"]
        n_q[/"events"/]
    end
    n_db[("payments")]
    n_ext>"Card acquirer"]
    %% evidence: services/api/src/main.rs
    n_user -->|"POST /charges"| n_api
    %% evidence: none (inferred)
    n_api -.-> n_ext
    click n_api "/projects/p2/code/services/api%20v2" "services/api v2"
"#,
        )
        .unwrap();
        let sorts: Vec<Sort> = chart.things.iter().map(|t| t.sort).collect();
        assert_eq!(
            sorts,
            [Sort::Actor, Sort::Part, Sort::Queue, Sort::Store, Sort::External]
        );
        let api = &chart.things[1];
        assert_eq!(
            (api.name.as_str(), api.caption.as_str(), api.path.as_str()),
            ("payments-api", "Axum", "services/api v2")
        );
        assert_eq!((api.group, chart.groups[0].name.as_str()), (Some(0), "Core"));
        assert_eq!(
            joins(&chart),
            [
                ("n_user", "n_api", "POST /charges", false),
                ("n_api", "n_ext", "", true)
            ]
        );
        assert_eq!(chart.joins[0].evidence.as_deref(), Some("services/api/src/main.rs"));
        assert_eq!(chart.joins[1].evidence, None);
        assert_eq!(chart.way, Way::Right);
    }

    #[test]
    fn what_people_paste_is_read_too() {
        let chart = read(
            "graph TD\n A[Start] --> B{Paid?} -- yes --> C & D\n B -. later .-> A:::warm\n C --- D\n C --x A\n classDef warm fill:#f00\n",
        )
        .unwrap();
        assert_eq!(
            joins(&chart),
            [
                ("A", "B", "", false),
                ("B", "C", "yes", false),
                ("B", "D", "yes", false),
                ("B", "A", "later", true),
                ("C", "D", "", false),
                ("C", "A", "", false),
            ]
        );
        assert_eq!(
            (chart.things[1].sort, chart.things[1].name.as_str()),
            (Sort::Choice, "Paid?")
        );
        assert_eq!(chart.way, Way::Down);
    }

    #[test]
    fn a_wire_to_a_group_goes_to_the_first_in_it() {
        let chart = read("flowchart TB\n web --> back\n subgraph back[Back end]\n api --> db\n end").unwrap();
        assert_eq!(
            chart.things.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            ["web", "api", "db"]
        );
        assert_eq!(joins(&chart), [("web", "api", "", false), ("api", "db", "", false)]);
    }

    #[test]
    fn mistakes_are_told_with_their_line() {
        for (source, line) in [
            ("flowchart LR\n a --> b\n a[open --> b", Some(3)),
            ("flowchart LR\n a --> ", Some(2)),
            ("flowchart LR\n end", Some(2)),
            ("flowchart LR\n a b", Some(2)),
            ("flowchart LR\n subgraph x\n a", None),
        ] {
            assert_eq!(read(source).unwrap_err().line, line, "{source}");
        }
    }
}
