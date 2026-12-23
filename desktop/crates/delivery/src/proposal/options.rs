//! The options beside each other: the same facts of each in one column, the best of each column in
//! black. A click opens an option below.

use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::h_flex;
use sdi_client::models::{Proposal, ProposalOption, ScoreBreakdown};
use sdi_ui::parts::{Col, Meter, Status, Table, TableRow, Tag, Tone, cell};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::words;

use super::{ProposalView, budget};

/// The best value of a column, unless all are the same and there is no best.
fn best(values: impl Iterator<Item = f64>, more_is_better: bool) -> Option<f64> {
    let values: Vec<f64> = values.filter(|v| v.is_finite()).collect();
    let (low, high) = values
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
    (high - low > 0.005).then_some(if more_is_better { high } else { low })
}

/// Options in the order of their rank.
pub fn ranked(proposal: &Proposal) -> Vec<&ProposalOption> {
    let mut options: Vec<&ProposalOption> = proposal.options.iter().collect();
    options.sort_by_key(|option| option.rank);
    options
}

fn cost(usd: f64) -> String {
    if usd <= 0. { "Free".into() } else { words::dollars(usd) }
}

type Signal = fn(&ScoreBreakdown) -> f64;

impl ProposalView {
    pub(super) fn options(&self, proposal: &Proposal, focus: &str, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 6] = [
            Col::flex("Option", 1.),
            Col::fixed("Score", 104.),
            Col::fixed("A month", 72.).right(),
            Col::fixed("Security", 56.).right(),
            Col::fixed("Fit", 40.).right(),
            Col::fixed("Track record", 74.).right(),
        ];
        const SIGNALS: [Signal; 3] = [|s| s.security, |s| s.architecture_fit, |s| s.success];
        let p = palette(cx);
        let options = ranked(proposal);
        let budget = budget::of(proposal);
        let cheapest = best(options.iter().map(|o| o.estimated_monthly_cost_usd), false);
        let tops = SIGNALS.map(|signal| best(options.iter().filter_map(|o| o.score.as_ref()).map(signal), true));
        // The best of a column stands out, the others step back.
        let value = |text: String, top: bool| {
            div()
                .text_color(if top { p.ink } else { p.dim })
                .when(top, |s| s.font_weight(FontWeight::MEDIUM))
                .child(text)
                .into_any_element()
        };
        let rows = options.iter().map(|option| {
            let chosen = option.id == focus;
            let accepted = proposal.accepted_option_id.as_ref() == Some(&option.id);
            let missing = budget::missing(option);
            let name = h_flex()
                .min_w_0()
                .gap(theme::SM)
                .child(
                    div()
                        .min_w_0()
                        .when(chosen, |s| s.font_weight(FontWeight::MEDIUM))
                        .child(cell::name(option.title.clone())),
                )
                .when(accepted, |s| s.child(Tag::new("Accepted").tone(Tone::Good)))
                .when(!accepted && option.id == proposal.recommended_option_id, |s| {
                    s.child(Tag::new("Recommended"))
                })
                .when(!missing.is_empty(), |s| {
                    let words = format!("{} missing", missing.len());
                    let tip = format!("This project does not have yet: {}", missing.join(", "));
                    s.child(Tag::new(words).tone(Tone::Warn).tip(tip))
                });
            let overall = option.score.as_ref().map_or(0., |s| s.overall);
            let score = h_flex()
                .w_full()
                .gap(theme::SM)
                .child(div().flex_1().child(Meter::new(overall, Tone::Quiet)))
                .child(div().flex_none().w(dp(30.)).text_right().child(words::percent(overall)));
            let usd = option.estimated_monthly_cost_usd;
            let price = match budget::over(option, budget) {
                Some(excess) => {
                    let by = if excess > 0. {
                        format!("{} a month over the budget", words::dollars(excess))
                    } else {
                        "Over the budget".into()
                    };
                    Status::new(cost(usd), Tone::Warn).tip(by).into_any_element()
                }
                None => value(cost(usd), Some(usd) == cheapest),
            };
            let mut cells = vec![name.into_any_element(), score.into_any_element(), price];
            cells.extend(SIGNALS.iter().zip(tops).map(|(signal, top)| match &option.score {
                Some(score) => value(words::percent(signal(score)), Some(signal(score)) == top),
                None => cell::dim(words::NONE, cx),
            }));
            let id = option.id.clone();
            TableRow::new(cells)
                .selected(chosen)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.chosen = Some(id.clone().into());
                    this.follow_files(cx);
                    cx.notify();
                }))
        });
        Table::new("options", COLS)
            .rows(rows.collect::<Vec<_>>())
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_is_the_most_or_the_least_and_nothing_when_all_are_equal() {
        let costs = [62., 140., 0.];
        assert_eq!(best(costs.into_iter(), false), Some(0.));
        assert_eq!(best(costs.into_iter(), true), Some(140.));
        assert_eq!(best([0.8, 0.8].into_iter(), true), None);
        assert_eq!(best(std::iter::empty(), true), None);
    }

    #[test]
    fn options_stand_in_the_order_of_their_rank() {
        let option = |id: &str, rank| ProposalOption {
            id: id.into(),
            rank,
            ..Default::default()
        };
        let proposal = Proposal {
            options: vec![option("b", 2), option("a", 1)],
            ..Default::default()
        };
        let ids: Vec<&str> = ranked(&proposal).iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
    }
}
