//! Sequences: who tells whom what, one step after the other.

use super::super::chart::{Chart, Join, Role, Sort, Way};
use super::scan::{Cast, Scan, evidence, plain};
use super::{Line, Trouble};

/// Longest first; the second says whether it is an answer.
const ARROWS: [(&str, bool); 10] = [
    ("<<-->>", true),
    ("<<->>", false),
    ("-->>", true),
    ("->>", false),
    ("-->", true),
    ("--x", true),
    ("--)", true),
    ("->", false),
    ("-x", false),
    ("-)", false),
];

/// Nothing one would see in the drawing.
const SKIPPED: [&str; 9] = [
    "autonumber",
    "activate",
    "deactivate",
    "title",
    "create",
    "destroy",
    "link",
    "links",
    "properties",
];

/// These have an `end`. What is said beside the word is shown between the steps.
const BLOCKS: [&str; 6] = ["loop", "alt", "opt", "par", "critical", "break"];

struct Said {
    from: usize,
    to: usize,
    label: String,
    role: Role,
    evidence: Option<String>,
    /// From the first lifeline to the last, however many come.
    across: bool,
}

pub fn read(lines: &[Line], ours: bool) -> Result<Chart, Trouble> {
    let mut cast = Cast::default();
    let mut said: Vec<Said> = Vec::new();
    let mut proof = None;
    let mut open = 0_usize;
    for (number, line) in lines {
        if let Some(found) = evidence(line) {
            proof = found;
            continue;
        }
        if let Some(comment) = line.strip_prefix("%%") {
            // `%% n_id: path` tells where a participant is in the code.
            if let Some((id, path)) = comment.split_once(':')
                && let Some(ix) = cast.known(id.trim())
            {
                cast.things[ix].path = path.trim().to_owned();
            }
            continue;
        }
        let (first, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let mut across = |label: String| {
            said.push(Said {
                from: 0,
                to: 0,
                label,
                role: Role::Note,
                evidence: None,
                across: true,
            });
        };
        match first {
            _ if SKIPPED.contains(&first) => {}
            "participant" | "actor" => {
                let (id, name) = rest.split_once(" as ").unwrap_or((rest, rest));
                let sort = if first == "actor" { Sort::Actor } else { Sort::Part };
                let ix = cast.get(id.trim(), sort);
                let (name, _) = plain(name);
                let (name, caption) = if ours {
                    split_caption(&name)
                } else {
                    (name.as_str(), "")
                };
                cast.things[ix].name = name.to_owned();
                cast.things[ix].caption = caption.to_owned();
            }
            "box" | "rect" => open += 1,
            "end" => {
                open = open
                    .checked_sub(1)
                    .ok_or_else(|| Trouble::at(*number, "This “end” belongs to nothing."))?;
            }
            _ if BLOCKS.contains(&first) => {
                open += 1;
                across(block(first, rest));
            }
            "else" | "and" | "option" => across(block(if first == "and" { "at the same time" } else { first }, rest)),
            "Note" | "note" => said.push(
                note(rest, &mut cast)
                    .ok_or_else(|| Trouble::at(*number, "A note is written as “Note over a,b: words”."))?,
            ),
            _ => {
                let message = message(line, &mut cast)
                    .ok_or_else(|| Trouble::at(*number, format!("“{line}” is not understood.")))?;
                said.push(Said {
                    evidence: proof.take(),
                    ..message
                });
            }
        }
    }
    if open > 0 {
        return Err(Trouble {
            line: None,
            words: "A block has no “end”.".into(),
        });
    }
    let last = cast.things.len().saturating_sub(1);
    Ok(Chart {
        way: Way::Steps,
        things: cast.things,
        groups: Vec::new(),
        joins: said
            .into_iter()
            .map(|said| Join {
                from: said.from,
                to: if said.across { last } else { said.to },
                label: said.label,
                role: said.role,
                dashed: said.role == Role::Answer,
                evidence: said.evidence,
                ends: None,
            })
            .collect(),
        proven: ours,
    })
}

fn block(word: &str, words: &str) -> String {
    let words = plain(words).0;
    if words.is_empty() {
        word.to_owned()
    } else {
        format!("{word}: {words}")
    }
}

/// The service writes "name (caption)".
fn split_caption(name: &str) -> (&str, &str) {
    let parts = name.strip_suffix(')').and_then(|n| n.rsplit_once(" ("));
    parts.map_or((name, ""), |(name, caption)| (name.trim(), caption))
}

fn note(words: &str, cast: &mut Cast) -> Option<Said> {
    let (place, label) = words.split_once(':')?;
    let place = ["over ", "left of ", "right of "]
        .iter()
        .find_map(|w| place.trim().strip_prefix(w))?;
    let (from, to) = place.split_once(',').unwrap_or((place, place));
    let (from, to) = (cast.get(from.trim(), Sort::Part), cast.get(to.trim(), Sort::Part));
    Some(Said {
        from: from.min(to),
        to: from.max(to),
        label: plain(label).0,
        role: Role::Note,
        evidence: None,
        across: false,
    })
}

fn message(line: &str, cast: &mut Cast) -> Option<Said> {
    let at = line.char_indices().map(|(at, _)| at);
    let (at, (arrow, answer)) = at
        .filter_map(|at| {
            ARROWS
                .iter()
                .find(|(arrow, _)| line[at..].starts_with(arrow))
                .map(|arrow| (at, *arrow))
        })
        .next()?;
    let from = line[..at].trim();
    let mut scan = Scan::new(&line[at + arrow.len()..]);
    // Says when a bar on the lifeline begins or ends; here it follows from the answers.
    let _ = scan.eat("+") || scan.eat("-");
    let (to, label) = scan.rest.split_once(':').unwrap_or((scan.rest, ""));
    let to = to.trim();
    if from.is_empty() || to.is_empty() {
        return None;
    }
    let from = cast.get(from, Sort::Part);
    Some(Said {
        from,
        to: cast.get(to, Sort::Part),
        label: plain(label).0,
        role: if answer { Role::Answer } else { Role::Call },
        evidence: None,
        across: false,
    })
}

#[cfg(test)]
mod tests {
    use super::super::read;
    use super::*;

    #[test]
    fn what_the_service_writes_is_read_back() {
        let chart = read(
            "sequenceDiagram
    actor n_m as Merchant
    participant n_api as payments-api (Axum)
    participant n_db as payments (PostgreSQL)
    %% evidence: services/api/src/routes.rs
    n_m->>n_api: POST /charges
    %% evidence: none (inferred)
    n_api->>+n_db: insert charge
    n_db-->>-n_api: id
    Note over n_m,n_api: signed
    %% n_api: services/api",
        )
        .unwrap();
        assert_eq!(chart.way, Way::Steps);
        assert_eq!(chart.things[0].sort, Sort::Actor);
        assert_eq!(
            (chart.things[1].name.as_str(), chart.things[1].caption.as_str()),
            ("payments-api", "Axum")
        );
        assert_eq!(chart.things[1].path, "services/api");
        let steps: Vec<_> = chart
            .joins
            .iter()
            .map(|j| (j.from, j.to, j.label.as_str(), j.role))
            .collect();
        assert_eq!(
            steps,
            [
                (0, 1, "POST /charges", Role::Call),
                (1, 2, "insert charge", Role::Call),
                (2, 1, "id", Role::Answer),
                (0, 1, "signed", Role::Note),
            ]
        );
        assert_eq!(chart.joins[0].evidence.as_deref(), Some("services/api/src/routes.rs"));
        assert_eq!(chart.joins[1].evidence, None);
    }

    #[test]
    fn blocks_are_said_between_the_steps() {
        let chart = read("sequenceDiagram\n A->>B: hi\n alt it works\n B-->>A: ok\n else\n B-xC: no\n end").unwrap();
        let notes: Vec<_> = chart
            .joins
            .iter()
            .filter(|j| j.role == Role::Note)
            .map(|j| (j.from, j.to, j.label.as_str()))
            .collect();
        assert_eq!(notes, [(0, 2, "alt: it works"), (0, 2, "else")]);
    }

    #[test]
    fn mistakes_are_told_with_their_line() {
        for (source, line) in [
            ("sequenceDiagram\n A->>B: x\n hello", Some(3)),
            ("sequenceDiagram\n A->>: x", Some(2)),
            ("sequenceDiagram\n end", Some(2)),
            ("sequenceDiagram\n A->>B: x\n loop y", None),
        ] {
            assert_eq!(read(source).unwrap_err().line, line, "{source}");
        }
    }
}
