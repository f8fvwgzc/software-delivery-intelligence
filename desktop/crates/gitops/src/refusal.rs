//! Which field of a form the server's refusal is about. Its message leads with the name the service
//! has for the field: `source.path: must stay inside the repository`, `name must be lowercase …`.

use gpui::{App, SharedString};
use sdi_client::ApiError;
use sdi_ui::parts::{Tone, note};

/// A form's own name of a field, and the names the service has for it.
pub type Fields = &'static [(&'static str, &'static [&'static str])];

/// A change the server did not take.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    /// The one field it is about; `None` when it is about the whole.
    pub field: Option<&'static str>,
    pub message: SharedString,
}

impl Refusal {
    pub fn read(error: &ApiError, fields: Fields) -> Self {
        if error.is_unreachable() {
            return Self {
                field: None,
                message: "The server did not answer. Try again in a moment.".into(),
            };
        }
        let message = error.to_string();
        // A missing role is about no field.
        let about_input = matches!(
            error,
            ApiError::Status {
                status: 400 | 409 | 412 | 422,
                ..
            }
        );
        let head = message.split([':', ' ']).next().unwrap_or_default().to_lowercase();
        let named = fields
            .iter()
            .filter(|_| about_input)
            .find(|(_, names)| names.contains(&head.as_str()));
        let Some((field, _)) = named else {
            return Self {
                field: None,
                message: message.into(),
            };
        };
        // The name of the field is over it already.
        let rest = message[head.len()..].trim_start_matches([':', ' ']);
        Self {
            field: Some(field),
            message: sentence(rest).into(),
        }
    }

    /// What is wrong with the whole, for the top of a form.
    pub fn whole(refused: Option<&Self>, cx: &App) -> Option<gpui::AnyElement> {
        let refused = refused.filter(|r| r.field.is_none())?;
        Some(note(Tone::Bad, refused.message.clone(), None, cx))
    }

    /// What is wrong with one field.
    pub fn of(refused: Option<&Self>, field: &str) -> Option<SharedString> {
        refused
            .filter(|r| r.field == Some(field))
            .map(|refusal| refusal.message.clone())
    }
}

/// `must be lowercase` as `Must be lowercase.`
fn sentence(words: &str) -> String {
    let mut chars = words.trim().chars();
    let Some(first) = chars.next() else {
        return "This is not accepted.".into();
    };
    let mut out: String = first.to_uppercase().chain(chars).collect();
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIELDS: Fields = &[("name", &["name"]), ("path", &["path", "source.path"])];

    fn read(status: u16, message: &str) -> Refusal {
        let error = ApiError::Status {
            status,
            code: String::new(),
            message: message.into(),
        };
        Refusal::read(&error, FIELDS)
    }

    #[test]
    fn the_field_that_leads_a_message_gets_it() {
        let refusal = read(400, "source.path: must stay inside the repository");
        assert_eq!(refusal.field, Some("path"));
        assert_eq!(refusal.message, "Must stay inside the repository.");
        assert_eq!(read(409, "name is taken").message, "Is taken.");
        assert_eq!(Refusal::of(Some(&refusal), "path"), Some(refusal.message.clone()));
        assert_eq!(Refusal::of(Some(&refusal), "name"), None);
    }

    #[test]
    fn the_rest_is_about_the_whole() {
        assert_eq!(read(412, "5 application(s) target this cluster").field, None);
        assert_eq!(read(403, "name requires the admin role").field, None);
        let unreachable = Refusal::read(&ApiError::Unreachable("refused".into()), FIELDS);
        assert_eq!(unreachable.field, None);
    }
}
