//! How proposals are ranked, and how much of a repository a scan reads.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::InputState;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{IntelligenceSettings, IntelligenceSettingsPatch, KnowledgeSettings, KnowledgeSettingsPatch};
use sdi_client::models::{ScoreWeights, Settings};
use sdi_ui::parts::{
    Frame, Off as _, Shape, button, close_dialog, dialog_body, listen, open_dialog, primary, region, stack, text_input,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Query, Work, Working, words};

use super::{SettingsView, intelligence, knowledge};
use crate::number::{Number, ask_number};
use crate::rows::{Setting, refused};

/// What an option is measured by, in the order the server lists it.
const PARTS: [&str; 7] = [
    "Architecture fit",
    "Similar projects",
    "Success so far",
    "Security",
    "Cost",
    "Earlier decisions",
    "Used recently",
];

/// What the server starts with, where nobody has chosen anything.
const USUAL: [f64; 7] = [0.2, 0.2, 0.1, 0.15, 0.15, 0.1, 0.1];

fn shares(weights: &ScoreWeights) -> [f64; 7] {
    [
        weights.architecture_fit,
        weights.semantic_similarity,
        weights.success,
        weights.security,
        weights.cost,
        weights.policy,
        weights.recency,
    ]
}

fn weights(shares: [f64; 7]) -> ScoreWeights {
    let [
        architecture_fit,
        semantic_similarity,
        success,
        security,
        cost,
        policy,
        recency,
    ] = shares;
    ScoreWeights {
        architecture_fit,
        semantic_similarity,
        success,
        security,
        cost,
        policy,
        recency,
    }
}

/// The parts from the heaviest down: `Architecture fit 20 %, similar projects 20 %, …`.
fn in_words(weights: &ScoreWeights) -> String {
    let mut parts: Vec<(&str, f64)> = PARTS.into_iter().zip(shares(weights)).collect();
    parts.sort_by(|a, b| b.1.total_cmp(&a.1));
    let line = parts
        .iter()
        .map(|(name, share)| format!("{} {}", name.to_lowercase(), words::percent(*share)))
        .collect::<Vec<_>>()
        .join(", ");
    let mut letters = line.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// The percents that were typed, if they are seven numbers that make 100.
fn typed(fields: &[String]) -> Result<[f64; 7], String> {
    let mut shares = [0.; 7];
    let mut sum = 0.;
    for ((share, text), name) in shares.iter_mut().zip(fields).zip(PARTS) {
        let percent = text
            .trim()
            .trim_end_matches('%')
            .trim_end()
            .parse::<f64>()
            .ok()
            .filter(|n| (0. ..=100.).contains(n))
            .ok_or_else(|| format!("{name} has to be a number from 0 to 100."))?;
        *share = percent / 100.;
        sum += percent;
    }
    let off = sum - 100.;
    if off.abs() > 0.05 {
        let (much, words) = (off.abs(), if off > 0. { "too much" } else { "missing" });
        let much = if much.fract() < 0.05 {
            format!("{much:.0}")
        } else {
            format!("{much:.1}")
        };
        return Err(format!("Together they have to make 100%: {much}% {words}."));
    }
    Ok(shares)
}

impl SettingsView {
    pub(super) fn ranking(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        vec![region(&self.settings, Shape::Rows(7), cx, |settings, cx| {
            stack([
                self.proposals(&settings.intelligence, cx),
                self.scans(&settings.knowledge, cx),
            ])
            .into_any_element()
        })]
    }

    fn proposals(&self, settings: &IntelligenceSettings, cx: &mut Context<Self>) -> AnyElement {
        let now = settings.default_weights.clone().unwrap_or_else(|| weights(USUAL));
        let (text, query) = (in_words(&now), self.settings.clone());
        let weigh = button("weights", "Change…").on_click(move |_, window, cx| {
            let (now, query) = (now.clone(), query.clone());
            let view = cx.new(|cx| WeightsForm::new(&now, query, window, cx));
            open_dialog("What counts in a ranking", dp(380.), view, window, cx);
        });
        let ceiling = settings.cost_ceiling_usd;
        Frame::new("Ranking of proposals")
            .flush()
            .child(
                Setting::new("What counts")
                    .text(text)
                    .control(weigh.off(self.why("weights", cx))),
            )
            .child(
                Setting::new("Cost a month")
                    .text("Options that cost more than this rank lower.")
                    .control(self.number(
                        "ceiling",
                        words::dollars(ceiling),
                        Number {
                            title: "Cost a month",
                            label: "US dollars",
                            hint: "Options above it rank lower, unless a negotiation says otherwise.",
                            value: ceiling,
                            min: 1.,
                            max: f64::MAX,
                            fraction: true,
                        },
                        |dollars| {
                            intelligence(IntelligenceSettingsPatch {
                                cost_ceiling_usd: Some(dollars),
                                ..Default::default()
                            })
                        },
                        cx,
                    )),
            )
            .into_any_element()
    }

    fn scans(&self, settings: &KnowledgeSettings, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity();
        let whole = |title, label, hint, value: i64, max: f64| Number {
            title,
            label,
            hint,
            value: value as f64,
            min: 1.,
            max,
            fraction: false,
        };
        Frame::new("Scans")
            .flush()
            .child(
                Setting::new("Files of a scan")
                    .text("The most files that are read. What matters most is read first.")
                    .control(self.number(
                        "files",
                        words::number(settings.scan_max_files),
                        whole(
                            "Files of a scan",
                            "Files",
                            "At most 2,000. A larger scan takes longer.",
                            settings.scan_max_files,
                            2_000.,
                        ),
                        |n| {
                            knowledge(KnowledgeSettingsPatch {
                                scan_max_files: Some(n as i64),
                                ..Default::default()
                            })
                        },
                        cx,
                    )),
            )
            .child(
                Setting::new("Size of a file")
                    .text("Larger files are listed, but not read.")
                    .control(self.number(
                        "bytes",
                        words::bytes(settings.scan_max_file_bytes),
                        whole(
                            "Size of a file",
                            "Bytes",
                            "At most 5,000,000. 200,000 is about 4,000 lines of code.",
                            settings.scan_max_file_bytes,
                            5_000_000.,
                        ),
                        |n| {
                            knowledge(KnowledgeSettingsPatch {
                                scan_max_file_bytes: Some(n as i64),
                                ..Default::default()
                            })
                        },
                        cx,
                    )),
            )
            .child(
                Setting::new("Files at once")
                    .text("How many are read from GitHub at the same time.")
                    .control(self.number(
                        "at-once",
                        words::number(settings.scan_concurrency),
                        whole(
                            "Files at once",
                            "Files",
                            "At most 32. More is faster, and uses up GitHub's hourly limit sooner.",
                            settings.scan_concurrency,
                            32.,
                        ),
                        |n| {
                            knowledge(KnowledgeSettingsPatch {
                                scan_concurrency: Some(n as i64),
                                ..Default::default()
                            })
                        },
                        cx,
                    )),
            )
            .child(
                Setting::new("Runs of a pipeline")
                    .text("How many of the newest CI runs are read each time.")
                    .control(self.number(
                        "runs",
                        words::number(settings.pipeline_runs_limit),
                        whole(
                            "Runs of a pipeline",
                            "Runs",
                            "At most 100. The CI figures of a project are made of these.",
                            settings.pipeline_runs_limit,
                            100.,
                        ),
                        |n| {
                            knowledge(KnowledgeSettingsPatch {
                                pipeline_runs_limit: Some(n as i64),
                                ..Default::default()
                            })
                        },
                        cx,
                    )),
            )
            .child(
                Setting::new("Ask GitHub only for what changed")
                    .text("Keeps GitHub's answers, which saves its hourly limit.")
                    .switch(
                        "cache",
                        settings.cache_github,
                        self.why("cache", cx),
                        move |on, window, cx| {
                            let body = knowledge(KnowledgeSettingsPatch {
                                cache_github: Some(on),
                                ..Default::default()
                            });
                            view.update(cx, |this, cx| this.change("cache", body, window, cx));
                        },
                    ),
            )
            .into_any_element()
    }

    /// A number at the right of a setting: a click asks for another one.
    fn number(
        &self,
        id: &'static str,
        shown: String,
        ask: Number,
        body: impl Fn(f64) -> sdi_client::models::UpdateSettingsRequest + Copy + Send + Sync + 'static,
        cx: &App,
    ) -> AnyElement {
        let query = self.settings.clone();
        button(id, shown)
            .on_click(move |_, window, cx| {
                let query = query.clone();
                ask_number(
                    ask.clone(),
                    move |api, n| api.update_settings(&body(n)),
                    move |settings, _, cx| query.update(cx, |query, cx| query.put(settings, cx)),
                    window,
                    cx,
                );
            })
            .off(self.why(id, cx))
    }
}

/// Seven percents that make a hundred.
struct WeightsForm {
    settings: Entity<Query<Settings>>,
    fields: Vec<Entity<InputState>>,
    refused: Option<SharedString>,
    work: Work,
    _typed: Vec<Subscription>,
}

impl Working for WeightsForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl WeightsForm {
    fn new(now: &ScoreWeights, settings: Entity<Query<Settings>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fields: Vec<_> = shares(now)
            .into_iter()
            .map(|share| {
                let percent = (share * 1_000.).round() / 10.;
                cx.new(|cx| InputState::new(window, cx).default_value(format!("{percent}")))
            })
            .collect();
        let all: Vec<_> = fields.iter().collect();
        let typed = listen(&all, |form| &mut form.refused, Self::save, window, cx);
        Self {
            settings,
            fields,
            refused: None,
            work: Work::default(),
            _typed: typed,
        }
    }

    fn read(&self, cx: &App) -> Result<[f64; 7], String> {
        let fields: Vec<String> = self.fields.iter().map(|f| f.read(cx).value().to_string()).collect();
        typed(&fields)
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(shares) = self.read(cx) else { return };
        let body = intelligence(IntelligenceSettingsPatch {
            default_weights: Some(weights(shares)),
            ..Default::default()
        });
        self.act_or(
            "save",
            move |api| api.update_settings(&body),
            |this, settings, window, cx| {
                this.settings.update(cx, |query, cx| query.put(settings, cx));
                close_dialog(window, cx);
            },
            |this, error, _, _| this.refused = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for WeightsForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let read = self.read(cx);
        let rows = PARTS.iter().zip(&self.fields).map(|(name, field)| {
            h_flex()
                .gap(theme::SM)
                .child(div().flex_1().child(*name))
                .child(div().w(dp(76.)).child(text_input(field)))
                .child(div().text_color(p.dim).child("%"))
        });
        let (sum, color) = match &read {
            Ok(_) => ("Together 100%.".to_owned(), p.dim),
            Err(why) => (why.clone(), p.bad),
        };
        let content = v_flex()
            .gap(theme::SM)
            .children(refused(&self.refused, cx))
            .children(rows)
            .child(
                div()
                    .pt(theme::XS)
                    .text_size(theme::CAPTION)
                    .text_color(color)
                    .child(sum),
            );
        dialog_body(
            content,
            [
                button("weights-cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("weights-save", "Save")
                    .loading(self.work.is("save"))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .off(read.err().map(Into::into)),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_keep_their_place() {
        assert_eq!(shares(&weights(USUAL)), USUAL);
        assert_eq!((weights(USUAL).security, weights(USUAL).success), (0.15, 0.1));
    }

    #[test]
    fn the_heaviest_part_is_named_first() {
        let line = in_words(&weights([0.1, 0.1, 0.1, 0.4, 0.1, 0.1, 0.1]));
        assert!(line.starts_with("Security 40"), "{line}");
        assert!(line.contains("architecture fit 10"), "{line}");
    }

    #[test]
    fn percents_have_to_make_a_hundred() {
        let fields = |words: [&str; 7]| typed(&words.map(String::from));
        assert_eq!(fields(["20", "20 %", "10", "15", "15", "10", "10"]), Ok(USUAL));
        assert_eq!(
            fields(["20", "20", "15", "15", "10", "10", "6"]),
            Err("Together they have to make 100%: 4% missing.".into())
        );
        assert_eq!(
            fields(["20.5", "20", "15", "15", "10", "10", "10"]),
            Err("Together they have to make 100%: 0.5% too much.".into())
        );
        assert_eq!(
            fields(["x", "20", "15", "15", "10", "10", "10"]),
            Err("Architecture fit has to be a number from 0 to 100.".into())
        );
    }
}
