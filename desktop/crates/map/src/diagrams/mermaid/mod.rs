//! Reads the Mermaid the service writes, and what people commonly paste: flowcharts, sequences and
//! tables. Styling is left out, because every diagram looks the same here. Anything else is told
//! with its line, so that the person who edits it finds it.

mod flow;
mod scan;
mod sequence;
mod tables;

use sdi_client::models::DiagramKind;

use super::chart::{Chart, Way};

/// Why it cannot be drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trouble {
    /// Counted from one; none when it is about the whole.
    pub line: Option<usize>,
    pub words: String,
}

impl Trouble {
    fn at(line: usize, words: impl Into<String>) -> Self {
        Self {
            line: Some(line),
            words: words.into(),
        }
    }

    pub fn told(&self) -> String {
        match self.line {
            Some(line) => format!("Line {line}: {}", self.words),
            None => self.words.clone(),
        }
    }
}

/// A line that says something, with its number.
type Line<'a> = (usize, &'a str);

/// The lines without the settings some sources begin with.
fn lines(source: &str) -> Vec<Line<'_>> {
    let mut lines: Vec<Line> = source
        .lines()
        .enumerate()
        .map(|(ix, line)| (ix + 1, line.trim().trim_end_matches(';').trim_end()))
        .filter(|(_, line)| !line.is_empty())
        .collect();
    if lines.first().is_some_and(|(_, line)| *line == "---")
        && let Some(end) = lines.iter().skip(1).position(|(_, line)| *line == "---")
    {
        lines.drain(..end + 2);
    }
    lines
}

/// What a text begins with that the service keeps as source instead of reading it as words. More
/// than what is drawn here, so that the rest is refused before it is sent.
const HEADERS: [&str; 13] = [
    "flowchart",
    "graph ",
    "sequenceDiagram",
    "erDiagram",
    "classDiagram",
    "stateDiagram",
    "gantt",
    "mindmap",
    "journey",
    "gitGraph",
    "timeline",
    "pie",
    "C4",
];

/// Whether the service takes a text for Mermaid source.
pub fn is_source(text: &str) -> bool {
    let lines = lines(text);
    let first = lines.iter().find(|(_, line)| !line.starts_with("%%"));
    first.is_some_and(|(_, line)| HEADERS.iter().any(|header| line.starts_with(header)))
}

pub fn read(source: &str) -> Result<Chart, Trouble> {
    let lines = lines(source);
    let Some(at) = lines.iter().position(|(_, line)| !line.starts_with("%%")) else {
        return Err(Trouble {
            line: None,
            words: "There is no source yet.".into(),
        });
    };
    let (number, header) = lines[at];
    let rest = &lines[at + 1..];
    // The service says for every wire where it comes from; its shapes have a meaning of their own.
    let ours = lines.iter().any(|(_, line)| line.starts_with("%% evidence:"));
    let mut words = header.split_whitespace();
    let chart = match words.next().unwrap_or_default() {
        "flowchart" | "graph" => flow::read(words.next().unwrap_or_default(), rest, ours),
        "sequenceDiagram" => sequence::read(rest, ours),
        "erDiagram" => tables::read(rest),
        other => Err(Trouble::at(
            number,
            format!("“{other}” is not drawn here. Flowcharts, sequenceDiagram and erDiagram are."),
        )),
    }?;
    if chart.things.is_empty() {
        return Err(Trouble {
            line: None,
            words: "Nothing is in it yet.".into(),
        });
    }
    Ok(chart)
}

/// Reads the source of a diagram that is kept. The service writes a direction into everything it
/// draws, but it only chooses one for two kinds: the others go down, before and after an edit.
pub fn read_kept(source: &str, kind: DiagramKind) -> Result<Chart, Trouble> {
    let mut chart = read(source)?;
    let chosen = matches!(kind, DiagramKind::Dependency | DiagramKind::Custom);
    if chart.proven && !chosen && chart.way == Way::Right {
        chart.way = Way::Down;
    }
    Ok(chart)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_service_drew_keeps_its_direction_when_it_is_edited() {
        let ours = "flowchart LR\n %% evidence: main.rs\n a --> b";
        let way = |source: &str, kind| read_kept(source, kind).unwrap().way;
        assert_eq!(way(ours, DiagramKind::Architecture), Way::Down);
        assert_eq!(way(ours, DiagramKind::Dependency), Way::Right);
        assert_eq!(way("flowchart LR\n a --> b", DiagramKind::Architecture), Way::Right);
    }

    #[test]
    fn settings_and_comments_before_the_header_are_passed_over() {
        let chart = read("---\ntitle: x\n---\n%%{init: {}}%%\n\nflowchart LR\n  a --> b;\n").unwrap();
        assert_eq!(chart.things.len(), 2);
        assert!(is_source("%% note\ngraph TD\n a-->b"));
        assert!(is_source("gantt\n title x"));
        assert!(!is_source("graphs of our services"));
    }

    #[test]
    fn what_is_not_drawn_is_told_with_its_line() {
        let trouble = read("\ngantt\n title x").unwrap_err();
        assert_eq!(trouble.line, Some(2));
        assert!(trouble.told().starts_with("Line 2: “gantt”"));
        assert_eq!(read("  \n").unwrap_err().line, None);
        assert_eq!(read("flowchart LR").unwrap_err().line, None);
    }
}
