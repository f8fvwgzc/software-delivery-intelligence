//! The columns of a table, as the service writes them into its description: one in a line, "name type
//! PK FK → table.column NOT NULL UNIQUE", or only the names with commas between them.

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Column {
    pub name: String,
    pub kind: String,
    pub key: bool,
    /// What it points at; empty when the line does not say.
    pub points: Option<String>,
    pub required: bool,
    pub unique: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Columns {
    pub list: Vec<Column>,
    /// Columns the service left out ("(+11 more)").
    pub more: usize,
    /// How many there are, when only the number is known.
    pub count: Option<usize>,
}

/// The number before `word`, as in "17 columns".
fn number_before(text: &str, word: &str) -> Option<usize> {
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    words
        .windows(2)
        .find(|pair| pair[1].to_lowercase().starts_with(word))
        .and_then(|pair| pair[0].parse().ok())
}

/// Cuts "(+11 more)" off a line.
fn cut_more(line: &str) -> (&str, usize) {
    let cut = || {
        let from = line.rfind("(+").or_else(|| line.rfind("( +"))?;
        let more = number_before(&line[from..], "more")?;
        Some((line[..from].trim(), more))
    };
    cut().unwrap_or((line, 0))
}

fn column(line: &str) -> Option<Column> {
    let mut words = line
        .split(|c: char| c.is_whitespace() || c == '[' || c == ']')
        .filter(|w| !w.is_empty())
        .peekable();
    let mut column = Column {
        name: words.next()?.to_owned(),
        ..Column::default()
    };
    let mut kind: Vec<&str> = Vec::new();
    while let Some(word) = words.next() {
        match word.to_ascii_uppercase().as_str() {
            "PK" => column.key = true,
            "UNIQUE" | "UK" => column.unique = true,
            "NOT" if words.peek().is_some_and(|w| w.eq_ignore_ascii_case("null")) => {
                words.next();
                column.required = true;
            }
            "FK" => {
                let arrow = words.next_if(|w| matches!(*w, "→" | "->")).is_some();
                let to = words.next_if(|w| arrow || w.contains('.'));
                column.points = Some(to.unwrap_or_default().to_owned());
            }
            _ => kind.push(word),
        }
    }
    column.kind = kind.join(" ");
    Some(column)
}

pub fn columns(description: &str, caption: &str) -> Columns {
    let mut found = Columns {
        count: number_before(caption, "column"),
        ..Columns::default()
    };
    let lines: Vec<&str> = description.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let names_only =
        matches!(lines[..], [line] if line.split_once(',').is_some_and(|(first, _)| !first.trim().contains(' ')));
    for line in &lines {
        let (line, more) = cut_more(line);
        found.more += more;
        if names_only {
            found
                .list
                .extend(line.split(',').filter_map(|name| column(name.trim())));
        } else {
            found.list.extend(column(line));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_is_read_from_its_line() {
        let found = columns(
            "id uuid PK\nmerchant_id uuid FK → merchants.id NOT NULL\nemail character varying(255) UNIQUE\n(+3 more)",
            "PostgreSQL · 6 columns",
        );
        assert_eq!((found.list.len(), found.more, found.count), (3, 3, Some(6)));
        assert!(found.list[0].key);
        assert_eq!(found.list[1].points.as_deref(), Some("merchants.id"));
        assert!(found.list[1].required);
        assert_eq!(
            (found.list[2].kind.as_str(), found.list[2].unique),
            ("character varying(255)", true)
        );
    }

    #[test]
    fn names_alone_are_read_too() {
        let found = columns("id, amount, currency (+11 more)", "");
        assert_eq!(
            found.list.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["id", "amount", "currency"]
        );
        assert_eq!(found.more, 11);
    }

    #[test]
    fn a_table_may_say_only_how_many_there_are() {
        assert_eq!(
            columns("", "SQLite · 17 columns"),
            Columns {
                count: Some(17),
                ..Columns::default()
            }
        );
        assert_eq!(columns("", "SQLite"), Columns::default());
    }

    #[test]
    fn a_foreign_key_does_not_swallow_the_word_after_it() {
        let found = columns("team_id uuid FK NOT NULL", "");
        assert_eq!(found.list[0].points.as_deref(), Some(""));
        assert!(found.list[0].required);
    }
}
