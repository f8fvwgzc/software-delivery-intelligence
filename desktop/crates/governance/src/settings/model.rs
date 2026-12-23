//! The language model: whether one answers, which, with whose key, and what it may use in a day.

use gpui::{AnyElement, AppContext as _, Context, IntoElement, ParentElement as _, SharedString, Styled as _, Window};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{
    DataControls, IntelligenceSettings, IntelligenceSettingsPatch, ReasonerTest, SetReasonerKeyRequest,
};
use sdi_ui::parts::{
    Confirm, Frame, Off as _, Pick, Shape, Status, Tone, button, confirm, ghost, link, open_dialog, region,
};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Route, Working, toast, words};

use super::model_forms::{KeyForm, ModelForm};
use super::{SettingsView, intelligence};
use crate::number::{Number, ask_number};
use crate::rows::{Setting, foot, pick_one};
use crate::workspace;

/// Who answers: the word of the API, and ours.
const ANSWERS: [(&str, &str); 2] = [("heuristic", "SDI's own rules"), ("claude", "Language model")];

/// Who the model is asked from.
pub(super) const PROVIDERS: [(&str, &str); 2] =
    [("anthropic", "Anthropic"), ("openai_compatible", "OpenAI compatible")];

pub(super) fn label(words: &[(&'static str, &'static str)], word: &str) -> SharedString {
    words
        .iter()
        .find(|(known, _)| *known == word)
        .map_or_else(|| word.to_owned().into(), |(_, label)| (*label).into())
}

/// Whose key is used, in a sentence.
fn key_words(settings: &IntelligenceSettings, controls: &DataControls) -> String {
    let hint = controls
        .reasoner_key_hint
        .as_deref()
        .unwrap_or_default()
        .trim_start_matches('…');
    match (controls.reasoner_key_configured, settings.api_key_configured) {
        (true, _) if hint.is_empty() => "This workspace's own.".into(),
        (true, _) => format!("This workspace's own, ends in {hint}."),
        (false, true) => "The one of the server's operator.".into(),
        (false, false) => "None: the model cannot be asked.".into(),
    }
}

/// How the last test went, for people.
fn verdict(test: &ReasonerTest) -> (Tone, String) {
    match test.status.as_str() {
        "ok" => (
            Tone::Good,
            format!(
                "{} answered in {} ms, {} tokens",
                test.model.as_deref().unwrap_or("The model"),
                words::number(test.latency_ms),
                words::number(test.input_tokens + test.output_tokens)
            ),
        ),
        "off" => (Tone::Quiet, "Turned off in Data and privacy".into()),
        "heuristic" => (Tone::Quiet, "Not asked: SDI's own rules answer".into()),
        "no_key" => (Tone::Warn, "There is no API key".into()),
        "no_model" => (Tone::Warn, "No model is chosen".into()),
        "cap_reached" => (Tone::Warn, "Today's tokens are used up".into()),
        "identity_unavailable" => (Tone::Bad, "The key could not be read".into()),
        _ => (Tone::Bad, "The provider did not answer".into()),
    }
}

impl SettingsView {
    pub(super) fn model(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![region(&self.settings, Shape::Rows(5), cx, |settings, cx| {
            region(&self.controls, Shape::Rows(5), cx, |controls, cx| {
                self.model_rows(&settings.intelligence, controls, cx)
            })
        })]
    }

    fn model_rows(
        &self,
        settings: &IntelligenceSettings,
        controls: &DataControls,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = cx.entity();
        let forbidden = controls.reasoner == "off";
        let answers = ANSWERS
            .iter()
            .map(|(word, label)| {
                let (word, view) = (*word, view.clone());
                Pick::new(*label, move |window, cx| {
                    let patch = IntelligenceSettingsPatch {
                        reasoner: Some(word.to_owned()),
                        ..Default::default()
                    };
                    view.update(cx, |this, cx| this.change_automation("reasoner", patch, window, cx));
                })
                .chosen(settings.reasoner == word)
            })
            .collect();
        let off = "Data and privacy does not allow a language model";
        let why = self.why("reasoner", cx).or_else(|| forbidden.then(|| off.into()));
        let who = Setting::new("Who answers")
            .text("In negotiations and reviews. Without a model, SDI's own rules do.")
            .control(pick_one("reasoner", label(&ANSWERS, &settings.reasoner), answers, why))
            .below(forbidden.then(|| {
                h_flex()
                    .gap(theme::XS)
                    .child(foot(format!("{off}."), cx))
                    .child(link(Route::DataPrivacy, "Open it", cx))
                    .into_any_element()
            }));
        Frame::new("")
            .flush()
            .child(who)
            .child(self.which(settings, cx))
            .child(self.key(settings, controls, cx))
            .child(self.tokens(settings, cx))
            .child(self.test(cx))
            .into_any_element()
    }

    fn which(&self, settings: &IntelligenceSettings, cx: &mut Context<Self>) -> Setting {
        let model = words::or_none(&settings.reasoner_model);
        let mut text = format!("{model} from {}", label(&PROVIDERS, &settings.reasoner_provider));
        if settings.reasoner_provider != "anthropic" && !settings.reasoner_base_url.is_empty() {
            text = format!("{model} at {}", settings.reasoner_base_url);
        }
        let (current, query) = (settings.clone(), self.settings.clone());
        Setting::new("Model").text(text).control(
            button("model", "Change…")
                .on_click(move |_, window, cx| {
                    let (current, query) = (current.clone(), query.clone());
                    let view = cx.new(|cx| ModelForm::new(current, query, window, cx));
                    open_dialog("Model", dp(440.), view, window, cx);
                })
                .off(self.why("model", cx)),
        )
    }

    fn key(&self, settings: &IntelligenceSettings, controls: &DataControls, cx: &mut Context<Self>) -> Setting {
        let own = controls.reasoner_key_configured;
        let (query, all) = (self.controls.clone(), self.settings.clone());
        let set = button("set-key", if own { "Replace…" } else { "Set…" }).on_click(move |_, window, cx| {
            let (query, all) = (query.clone(), all.clone());
            let view = cx.new(|cx| KeyForm::new(query, all, window, cx));
            open_dialog("API key", dp(420.), view, window, cx);
        });
        let remove = own.then(|| {
            ghost("remove-key", "Remove")
                .loading(self.work.is("remove-key"))
                .on_click(cx.listener(|_, _, window, cx| {
                    let view = cx.entity();
                    confirm(
                        Confirm::new(
                            "Remove the API key?",
                            "The server's own key is used, if it has one. Without any, SDI's own rules answer.",
                            "Remove",
                        )
                        .danger(),
                        move |window, cx| view.update(cx, |this, cx| this.remove_key(window, cx)),
                        window,
                        cx,
                    );
                }))
                .off(self.why("key", cx))
        });
        Setting::new("API key").text(key_words(settings, controls)).control(
            h_flex()
                .gap(theme::XS)
                .children(remove)
                .child(set.off(self.why("key", cx))),
        )
    }

    fn remove_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = workspace(cx);
        let none = SetReasonerKeyRequest { api_key: String::new() };
        self.act(
            "remove-key",
            move |api| api.set_reasoner_key(&workspace, &none),
            |this, controls, window, cx| {
                this.controls.update(cx, |query, cx| query.put(controls, cx));
                this.settings.update(cx, |query, cx| query.refetch(cx));
                toast::ok("The key is removed", window, cx);
            },
            window,
            cx,
        );
    }

    fn tokens(&self, settings: &IntelligenceSettings, cx: &mut Context<Self>) -> Setting {
        let cap = settings.reasoner_daily_token_cap;
        let used = self.stats.read(cx).value().map(|stats| {
            format!(
                "{} used today in {}. When they are gone, SDI's own rules answer until midnight UTC.",
                words::number(stats.reasoner_tokens_today),
                words::counted(stats.reasoner_calls_today, "call")
            )
        });
        let query = self.settings.clone();
        let change = button("tokens", words::number(cap)).on_click(move |_, window, cx| {
            let query = query.clone();
            ask_number(
                Number {
                    title: "Tokens a day",
                    label: "Tokens",
                    hint: "Of all questions and answers in this workspace together, from midnight UTC.",
                    value: cap as f64,
                    min: 1.,
                    max: f64::MAX,
                    fraction: false,
                },
                |api, tokens| {
                    api.update_settings(&intelligence(IntelligenceSettingsPatch {
                        reasoner_daily_token_cap: Some(tokens as i64),
                        ..Default::default()
                    }))
                },
                move |settings, _, cx| query.update(cx, |query, cx| query.put(settings, cx)),
                window,
                cx,
            );
        });
        Setting::new("Tokens a day")
            .text(used.unwrap_or_else(|| "When they are gone, SDI's own rules answer until midnight UTC.".into()))
            .control(change.off(self.why("tokens", cx)))
    }

    fn test(&self, cx: &mut Context<Self>) -> Setting {
        let said = self.tested.as_ref().map(|test| {
            let (tone, words) = verdict(test);
            let detail = (test.status != "ok" && !test.message.is_empty()).then(|| foot(test.message.clone(), cx));
            v_flex()
                .pt(theme::XS)
                .gap(dp(2.))
                .child(Status::new(words, tone))
                .children(detail)
                .into_any_element()
        });
        let ask = button("test-model", "Test")
            .loading(self.work.is("test"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.tested = None;
                this.act(
                    "test",
                    |api| api.test_reasoner(),
                    |this, test, _, cx| {
                        this.tested = Some(test);
                        this.stats.update(cx, |query, cx| query.refetch(cx));
                    },
                    window,
                    cx,
                );
            }));
        Setting::new("Try it")
            .text("Sends one short question to the model as it is set here.")
            .control(ask.off(sdi_ui::needs(sdi_client::models::Role::Admin, cx)))
            .below(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whose_key_is_used_is_said() {
        let (mut settings, mut controls) = (IntelligenceSettings::default(), DataControls::default());
        assert_eq!(key_words(&settings, &controls), "None: the model cannot be asked.");
        settings.api_key_configured = true;
        assert_eq!(key_words(&settings, &controls), "The one of the server's operator.");
        controls.reasoner_key_configured = true;
        controls.reasoner_key_hint = Some("…9f2c".into());
        assert_eq!(key_words(&settings, &controls), "This workspace's own, ends in 9f2c.");
    }

    #[test]
    fn a_failed_test_names_its_reason() {
        let test = |status: &str| {
            verdict(&ReasonerTest {
                status: status.into(),
                ..Default::default()
            })
        };
        assert_eq!(test("cap_reached"), (Tone::Warn, "Today's tokens are used up".into()));
        assert_eq!(test("something new").0, Tone::Bad);
    }
}
