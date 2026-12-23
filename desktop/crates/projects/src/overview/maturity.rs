//! Delivery maturity: how well the project can be built, tested and shipped, and what would raise it.

use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div, relative};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{MaturityAxis, MaturityScore};
use sdi_ui::parts::{Col, Frame, Meter, Shape, Table, TableRow, Tone, cell, empty, link, region, skeleton};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{ProjectTab, icons};

use super::OverviewView;
use super::summary::chevron;
use crate::project;

impl OverviewView {
    pub(super) fn maturity_tab(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(query) = self.understanding.query() else {
            return vec![skeleton(Shape::Rows(8))];
        };
        let content = region(query, Shape::Rows(8), cx, |understanding, cx| {
            match understanding.maturity.as_ref().filter(|m| !m.axes.is_empty()) {
                Some(maturity) => self.axes(maturity, cx),
                None => {
                    let text = "The score is made of what the scan finds. Scan again to get one.";
                    empty(icons::gauge(), "Not scored yet", text, None, cx)
                }
            }
        });
        vec![content]
    }

    fn axes(&self, maturity: &MaturityScore, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 5] = [
            Col::fixed("", 170.),
            Col::fixed("", 100.),
            Col::fixed("", 28.).right(),
            Col::flex("", 1.),
            Col::fixed("", 12.),
        ];
        let rows: Vec<TableRow> = maturity
            .axes
            .iter()
            .map(|axis| {
                let key = format!("axis-{}", axis.key);
                let open = self.open.contains(&key);
                let opens = !axis.findings.is_empty() || !axis.recommended_patterns.is_empty();
                let arrow = opens.then(|| chevron(open).size(theme::ICON_INLINE).text_color(palette(cx).dim));
                let row = TableRow::new([
                    cell::name(axis.label.clone()),
                    div()
                        .w_full()
                        .child(Meter::new(axis.score as f64 / 100., Tone::Plain))
                        .into_any_element(),
                    cell::number(axis.score),
                    cell::dim(axis.summary.clone(), cx),
                    div().children(arrow).into_any_element(),
                ]);
                if !opens {
                    return row;
                }
                row.below(open.then(|| self.axis_detail(axis, cx)))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(&key, cx)))
            })
            .collect();
        let stage = project::stage(&maturity.stage, maturity.overall);
        Frame::new(format!("{} of 100", maturity.overall))
            .hint(format!("{stage}. Counted from facts only."))
            .flush()
            .child(Table::new("axes", COLS).rows(rows))
            .into_any_element()
    }

    /// What lowered the score, and the patterns that raise it.
    fn axis_detail(&self, axis: &MaturityAxis, cx: &mut Context<Self>) -> AnyElement {
        let dim = palette(cx).dim;
        let names = self.patterns.as_ref().and_then(|q| q.read(cx).value().cloned());
        let patterns = axis.recommended_patterns.iter().map(|id| {
            let known = names.as_ref().and_then(|all| all.iter().find(|p| p.id == *id));
            known.map_or_else(|| id.clone(), |pattern| pattern.name.clone())
        });
        let raise = patterns.collect::<Vec<_>>().join(", ");
        v_flex()
            .w_full()
            .pl(dp(190.))
            .pr(theme::SM)
            .pb(theme::MD)
            .gap(theme::XS)
            .line_height(relative(1.5))
            .children(axis.findings.iter().map(|finding| div().child(finding.clone())))
            .when(!raise.is_empty(), |s| {
                s.child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .pt(theme::XS)
                        .gap(theme::SM)
                        .text_size(theme::CAPTION)
                        .child(
                            div()
                                .min_w_0()
                                .text_color(dim)
                                .child(format!("What would raise it: {raise}")),
                        )
                        .child(div().flex_none().child(link(
                            ProjectTab::Proposals.of(self.id.clone()),
                            "Propose it",
                            cx,
                        ))),
                )
            })
            .into_any_element()
    }
}
