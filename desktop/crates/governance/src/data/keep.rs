//! What of the code is kept, what a language model may see, and how long the audit trail goes back.

use gpui::{AnyElement, App, Context, IntoElement, ParentElement as _, SharedString, Styled as _};
use gpui_component::h_flex;
use sdi_client::models::{DataControls, UpdateDataControlsRequest};
use sdi_ui::parts::{Frame, Off as _, Pick, button, ghost};
use sdi_ui::{theme, words};

use super::DataView;
use crate::number::{Number, ask_number};
use crate::rows::{Setting, pick_one};
use crate::settings::{self, Part};
use crate::workspace;

/// How the contents of files are kept: the word of the API, ours, and what it means.
const CACHES: [(&str, &str, &str); 3] = [
    (
        "none",
        "Never",
        "Every file is read from GitHub each time it is opened.",
    ),
    (
        "session",
        "For a while",
        "A file that was opened is kept for the time below, or until its project is disconnected.",
    ),
    (
        "persistent",
        "Always",
        "A file that was opened is kept until its project is disconnected.",
    ),
];

/// `24 hours`, `3 days`.
pub(super) fn hours(n: i64) -> String {
    if n > 24 && n % 24 == 0 {
        words::counted(n / 24, "day")
    } else {
        words::counted(n, "hour")
    }
}

pub(super) fn days(n: i64) -> String {
    if n == 0 {
        "Forever".into()
    } else {
        words::counted(n, "day")
    }
}

impl DataView {
    pub(super) fn keep(&self, controls: &DataControls, cx: &mut Context<Self>) -> [AnyElement; 2] {
        [self.kept(controls, cx), self.sent(controls, cx)]
    }

    fn kept(&self, controls: &DataControls, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity();
        let current = CACHES.iter().find(|(word, ..)| *word == controls.code_cache);
        let picks = CACHES
            .iter()
            .map(|(word, label, _)| {
                let view = view.clone();
                Pick::new(*label, move |window, cx| {
                    let body = UpdateDataControlsRequest {
                        code_cache: Some((*word).to_owned()),
                        ..Default::default()
                    };
                    view.update(cx, |this, cx| this.change("cache", body, window, cx));
                })
                .chosen(controls.code_cache == *word)
            })
            .collect();
        let shown = current.map_or_else(
            || SharedString::from(controls.code_cache.clone()),
            |(_, label, _)| (*label).into(),
        );
        let mut frame = Frame::new("Kept on the server").flush().child(
            Setting::new("Contents of files")
                .text(current.map_or("", |(.., means)| *means))
                .control(pick_one("cache", shown, picks, self.why("cache", cx))),
        );
        if controls.code_cache == "session" {
            frame = frame.child(
                Setting::new("For how long")
                    .text("Counted from when it was read from GitHub.")
                    .control(self.number(
                        "ttl",
                        hours(controls.code_cache_ttl_hours),
                        Number {
                            title: "How long files are kept",
                            label: "Hours",
                            hint: "From 1 hour to 8,760, which is a year.",
                            value: controls.code_cache_ttl_hours as f64,
                            min: 1.,
                            max: 8_760.,
                            fraction: false,
                        },
                        |n| UpdateDataControlsRequest {
                            code_cache_ttl_hours: Some(n as i64),
                            ..Default::default()
                        },
                        cx,
                    )),
            );
        }
        frame
            .child(
                Setting::new("Only short excerpts for search")
                    .text("At most 400 characters of each place, from the next scan on. Search finds less.")
                    .switch(
                        "excerpts",
                        controls.minimal_chunks,
                        self.why("excerpts", cx),
                        move |on, window, cx| {
                            let body = UpdateDataControlsRequest {
                                minimal_chunks: Some(on),
                                ..Default::default()
                            };
                            view.update(cx, |this, cx| this.change("excerpts", body, window, cx));
                        },
                    ),
            )
            .child(
                Setting::new("Audit trail")
                    .text("Older entries are deleted.")
                    .control(self.number(
                        "retention",
                        days(controls.audit_retention_days),
                        Number {
                            title: "How long the audit trail is kept",
                            label: "Days",
                            hint: "Up to 3,650, which is ten years. 0 keeps everything.",
                            value: controls.audit_retention_days as f64,
                            min: 0.,
                            max: 3_650.,
                            fraction: false,
                        },
                        |n| UpdateDataControlsRequest {
                            audit_retention_days: Some(n as i64),
                            ..Default::default()
                        },
                        cx,
                    )),
            )
            .into_any_element()
    }

    fn sent(&self, controls: &DataControls, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity();
        let allowed = controls.reasoner != "off";
        let lines = {
            let first = (!allowed).then(|| SharedString::from("Allow a language model first"));
            self.why("lines", cx).or(first)
        };
        Frame::new("Sent to a language model")
            .action(ghost("model-settings", "Which model").on_click(|_, _, cx| settings::show(Part::Model, cx)))
            .flush()
            .child(
                Setting::new("Allow a language model")
                    .text("It gets findings, options and facts, never whole files. Off sends nothing.")
                    .switch("reasoner", allowed, self.why("reasoner", cx), {
                        let view = view.clone();
                        move |on, window, cx| {
                            let body = UpdateDataControlsRequest {
                                reasoner: Some(if on { "claude" } else { "off" }.to_owned()),
                                ..Default::default()
                            };
                            view.update(cx, |this, cx| this.change("reasoner", body, window, cx));
                        }
                    }),
            )
            .child(
                Setting::new("Send source lines")
                    .text("At most 120 lines around a finding, secrets taken out. Drafting a fix needs it.")
                    .switch(
                        "lines",
                        allowed && controls.code_to_model != "off",
                        lines,
                        move |on, window, cx| {
                            let body = UpdateDataControlsRequest {
                                code_to_model: Some(if on { "changed_lines" } else { "off" }.to_owned()),
                                ..Default::default()
                            };
                            view.update(cx, |this, cx| this.change("lines", body, window, cx));
                        },
                    ),
            )
            .into_any_element()
    }

    fn number(
        &self,
        id: &'static str,
        shown: String,
        ask: Number,
        body: impl Fn(f64) -> UpdateDataControlsRequest + Copy + Send + Sync + 'static,
        cx: &App,
    ) -> AnyElement {
        let query = self.controls.clone();
        let change = button(id, shown).on_click(move |_, window, cx| {
            let (query, workspace) = (query.clone(), workspace(cx));
            ask_number(
                ask.clone(),
                move |api, n| api.update_data_controls(&workspace, &body(n)),
                move |controls, _, cx| query.update(cx, |query, cx| query.put(controls, cx)),
                window,
                cx,
            );
        });
        h_flex()
            .gap(theme::XS)
            .child(change.off(self.why(id, cx)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_reads_in_the_unit_people_use() {
        assert_eq!(hours(1), "1 hour");
        assert_eq!(hours(24), "24 hours");
        assert_eq!(hours(72), "3 days");
        assert_eq!(hours(36), "36 hours");
        assert_eq!(days(0), "Forever");
        assert_eq!(days(365), "365 days");
    }
}
