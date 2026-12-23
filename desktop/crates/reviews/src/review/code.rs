//! The lines a finding is about, cut out of the pull request's patch: as they are, or with the
//! suggested fix in their place.

use std::collections::BTreeMap;

use sdi_client::models::{ChangedFile, Finding};

use crate::looks;

/// Lines around the flagged ones, so that they are found again in the file.
const AROUND: i64 = 4;

/// A patch that shows what the finding is about; `None` when its lines are not in the change.
pub fn patch(file: &ChangedFile, finding: &Finding) -> Option<String> {
    if finding.line <= 0 {
        return None;
    }
    let last = finding.end_line.max(finding.line);
    match finding.suggestion.as_deref().filter(|_| looks::is_replacement(finding)) {
        Some(new) => fix(file, finding.line, last, new),
        None => excerpt(file, finding.line, last),
    }
}

/// `path` with `at` in the notation of a unified patch.
fn header(path: &str, old: (i64, i64), new: (i64, i64)) -> String {
    let side = |(start, count): (i64, i64)| format!("{start},{count}");
    format!("--- a/{path}\n+++ b/{path}\n@@ -{} +{} @@\n", side(old), side(new))
}

/// The change around the lines, as GitHub has it.
fn excerpt(file: &ChangedFile, first: i64, last: i64) -> Option<String> {
    let hunk = file
        .hunks
        .iter()
        .find(|h| h.new_start <= last && first < h.new_start + h.new_lines)?;
    let (from, to) = (first - AROUND, last + AROUND);
    let (mut old_at, mut new_at) = (hunk.old_start, hunk.new_start);
    let (mut old, mut new) = ((0, 0), (0, 0));
    let mut body = String::new();
    for line in &hunk.lines {
        let (in_old, in_new) = match line.chars().next() {
            Some('+') => (false, true),
            Some('-') => (true, false),
            // "\ No newline at end of file" is no line.
            Some('\\') => continue,
            _ => (true, true),
        };
        if (from..=to).contains(&new_at) {
            if body.is_empty() {
                (old.0, new.0) = (old_at, new_at);
            }
            old.1 += i64::from(in_old);
            new.1 += i64::from(in_new);
            // A context line that lost its blank is still one.
            body.push_str(if line.is_empty() { " " } else { line });
            body.push('\n');
        }
        old_at += i64::from(in_old);
        new_at += i64::from(in_new);
    }
    (!body.is_empty()).then(|| header(&file.path, old, new) + &body)
}

/// Every line of the new file the change shows, by its number.
fn new_lines(file: &ChangedFile) -> BTreeMap<i64, &str> {
    let mut lines = BTreeMap::new();
    for hunk in &file.hunks {
        let kept = hunk.lines.iter().filter(|l| !l.starts_with(['-', '\\']));
        lines.extend((hunk.new_start..).zip(kept.map(|l| l.get(1..).unwrap_or_default())));
    }
    lines
}

/// What committing the suggestion would do to the lines.
fn fix(file: &ChangedFile, first: i64, last: i64, suggestion: &str) -> Option<String> {
    let lines = new_lines(file);
    let flagged: Vec<&str> = (first..=last).map(|n| lines.get(&n).copied()).collect::<Option<_>>()?;
    let mut before: Vec<&str> = (1..=AROUND).map_while(|n| lines.get(&(first - n)).copied()).collect();
    before.reverse();
    let after: Vec<&str> = (1..=AROUND).map_while(|n| lines.get(&(last + n)).copied()).collect();
    let new: Vec<&str> = suggestion.trim_end_matches('\n').lines().collect();

    let start = first - before.len() as i64;
    let around = (before.len() + after.len()) as i64;
    let mut out = header(
        &file.path,
        (start, around + flagged.len() as i64),
        (start, around + new.len() as i64),
    );
    for (mark, lines) in [(' ', before), ('-', flagged), ('+', new), (' ', after)] {
        for line in lines {
            out.push(mark);
            out.push_str(line);
            out.push('\n');
        }
    }
    Some(out)
}

/// Where the lines are on GitHub at the commit that was reviewed, from the pull request's own address.
pub fn on_github(pull_url: &str, sha: &str, finding: &Finding) -> Option<String> {
    let (repository, _) = pull_url.split_once("/pull/")?;
    let mut url = format!("{repository}/blob/{sha}/{}", finding.path);
    if finding.line > 0 {
        url.push_str(&format!("#L{}", finding.line));
        if finding.end_line > finding.line {
            url.push_str(&format!("-L{}", finding.end_line));
        }
    }
    Some(url)
}

#[cfg(test)]
mod tests {
    use sdi_client::models::DiffHunk;

    use super::*;

    fn file() -> ChangedFile {
        let lines = [
            " fn a() {",
            "-    old();",
            "+    new();",
            "+    more();",
            " }",
            " ",
            " fn b() {",
            "+    b1();",
            "+    b2();",
            "+    b3();",
            "+    b4();",
            " }",
            "\\ No newline at end of file",
        ];
        ChangedFile {
            path: "src/a.rs".into(),
            hunks: vec![DiffHunk {
                lines: lines.map(Into::into).into(),
                old_start: 10,
                old_lines: 6,
                new_start: 20,
                new_lines: 11,
            }],
            ..Default::default()
        }
    }

    fn finding(line: i64, end_line: i64, fix: Option<(&str, &str)>) -> Finding {
        Finding {
            path: "src/a.rs".into(),
            line,
            end_line,
            suggestion: fix.map(|(text, _)| text.into()),
            suggestion_source: fix.map(|(_, source)| source.into()),
            ..Default::default()
        }
    }

    #[test]
    fn the_change_is_cut_around_the_lines_and_keeps_its_numbers() {
        // Line 29 is b4, the last but one of the hunk.
        let patch = patch(&file(), &finding(29, 29, None)).expect("it is in the change");
        let mut lines = patch.lines();
        assert_eq!(lines.nth(2), Some("@@ -14,2 +25,6 @@"));
        assert_eq!(lines.next(), Some(" fn b() {"));
        assert_eq!(patch.lines().last(), Some(" }"));
    }

    #[test]
    fn a_fix_takes_the_place_of_its_lines() {
        let patch = patch(&file(), &finding(21, 22, Some(("    better();\n", "rule")))).expect("a fix");
        assert_eq!(
            patch,
            "--- a/src/a.rs\n+++ b/src/a.rs\n@@ -20,7 +20,6 @@\n fn a() {\n-    new();\n-    more();\n+    better();\n \
             }\n \n fn b() {\n     b1();\n"
        );
    }

    #[test]
    fn an_example_leaves_the_change_as_it_is() {
        let patch = patch(&file(), &finding(21, 21, Some(("x", "example")))).expect("the change");
        assert!(patch.contains("-    old();") && !patch.contains("+x"));
    }

    #[test]
    fn lines_outside_of_the_change_are_not_guessed() {
        assert_eq!(patch(&file(), &finding(0, 0, None)), None);
        assert_eq!(patch(&file(), &finding(90, 90, None)), None);
        assert_eq!(patch(&file(), &finding(30, 33, Some(("x", "model")))), None);
    }

    #[test]
    fn a_place_on_github_has_the_commit_and_the_lines() {
        let url = |f: &Finding| on_github("https://github.com/acme/web/pull/7", "abc", f);
        let blob = "https://github.com/acme/web/blob/abc/src/a.rs";
        assert_eq!(url(&finding(0, 0, None)).as_deref(), Some(blob));
        assert_eq!(url(&finding(3, 3, None)), Some(format!("{blob}#L3")));
        assert_eq!(url(&finding(3, 5, None)), Some(format!("{blob}#L3-L5")));
        assert_eq!(on_github("", "abc", &finding(3, 5, None)), None);
    }
}
