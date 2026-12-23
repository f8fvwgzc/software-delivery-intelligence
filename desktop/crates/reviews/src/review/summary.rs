//! What the change is for and what it touches, as it is posted over the comments.

use gpui::{AnyElement, App, IntoElement, Window};
use sdi_client::models::Review;
use sdi_ui::parts::{Facts, Frame, Person, cell, columns, empty, markdown};
use sdi_ui::theme::dp;
use sdi_ui::{icons, words};

/// Who wrote the text: the rules fill in a form, a model puts it in its own words.
fn writer(reasoner: &str) -> String {
    match reasoner {
        "" | "heuristic" => "The rules".into(),
        "claude" => "Claude".into(),
        other => other.to_owned(),
    }
}

/// Who started it. The watcher is not a person.
fn started_by(review: &Review) -> AnyElement {
    match review.requested_by.as_str() {
        "watcher" => "SDI, when it came".into_any_element(),
        person => Person::new(person.to_owned()).into_any_element(),
    }
}

pub fn view(review: &Review, window: &Window, cx: &App) -> AnyElement {
    let text = review.summary.clone().filter(|text| !text.trim().is_empty());
    let main = match text {
        Some(text) => Frame::new("").child(markdown("summary", text, cx)),
        None => {
            let words = "This review has no text about the change.";
            Frame::new("")
                .flush()
                .child(empty(icons::documents(), "No summary", words, None, cx))
        }
    };
    let facts = Facts::new()
        .label_width(dp(84.))
        .fact("Started", cell::ago(review.created_at, cx))
        .fact("By", started_by(review))
        .fact("Read", words::counted(review.files_reviewed, "file"))
        .fact("Written by", writer(&review.reasoner));
    columns(
        main,
        Frame::new("This review").child(facts).into_any_element(),
        window,
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reasoner_has_a_name() {
        assert_eq!(writer("heuristic"), "The rules");
        assert_eq!(writer("claude"), "Claude");
        assert_eq!(writer("gpt-x"), "gpt-x");
    }
}
