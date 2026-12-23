//! Walks through one line of source.

use std::collections::HashMap;

use super::super::chart::{Sort, Thing};

pub struct Scan<'a> {
    pub rest: &'a str,
}

impl<'a> Scan<'a> {
    pub fn new(line: &'a str) -> Self {
        Self { rest: line.trim() }
    }

    pub fn space(&mut self) {
        self.rest = self.rest.trim_start();
    }

    pub fn eat(&mut self, token: &str) -> bool {
        match self.rest.strip_prefix(token) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// Everything up to `end`, which is eaten too.
    pub fn until(&mut self, end: &str) -> Option<&'a str> {
        let (inner, rest) = self.rest.split_once(end)?;
        self.rest = rest;
        Some(inner)
    }

    pub fn while_in(&mut self, wanted: impl Fn(char) -> bool) -> &'a str {
        let end = self.rest.find(|c| !wanted(c)).unwrap_or(self.rest.len());
        let (taken, rest) = self.rest.split_at(end);
        self.rest = rest;
        taken
    }

    /// A name of a node. A dash belongs to it only inside: `a--b` is `a` and a wire.
    pub fn name(&mut self) -> &'a str {
        let mut end = self.rest.len();
        let mut chars = self.rest.char_indices().peekable();
        while let Some((at, c)) = chars.next() {
            let inside = matches!(c, '-' | '.') && at > 0 && chars.peek().is_some_and(|(_, n)| n.is_alphanumeric());
            if !(c.is_alphanumeric() || c == '_' || inside) {
                end = at;
                break;
            }
        }
        let (name, rest) = self.rest.split_at(end);
        self.rest = rest;
        name
    }

    /// Words in quotes, or everything up to `end`.
    pub fn words(&mut self, end: &str) -> Option<&'a str> {
        self.space();
        if self.eat("\"") {
            let inner = self.until("\"")?;
            self.space();
            return self.eat(end).then_some(inner);
        }
        self.until(end)
    }
}

/// Takes the marks out that only a browser understands. Returns the words and the small ones under them.
pub fn plain(text: &str) -> (String, String) {
    let mut text = text.trim().trim_matches('"').trim_matches('`').to_owned();
    for (mark, meant) in [
        ("#quot;", "\""),
        ("#96;", "`"),
        ("#35;", "#"),
        ("#lt;", "<"),
        ("#gt;", ">"),
        ("#amp;", "&"),
        ("&quot;", "\""),
        ("&amp;", "&"),
        ("<br/>", " "),
        ("<br />", " "),
        ("<br>", " "),
        ("\\n", " "),
    ] {
        text = text.replace(mark, meant);
    }
    let small = text
        .split_once("<small>")
        .and_then(|(_, rest)| rest.split_once("</small>"))
        .map(|(small, _)| small.trim().to_owned())
        .unwrap_or_default();
    if let Some((before, _)) = text.split_once("<small>") {
        text = before.to_owned();
    }
    for tag in [
        "<b>",
        "</b>",
        "<i>",
        "</i>",
        "<strong>",
        "</strong>",
        "<em>",
        "</em>",
        "**",
    ] {
        text = text.replace(tag, "");
    }
    (text.split_whitespace().collect::<Vec<_>>().join(" "), small)
}

/// Undoes what an address does to a path.
pub fn decoded(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let hex = (bytes[at] == b'%').then(|| path.get(at + 1..at + 3)).flatten();
        match hex.and_then(|hex| u8::from_str_radix(hex, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The things of a source in the order it names them. Naming one is enough to have it.
#[derive(Default)]
pub struct Cast {
    pub things: Vec<Thing>,
    at: HashMap<String, usize>,
}

impl Cast {
    pub fn get(&mut self, id: &str, sort: Sort) -> usize {
        if let Some(ix) = self.at.get(id) {
            return *ix;
        }
        self.things.push(Thing {
            id: id.to_owned(),
            sort,
            name: id.to_owned(),
            ..Thing::default()
        });
        self.at.insert(id.to_owned(), self.things.len() - 1);
        self.things.len() - 1
    }

    pub fn known(&self, id: &str) -> Option<usize> {
        self.at.get(id).copied()
    }
}

/// `%% evidence: path` before a wire; what is in brackets says that there is none.
pub fn evidence(comment: &str) -> Option<Option<String>> {
    let path = comment.strip_prefix("%% evidence:")?.trim();
    Some((!path.is_empty() && !path.starts_with("none")).then(|| path.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_ends_where_the_wire_begins() {
        for (line, name, rest) in [
            ("a-->b", "a", "-->b"),
            ("my-node -.-> b", "my-node", " -.-> b"),
            ("a-.->b", "a", "-.->b"),
            ("web.app[x]", "web.app", "[x]"),
        ] {
            let mut scan = Scan::new(line);
            assert_eq!((scan.name(), scan.rest), (name, rest));
        }
    }

    #[test]
    fn marks_for_a_browser_are_taken_out() {
        assert_eq!(
            plain("say #quot;hi#quot;<br/><small>a caption</small>"),
            ("say \"hi\"".to_owned(), "a caption".to_owned())
        );
        assert_eq!(plain("\"one<br>two\"").0, "one two");
    }

    #[test]
    fn a_path_is_decoded() {
        assert_eq!(decoded("docs/a%20b%23.md"), "docs/a b#.md");
        assert_eq!(decoded("100%"), "100%");
    }
}
