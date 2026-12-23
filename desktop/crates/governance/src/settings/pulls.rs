//! What SDI does to pull requests without being asked. With everything off it does nothing by itself.

use gpui::{AnyElement, Context, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, Window};
use gpui_component::v_flex;
use sdi_client::models::{IntelligenceSettings, IntelligenceSettingsPatch};
use sdi_ui::parts::{Confirm, Frame, Pick, Shape, Status, Tone, confirm, link, region};
use sdi_ui::{Route, theme, words};

use super::SettingsView;
use crate::rows::{Setting, pick_one};

/// Whose pull requests are merged without anyone asking: the word of the API, and ours.
const MERGES: [(&str, &str); 2] = [("off", "Nobody's"), ("dependabot", "Dependabot's")];

fn merges(word: &str) -> SharedString {
    MERGES
        .iter()
        .find(|(known, _)| *known == word)
        .map_or_else(|| word.to_owned().into(), |(_, label)| (*label).into())
}

/// `every minute`, `every 5 minutes`, `every 90 seconds`.
fn every(seconds: i64) -> String {
    match (seconds, seconds % 60) {
        (60, _) => "every minute".into(),
        (_, 0) => format!("every {}", words::counted(seconds / 60, "minute")),
        _ => format!("every {}", words::counted(seconds, "second")),
    }
}

/// Whether the watcher looks, in a line: it only does where reviews start by themselves.
fn watcher(settings: &IntelligenceSettings) -> (Tone, String) {
    if settings.pr_watch_interval_seconds <= 0 {
        return (
            Tone::Quiet,
            "The server does not look for new pull requests: its operator turned that off".into(),
        );
    }
    if !settings.auto_review {
        return (
            Tone::Quiet,
            "Looks for new pull requests only while reviews start by themselves".into(),
        );
    }
    let last = settings.pr_watch_last_run_at.map_or_else(
        || "has not looked yet".into(),
        |at| format!("last looked {}", words::ago(at)),
    );
    let pause = every(settings.pr_watch_interval_seconds);
    let tone = if settings.pr_watch_last_error.as_deref().is_some_and(|e| !e.is_empty()) {
        Tone::Warn
    } else {
        Tone::Good
    };
    (tone, format!("Looks for new pull requests {pause}, {last}"))
}

impl SettingsView {
    pub(super) fn pulls(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![region(&self.settings, Shape::Rows(4), cx, |settings, cx| {
            self.automation(&settings.intelligence, cx)
        })]
    }

    fn automation(&self, settings: &IntelligenceSettings, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity();
        let (tone, watching) = watcher(settings);
        let failed = settings.pr_watch_last_error.clone().filter(|error| !error.is_empty());
        let merge = MERGES
            .iter()
            .map(|(word, label)| {
                let (word, view) = (*word, view.clone());
                Pick::new(*label, move |window, cx| {
                    let patch = IntelligenceSettingsPatch {
                        auto_merge: Some(word.to_owned()),
                        ..Default::default()
                    };
                    view.update(cx, |this, cx| this.change_automation("auto-merge", patch, window, cx));
                })
                .chosen(settings.auto_merge == word)
            })
            .collect();
        v_flex()
            .gap(theme::XL)
            .child(
                Frame::new("")
                    .flush()
                    .child(
                        Setting::new("Review pull requests by itself")
                            .text("When one is opened or pushed to. The review is published only by a person.")
                            .switch("auto-review", settings.auto_review, self.why("auto-review", cx), {
                                let view = view.clone();
                                move |on, window, cx| {
                                    let patch = IntelligenceSettingsPatch {
                                        auto_review: Some(on),
                                        ..Default::default()
                                    };
                                    view.update(cx, |this, cx| this.change_automation("auto-review", patch, window, cx));
                                }
                            }),
                    )
                    .child(
                        Setting::new("Draft fixes with the language model")
                            .text("For at most 10 findings of a review. Needs the model, and source lines sent to it.")
                            .switch("auto-draft", settings.auto_draft_fixes, self.why("auto-draft", cx), {
                                let view = view.clone();
                                move |on, window, cx| {
                                    let patch = IntelligenceSettingsPatch {
                                        auto_draft_fixes: Some(on),
                                        ..Default::default()
                                    };
                                    view.update(cx, |this, cx| this.change_automation("auto-draft", patch, window, cx));
                                }
                            })
                            .below(Some(link(Route::DataPrivacy, "Data and privacy", cx))),
                    )
                    .child(
                        Setting::new("Merge by itself")
                            .text("Whose pull requests, once nothing blocks them. The policy for merging still asks first.")
                            .control(pick_one(
                                "auto-merge",
                                merges(&settings.auto_merge),
                                merge,
                                self.why("auto-merge", cx),
                            ))
                            .below(Some(link(Route::Policies, "Policies", cx))),
                    )
                    .child(
                        Setting::new("Merge only after a review")
                            .text("Of the newest commit, with no serious finding left open. Holds for people too.")
                            .switch(
                                "merge-review",
                                settings.merge_requires_review,
                                self.why("merge-review", cx),
                                move |on, window, cx| require_review(&view, on, window, cx),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .px(theme::SM)
                    .gap(theme::XS)
                    .child(Status::new(watching, tone))
                    .children(failed.map(|error| crate::rows::foot(format!("The last look failed: {error}"), cx))),
            )
            .into_any_element()
    }
}

/// Merging without a review is the one change here that takes a safety away, so it asks.
fn require_review(view: &Entity<SettingsView>, on: bool, window: &mut Window, cx: &mut gpui::App) {
    let change = {
        let view = view.clone();
        move |window: &mut Window, cx: &mut gpui::App| {
            let patch = IntelligenceSettingsPatch {
                merge_requires_review: Some(on),
                ..Default::default()
            };
            view.update(cx, |this, cx| this.change_automation("merge-review", patch, window, cx));
        }
    };
    if on {
        return change(window, cx);
    }
    confirm(
        Confirm::new(
            "Allow merges without a review?",
            "Pull requests can then be merged while nobody and nothing has read the newest commit.",
            "Allow",
        )
        .danger(),
        change,
        window,
        cx,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pause_reads_as_people_say_it() {
        assert_eq!(every(60), "every minute");
        assert_eq!(every(300), "every 5 minutes");
        assert_eq!(every(90), "every 90 seconds");
    }

    #[test]
    fn the_watcher_says_why_it_does_not_look() {
        let mut settings = IntelligenceSettings {
            pr_watch_interval_seconds: 0,
            auto_review: true,
            ..Default::default()
        };
        assert!(watcher(&settings).1.contains("operator"));
        settings.pr_watch_interval_seconds = 120;
        assert_eq!(
            watcher(&settings),
            (
                Tone::Good,
                "Looks for new pull requests every 2 minutes, has not looked yet".into()
            )
        );
        settings.pr_watch_last_error = Some("GitHub answered 502".into());
        assert_eq!(watcher(&settings).0, Tone::Warn);
        settings.auto_review = false;
        assert_eq!(watcher(&settings).0, Tone::Quiet);
    }
}
