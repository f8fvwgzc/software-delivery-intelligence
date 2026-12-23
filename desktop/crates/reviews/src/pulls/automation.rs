//! What SDI does to pull requests without being asked. It holds for the whole workspace and is an
//! administrator's to change; what gives something away is asked for once more.

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window, div,
    relative,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{IntelligenceSettings, IntelligenceSettingsPatch, Role, Settings, UpdateSettingsRequest};
use sdi_ui::parts::{Confirm, Shape, Tone, confirm, dot, region, switch_row};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Query, Work, Working, needs, words};

pub struct Automation {
    settings: Entity<Query<Settings>>,
    work: Work,
    _settings: Subscription,
}

impl Working for Automation {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// The switches, in the order things happen to a pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Switch {
    Review,
    Draft,
    Merge,
    Gate,
}

const SWITCHES: [Switch; 4] = [Switch::Review, Switch::Draft, Switch::Merge, Switch::Gate];

impl Switch {
    fn words(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Review => (
                "auto-review",
                "Review new pull requests",
                "When one is opened or pushed to. A review stops at its findings and waits for you.",
            ),
            Self::Draft => (
                "auto-draft",
                "Draft fixes with the model",
                "For at most 10 findings that have none. Needs a model, and “Source lines to the model” under Data and \
                 privacy.",
            ),
            Self::Merge => (
                "auto-merge",
                "Merge what Dependabot opens",
                "Once nothing stands in the way. The merge still waits for an approval, unless its policy is automatic.",
            ),
            Self::Gate => (
                "merge-gate",
                "Merge only what was reviewed",
                "A merge needs a review of the newest commit without an open finding of high or critical severity. It \
                 holds for people too.",
            ),
        }
    }

    fn is_on(self, settings: &IntelligenceSettings) -> bool {
        match self {
            Self::Review => settings.auto_review,
            Self::Draft => settings.auto_draft_fixes,
            Self::Merge => settings.auto_merge == "dependabot",
            Self::Gate => settings.merge_requires_review,
        }
    }

    fn patch(self, on: bool) -> IntelligenceSettingsPatch {
        let mut patch = IntelligenceSettingsPatch::default();
        match self {
            Self::Review => patch.auto_review = Some(on),
            Self::Draft => patch.auto_draft_fixes = Some(on),
            Self::Merge => patch.auto_merge = Some(if on { "dependabot" } else { "off" }.into()),
            Self::Gate => patch.merge_requires_review = Some(on),
        }
        patch
    }

    /// Asked before a merge gets easier.
    fn question(self, on: bool) -> Option<Confirm> {
        match (self, on) {
            (Self::Merge, true) => Some(Confirm::new(
                "Merge Dependabot's pull requests?",
                "SDI asks for the merge of each one that nothing blocks, in every project of this workspace. Who \
                 approves is up to the policy for merging.",
                "Turn on",
            )),
            (Self::Gate, false) => Some(Confirm::new(
                "Merge without a review?",
                "A pull request can then be merged that SDI never looked at, in every project of this workspace.",
                "Turn off",
            )),
            _ => None,
        }
    }
}

/// How the watcher does: its state, and when it last looked.
fn watcher(settings: &IntelligenceSettings) -> (Tone, String) {
    if settings.pr_watch_interval_seconds <= 0 {
        return (Tone::Quiet, "The operator of this server turned the watcher off".into());
    }
    let every = format!("Looks at GitHub every {} s", settings.pr_watch_interval_seconds);
    if !settings.auto_review {
        return (Tone::Quiet, "Looks at GitHub only while new ones are reviewed".into());
    }
    match (&settings.pr_watch_last_error, settings.pr_watch_last_run_at) {
        (Some(error), _) => (Tone::Warn, format!("The last look failed: {error}")),
        (None, Some(at)) => (Tone::Good, format!("{every}. Last look: {}", words::ago(at))),
        (None, None) => (Tone::Quiet, format!("{every}. It did not look yet")),
    }
}

impl Automation {
    pub fn new(settings: Entity<Query<Settings>>, cx: &mut Context<Self>) -> Self {
        let seen = cx.observe(&settings, |_, _, cx| cx.notify());
        Self {
            settings,
            work: Work::default(),
            _settings: seen,
        }
    }

    fn set(&mut self, switch: Switch, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let body = UpdateSettingsRequest {
            intelligence: Some(switch.patch(on)),
            knowledge: None,
        };
        self.act(
            "settings",
            move |api| api.update_settings(&body),
            |this, answer, _, cx| this.settings.update(cx, |settings, cx| settings.put(answer, cx)),
            window,
            cx,
        );
    }

    fn switches(&self, settings: &IntelligenceSettings, cx: &mut Context<Self>) -> AnyElement {
        let off = needs(Role::Admin, cx).is_some() || self.work.any();
        let rows = SWITCHES.map(|switch| {
            let (id, label, text) = switch.words();
            let this = cx.entity();
            let change = move |on: bool, window: &mut Window, cx: &mut App| {
                let this = this.clone();
                let set = move |window: &mut Window, cx: &mut App| {
                    this.update(cx, |this, cx| this.set(switch, on, window, cx));
                };
                match switch.question(on) {
                    Some(ask) => confirm(ask, set, window, cx),
                    None => set(window, cx),
                }
            };
            switch_row(id, label, text, switch.is_on(settings), off, change, cx)
        });
        let (tone, words) = watcher(settings);
        let p = palette(cx);
        v_flex()
            .w_full()
            .children(rows)
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .px(theme::SM)
                    .py(theme::MD)
                    .gap(theme::ICON_GAP)
                    .border_t_1()
                    .border_color(p.hairline)
                    .text_size(theme::CAPTION)
                    .line_height(dp(18.))
                    .child(h_flex().flex_none().h(dp(18.)).child(dot("watcher", tone, false, &p)))
                    .child(div().flex_1().min_w_0().child(words)),
            )
            .into_any_element()
    }
}

impl Render for Automation {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let switches = region(&self.settings, Shape::Rows(4), cx, |settings, cx| {
            self.switches(&settings.intelligence, cx)
        });
        // The rows are inset; their words stand under the title of the sheet.
        let about = "What SDI does without being asked, in every project of this workspace.";
        v_flex()
            .mx(-theme::SM)
            .gap(theme::MD)
            .child(
                v_flex()
                    .px(theme::SM)
                    .gap(theme::SM)
                    .text_size(theme::BODY)
                    .line_height(relative(1.5))
                    .child(div().text_color(palette(cx).dim).child(about))
                    .children(needs(Role::Admin, cx).map(|why| div().child(why))),
            )
            .child(switches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_switch_changes_its_own_setting_only() {
        let patched = |switch: Switch, on| {
            let value = serde_json::to_value(switch.patch(on)).expect("a patch");
            value.to_string()
        };
        assert_eq!(patched(Switch::Review, true), r#"{"autoReview":true}"#);
        assert_eq!(patched(Switch::Merge, true), r#"{"autoMerge":"dependabot"}"#);
        assert_eq!(patched(Switch::Merge, false), r#"{"autoMerge":"off"}"#);
        assert_eq!(patched(Switch::Gate, false), r#"{"mergeRequiresReview":false}"#);
    }

    #[test]
    fn only_what_makes_a_merge_easier_is_asked_for_again() {
        let asked: Vec<(Switch, bool)> = SWITCHES
            .into_iter()
            .flat_map(|switch| [(switch, true), (switch, false)])
            .filter(|(switch, on)| switch.question(*on).is_some())
            .collect();
        assert_eq!(asked, [(Switch::Merge, true), (Switch::Gate, false)]);
    }

    #[test]
    fn the_watcher_says_why_it_does_not_look() {
        let mut settings = IntelligenceSettings::default();
        assert!(watcher(&settings).1.contains("operator"));
        settings.pr_watch_interval_seconds = 60;
        assert!(watcher(&settings).1.contains("only while"));
        settings.auto_review = true;
        assert_eq!(watcher(&settings).0, Tone::Quiet);
        settings.pr_watch_last_error = Some("no access".into());
        assert_eq!(
            watcher(&settings),
            (Tone::Warn, "The last look failed: no access".into())
        );
    }
}
