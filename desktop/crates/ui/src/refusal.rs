//! Which field of a form the server's refusal is about. Its message leads with the name the service
//! has for the field: `config.workflow must end in .yml`, `name: an environment called staging exists`.

use std::collections::BTreeMap;

use gpui::{AnyElement, App, SharedString};
use sdi_client::ApiError;

use crate::parts::{Tone, note};

/// What is wrong, by the form's own name of the field.
pub type Errors = BTreeMap<String, SharedString>;

/// A field of a form and the words a message may use for it.
pub struct Names {
    field: String,
    words: Vec<String>,
}

impl Names {
    /// `healthPath` is also `health_path` and `health path`.
    pub fn of(field: &str) -> Self {
        let mut snake = String::new();
        for c in field.chars() {
            if c.is_ascii_uppercase() {
                snake.push('_');
            }
            snake.push(c.to_ascii_lowercase());
        }
        let spaced = snake.replace('_', " ");
        let mut words = vec![field.to_ascii_lowercase(), snake, spaced];
        words.dedup();
        Self {
            field: field.into(),
            words,
        }
    }

    /// A form's own names beside the exact ones of the service.
    pub fn table(fields: &[(&str, &[&str])]) -> Vec<Self> {
        fields
            .iter()
            .map(|(field, words)| Self {
                field: (*field).into(),
                words: words.iter().map(|word| (*word).into()).collect(),
            })
            .collect()
    }

    pub fn or(mut self, word: &str) -> Self {
        self.words.push(word.into());
        self
    }

    /// The services say `config.url` for a deployer's setting, so a bare `url` is never one.
    pub fn exactly(field: &str) -> Self {
        Self {
            field: field.into(),
            words: vec![field.into()],
        }
    }
}

/// A change the server did not take.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    /// The one field it is about; `None` when it is about the whole.
    pub field: Option<String>,
    pub message: SharedString,
}

impl Refusal {
    pub fn read(error: &ApiError, fields: &[Names]) -> Self {
        let message = error.to_string();
        let whole = |message: String| Self {
            field: None,
            message: message.into(),
        };
        if error.is_unreachable() {
            return whole("The server did not answer. Nothing was saved; try again in a moment.".into());
        }
        // Only a refusal of what was typed belongs to a field; a missing role does not.
        if !matches!(
            error,
            ApiError::Status {
                status: 400 | 409 | 412 | 422,
                ..
            }
        ) {
            return whole(message);
        }
        let lower = message.to_lowercase();
        let head = lower.split([':', ' ']).next().unwrap_or_default();
        if let Some(names) = fields.iter().find(|f| f.words.iter().any(|w| w == head)) {
            // The name of the field is over it already.
            let rest = message.get(head.len()..).unwrap_or_default();
            let rest = capitalized(rest.trim_start_matches([':', ' ']));
            return Self {
                field: Some(names.field.clone()),
                message: if rest.is_empty() { message } else { rest }.into(),
            };
        }
        // No field leads it: the longest name it mentions, unless two fit equally.
        let mut best: Option<(&str, usize)> = None;
        let mut tied = false;
        for names in fields {
            for word in names.words.iter().filter(|word| mentions(&lower, word)) {
                match best {
                    Some((_, long)) if long > word.len() => {}
                    Some((field, long)) if long == word.len() => tied |= field != names.field,
                    _ => (best, tied) = (Some((names.field.as_str(), word.len())), false),
                }
            }
        }
        Self {
            field: best.filter(|_| !tied).map(|(field, _)| field.to_owned()),
            message: message.into(),
        }
    }

    /// What is wrong with one field, for the line under it.
    pub fn of(refused: Option<&Self>, field: &str) -> Option<SharedString> {
        refused
            .filter(|refusal| refusal.field.as_deref() == Some(field))
            .map(|refusal| refusal.message.clone())
    }

    /// What is wrong with the whole, for the top of a form.
    pub fn whole(refused: Option<&Self>, cx: &App) -> Option<AnyElement> {
        let refusal = refused.filter(|refusal| refusal.field.is_none())?;
        Some(note(Tone::Bad, refusal.message.clone(), None, cx))
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.trim().chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Whether a message has the word as a whole one: `url` is not in `curl`.
fn mentions(message: &str, word: &str) -> bool {
    let inside = |c: char| c.is_ascii_alphanumeric() || c == '_';
    message.match_indices(word).any(|(at, _)| {
        let before = message[..at].chars().next_back();
        let after = message[at + word.len()..].chars().next();
        !before.is_some_and(|c| inside(c) || c == '.') && !after.is_some_and(inside)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(status: u16, message: &str) -> Refusal {
        let error = ApiError::Status {
            status,
            code: String::new(),
            message: message.into(),
        };
        let fields = [
            Names::of("name"),
            Names::of("url"),
            Names::of("healthPath"),
            Names::exactly("config.url"),
            Names::exactly("config.workflow"),
        ];
        Refusal::read(&error, &fields)
    }

    #[test]
    fn the_field_that_leads_a_message_gets_it() {
        let refusal = read(409, "name: an environment called staging exists");
        assert_eq!(refusal.field.as_deref(), Some("name"));
        assert_eq!(refusal.message, "An environment called staging exists");
        let refusal = read(400, "config.workflow must end in .yml");
        assert_eq!(refusal.field.as_deref(), Some("config.workflow"));
        assert_eq!(refusal.message, "Must end in .yml");
        assert_eq!(
            Refusal::of(Some(&refusal), "config.workflow"),
            Some(refusal.message.clone())
        );
        assert_eq!(Refusal::of(Some(&refusal), "name"), None);
    }

    #[test]
    fn a_form_may_name_its_fields_otherwise() {
        let error = ApiError::Status {
            status: 400,
            code: String::new(),
            message: "source.path: must stay inside the repository".into(),
        };
        let refusal = Refusal::read(
            &error,
            &Names::table(&[("name", &["name"]), ("path", &["source.path"])]),
        );
        assert_eq!(refusal.field.as_deref(), Some("path"));
        assert_eq!(refusal.message, "Must stay inside the repository");
    }

    #[test]
    fn a_field_that_is_only_mentioned_gets_it_when_it_is_the_only_one() {
        assert_eq!(
            read(400, "The health path is too long").field.as_deref(),
            Some("healthPath")
        );
        assert_eq!(read(400, "Set config.url first").field.as_deref(), Some("config.url"));
        assert_eq!(read(400, "curl failed").field, None);
        assert_eq!(read(400, "Something is off").field, None);
    }

    #[test]
    fn a_missing_role_is_about_no_field() {
        assert_eq!(read(403, "name requires the admin role").field, None);
    }
}
