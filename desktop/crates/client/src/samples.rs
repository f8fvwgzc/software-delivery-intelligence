//! Answers from JSON files instead of a gateway: `GET /projects/p1/graph?x=1` is `projects_p1_graph.json`.
//!
//! The first file that exists answers: the path with its query, the path, then the path with its ids
//! replaced by `_` (`projects_{_}_graph.json`), so one file can stand for every project. A change
//! answers with its own file (`post_proposals_{_}_reject.json`) or says that samples stay as they are.
//!
//! Times in the files are as if it were always [`WRITTEN`]: they are moved to today, so that "5 min
//! ago" stays 5 min ago.

use std::path::PathBuf;

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::http::{ApiError, Result, decode};

/// "Now" in the sample files.
const WRITTEN: &str = "2026-12-23T08:30:00Z";

pub(crate) struct Samples {
    folder: PathBuf,
}

impl Samples {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn answer<T: DeserializeOwned>(&self, method: &str, path: &str, query: &str) -> Result<T> {
        for name in names(method, path, query) {
            match std::fs::read(self.folder.join(&name)) {
                Ok(bytes) => {
                    let wrong = |e: String| ApiError::Decode(format!("{name}: {e}"));
                    let mut value: Value = serde_json::from_slice(&bytes).map_err(|e| wrong(e.to_string()))?;
                    let written: DateTime<Utc> = WRITTEN.parse().expect("a time");
                    shift(&mut value, Utc::now() - written);
                    return decode(value.to_string().as_bytes()).map_err(|e| wrong(e.to_string()));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(ApiError::Unreachable(format!("{name}: {e}"))),
            }
        }
        Err(if method == "GET" {
            ApiError::Status {
                status: 404,
                code: "not_found".into(),
                message: format!("No sample for {path}."),
            }
        } else {
            ApiError::Status {
                status: 412,
                code: "samples".into(),
                message: "This is sample data: nothing is changed.".into(),
            }
        })
    }
}

/// Moves every time in an answer.
fn shift(value: &mut Value, by: TimeDelta) {
    match value {
        Value::String(text) if text.len() >= 20 && text.as_bytes()[10] == b'T' => {
            if let Ok(at) = text.parse::<DateTime<Utc>>() {
                *text = (at + by).to_rfc3339_opts(SecondsFormat::Millis, true);
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|v| shift(v, by)),
        Value::Object(map) => map.values_mut().for_each(|v| shift(v, by)),
        _ => {}
    }
}

/// File names to try, the most exact first.
fn names(method: &str, path: &str, query: &str) -> Vec<String> {
    let prefix = if method == "GET" {
        String::new()
    } else {
        format!("{}_", method.to_ascii_lowercase())
    };
    let flat = |text: &str| -> String {
        let keep = |c: char| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '{' | '}') {
                c
            } else {
                '_'
            }
        };
        text.trim_start_matches('/').chars().map(keep).collect()
    };
    let general: Vec<&str> = path
        .split('/')
        .map(|part| if is_id(part) { "{_}" } else { part })
        .collect();
    let mut names = Vec::new();
    if !query.is_empty() {
        names.push(format!("{prefix}{}.json", flat(&format!("{path}{query}"))));
    }
    names.push(format!("{prefix}{}.json", flat(path)));
    let general = format!("{prefix}{}.json", flat(&general.join("/")));
    if !names.contains(&general) {
        names.push(general);
    }
    names
}

/// A path segment that names one thing: it has a digit (every id does) and is no `v1`-like word.
fn is_id(part: &str) -> bool {
    part.bytes().any(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_move_and_other_words_do_not() {
        let mut value = serde_json::json!({"at": "2026-12-23T08:20:00Z", "list": ["2026-12-23", "T"], "n": 1});
        shift(&mut value, TimeDelta::days(1));
        assert_eq!(value["at"], "2026-12-24T08:20:00.000Z");
        assert_eq!(value["list"], serde_json::json!(["2026-12-23", "T"]));
    }

    #[test]
    fn the_most_exact_file_is_tried_first() {
        assert_eq!(
            names("GET", "/projects/p1/graph", "?includeHistory=true"),
            [
                "projects_p1_graph_includeHistory_true.json",
                "projects_p1_graph.json",
                "projects_{_}_graph.json"
            ]
        );
        assert_eq!(names("POST", "/proposals", ""), ["post_proposals.json"]);
    }
}
