//! One option from close by: why, what its score is made of, what it costs, what would run, which files, and what the ranking
//! relies on.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div, relative,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{EvidenceKind, Proposal, ProposalOption, ScoreBreakdown, ScoreWeights};
use sdi_ui::parts::{Col, Frame, ListRow, Meter, Table, TableRow, Tag, Tone, cell, mono, note, tabs};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Route, icons, words};

use super::{ProposalView, budget};
use crate::states;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Why,
    Score,
    Cost,
    Plan,
    Files,
    Evidence,
}

impl Tab {
    const ALL: [Self; 6] = [
        Self::Why,
        Self::Score,
        Self::Cost,
        Self::Plan,
        Self::Files,
        Self::Evidence,
    ];
}

struct Signal {
    name: &'static str,
    score: fn(&ScoreBreakdown) -> f64,
    weight: fn(&ScoreWeights) -> f64,
}

/// What the score is made of (CONTRACT.md §6).
const SIGNALS: [Signal; 7] = [
    Signal {
        name: "Suits this kind of project",
        score: |s| s.semantic_similarity,
        weight: |w| w.semantic_similarity,
    },
    Signal {
        name: "Agrees with your decisions",
        score: |s| s.policy,
        weight: |w| w.policy,
    },
    Signal {
        name: "Track record",
        score: |s| s.success,
        weight: |w| w.success,
    },
    Signal {
        name: "Fits what is there",
        score: |s| s.architecture_fit,
        weight: |w| w.architecture_fit,
    },
    Signal {
        name: "Used recently",
        score: |s| s.recency,
        weight: |w| w.recency,
    },
    Signal {
        name: "Low cost",
        score: |s| s.cost,
        weight: |w| w.cost,
    },
    Signal {
        name: "Security",
        score: |s| s.security,
        weight: |w| w.security,
    },
];

/// What the lines of a cost model add up to, when that is not the estimate.
fn mismatch(option: &ProposalOption) -> Option<f64> {
    let sum: f64 = option.cost_breakdown.iter().map(|line| line.monthly_usd).sum();
    let differs = (sum - option.estimated_monthly_cost_usd).abs() > 0.005;
    (!option.cost_breakdown.is_empty() && differs).then_some(sum)
}

impl ProposalView {
    pub(super) fn option(&self, proposal: &Proposal, option: &ProposalOption, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let count = |n: usize| (n > 0).then_some(n as i64);
        let names = [
            ("Why", None),
            ("Score", None),
            ("Cost", None),
            ("Plan", count(option.plan.len())),
            ("Files", (option.artifact_count > 0).then_some(option.artifact_count)),
            ("Evidence", count(option.evidence.len())),
        ];
        let at = Tab::ALL.iter().position(|tab| *tab == self.tab).unwrap_or_default();
        let pick = move |ix: usize, _: &mut gpui::Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                this.tab = Tab::ALL.get(ix).copied().unwrap_or_default();
                this.follow_files(cx);
                cx.notify();
            })
            .ok();
        };
        let tabs = tabs("option", names, at, pick, cx);
        let content = match self.tab {
            Tab::Why => why(option, cx),
            Tab::Score => signals(option.score.as_ref(), proposal.weights.as_ref(), cx),
            Tab::Cost => cost(option, budget::of(proposal), cx),
            Tab::Plan => plan(option, cx),
            Tab::Files => self.files(proposal, option, cx),
            Tab::Evidence => evidence(option, cx),
        };
        let p = palette(cx);
        let summary = div()
            .max_w(theme::READING_WIDTH)
            .text_size(theme::BODY)
            .line_height(relative(1.5))
            .child(option.summary.clone());
        v_flex()
            .w_full()
            .gap(theme::MD)
            .child(
                v_flex()
                    .px(theme::SM)
                    .gap(theme::XS)
                    .child(
                        div()
                            .text_size(theme::HEADING)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(option.title.clone()),
                    )
                    .when(option.summary != option.title, |s| s.child(summary)),
            )
            .child(div().w_full().px(theme::SM).child(tabs))
            .child(content)
            .into_any_element()
    }
}

fn why(option: &ProposalOption, cx: &App) -> AnyElement {
    let p = palette(cx);
    let points = |name: &'static str, sign: &'static str, points: &[String], none: &'static str| {
        let rows = points.iter().map(|point| {
            h_flex()
                .items_start()
                .gap(theme::SM)
                .child(div().flex_none().w(dp(8.)).text_color(p.dim).child(sign))
                .child(div().flex_1().min_w_0().child(point.clone()))
        });
        v_flex()
            .flex_1()
            .min_w_0()
            .gap(dp(6.))
            .child(div().text_size(theme::CAPTION).text_color(p.dim).child(name))
            .children(rows)
            .when(points.is_empty(), |s| s.child(div().text_color(p.dim).child(none)))
    };
    let sides = h_flex()
        .w_full()
        .items_start()
        .gap(theme::XXL)
        .line_height(relative(1.45))
        .child(points("For it", "+", &option.pros, "Nothing in particular"))
        .child(points("Against it", "−", &option.cons, "Nothing in particular"));
    let missing = budget::missing(option);
    let missing = (!missing.is_empty()).then(|| {
        v_flex()
            .gap(dp(6.))
            .child(
                div()
                    .text_size(theme::CAPTION)
                    .text_color(p.dim)
                    .child("This project does not have yet"),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(dp(6.))
                    .children(missing.into_iter().map(|r| Tag::new(r).mono().tone(Tone::Plain))),
            )
    });
    Frame::new("")
        .child(sides)
        .children(missing.map(IntoElement::into_any_element))
        .into_any_element()
}

/// The parts of the score and how much each counts.
fn signals(score: Option<&ScoreBreakdown>, weights: Option<&ScoreWeights>, cx: &App) -> AnyElement {
    let p = palette(cx);
    let Some(score) = score else {
        return quiet("This option was not scored.", cx);
    };
    let rows = v_flex()
        .w_full()
        .max_w(dp(560.))
        .gap(theme::SM)
        .text_size(theme::BODY)
        .children(SIGNALS.iter().map(|signal| {
            let value = (signal.score)(score);
            h_flex()
                .w_full()
                .gap(theme::MD)
                .font_features(theme::tabular())
                .child(div().flex_none().w(dp(180.)).truncate().child(signal.name))
                .child(div().flex_1().child(Meter::new(value, Tone::Quiet)))
                .child(div().flex_none().w(dp(34.)).text_right().child(words::percent(value)))
                .children(weights.map(|w| {
                    div()
                        .flex_none()
                        .w(dp(78.))
                        .text_right()
                        .text_color(p.dim)
                        .child(format!("counts {}", words::percent((signal.weight)(w))))
                }))
        }));
    Frame::new("").child(rows).into_any_element()
}

fn cost(option: &ProposalOption, budget: Option<f64>, cx: &App) -> AnyElement {
    const COLS: [Col; 3] = [
        Col::flex("What is billed", 1.),
        Col::flex("How it was estimated", 2.2),
        Col::fixed("A month", 90.).right(),
    ];
    let estimate = option.estimated_monthly_cost_usd;
    let frame = Frame::new("").flush();
    if option.cost_breakdown.is_empty() {
        let words = if estimate <= 0. {
            "Nothing is billed for this option."
        } else {
            "There is no cost model behind the estimate of this option."
        };
        return quiet(words, cx);
    }
    let strong = |text: String| div().font_weight(FontWeight::MEDIUM).child(text).into_any_element();
    let lines = option.cost_breakdown.iter().map(|line| {
        TableRow::new([
            cell::text(sdi_client::models::humanize(&line.item)),
            cell::dim(line.note.clone(), cx),
            cell::text(words::dollars(line.monthly_usd)),
        ])
    });
    let against = match (budget::over(option, budget), budget) {
        (Some(excess), Some(budget)) if excess > 0. => format!(
            "{} over the budget of {}",
            words::dollars(excess),
            words::dollars(budget)
        ),
        (Some(_), _) => "Over the budget".into(),
        (None, Some(budget)) => format!("Within the budget of {}", words::dollars(budget)),
        (None, None) => String::new(),
    };
    let total = TableRow::new([
        strong("Together".into()),
        cell::dim(against, cx),
        strong(words::dollars(estimate)),
    ]);
    let differs = mismatch(option).map(|sum| {
        let (sum, estimate) = (words::dollars(sum), words::dollars(estimate));
        note(
            Tone::Warn,
            format!("The lines add up to {sum}, not to the estimate of {estimate}."),
            None,
            cx,
        )
    });
    frame
        .child(Table::new("cost", COLS).rows(lines).rows([total]))
        .children(differs.map(|n| div().p(theme::SM).child(n).into_any_element()))
        .into_any_element()
}

fn plan(option: &ProposalOption, cx: &App) -> AnyElement {
    if option.plan.is_empty() {
        return quiet("There is nothing to run for this option.", cx);
    }
    let rows = option.plan.iter().enumerate().map(|(ix, step)| {
        let mut row = ListRow::new(("plan", ix), format!("{}  {}", ix + 1, step.title))
            .first(ix == 0)
            .meta(mono(step.action_type.clone(), cx));
        if step.description != step.title {
            row = row.detail(step.description.clone());
        }
        if !step.required_permissions.is_empty() {
            row = row.trail(format!("needs {}", step.required_permissions.join(", ")));
        }
        row
    });
    Frame::new("")
        .flush()
        .child(ListRow::list(rows))
        .foot("The steps run one after the other, each checked before the next. Nothing runs before you start it.")
        .into_any_element()
}

fn evidence(option: &ProposalOption, cx: &App) -> AnyElement {
    if option.evidence.is_empty() {
        return quiet("No evidence was recorded for this option.", cx);
    }
    let rows = option.evidence.iter().enumerate().map(|(ix, item)| {
        let mut row = ListRow::new(("evidence", ix), item.label.clone())
            .first(ix == 0)
            .meta(states::evidence_kind(item.kind))
            .detail(item.detail.clone());
        row = match item.kind {
            EvidenceKind::Decision => row.to(Route::Decisions),
            EvidenceKind::Pattern => row.to(Route::Patterns),
            EvidenceKind::Policy => row.to(Route::Policies),
            _ => return row,
        };
        row.trail(icons::forward().size(theme::ICON_INLINE))
    });
    Frame::new("").flush().child(ListRow::list(rows)).into_any_element()
}

/// A tab with nothing in it, and why.
pub fn quiet(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    let dim = palette(cx).dim;
    Frame::new("")
        .child(div().text_size(theme::BODY).text_color(dim).child(words.into()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use sdi_client::models::CostLine;

    use super::*;

    #[test]
    fn lines_that_do_not_add_up_are_said() {
        let line = |monthly_usd| CostLine {
            monthly_usd,
            ..Default::default()
        };
        let option = |estimate, lines: Vec<CostLine>| ProposalOption {
            estimated_monthly_cost_usd: estimate,
            cost_breakdown: lines,
            ..Default::default()
        };
        assert_eq!(mismatch(&option(30., vec![line(10.), line(20.)])), None);
        assert_eq!(mismatch(&option(35., vec![line(10.), line(20.)])), Some(30.));
        assert_eq!(mismatch(&option(35., vec![])), None);
    }

    #[test]
    fn the_weights_of_the_signals_are_a_whole() {
        let weights = ScoreWeights {
            semantic_similarity: 0.2,
            policy: 0.2,
            recency: 0.1,
            success: 0.15,
            architecture_fit: 0.15,
            cost: 0.1,
            security: 0.1,
        };
        let sum: f64 = SIGNALS.iter().map(|s| (s.weight)(&weights)).sum();
        assert!((sum - 1.).abs() < 1e-9);
    }
}
