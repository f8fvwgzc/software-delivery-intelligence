//! What a diagram was made from: the words of whoever drew it, and for every connection the file
//! that shows it.

use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::v_flex;
use sdi_client::models::Diagram;
use sdi_ui::parts::{Col, Facts, Table, TableRow, cell, link, markdown, more_rows, outdent, scroll_memory, section};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Route, words as say};

use super::chart::{Chart, Join, Role};
use super::view::DiagramView;
use super::words;

/// So many connections are shown at first.
const SHOWN: usize = 12;

const CONNECTION: Col = Col::flex("Connection", 1.3);
const WHAT: Col = Col::flex("What", 0.9);
const SEEN: Col = Col::flex("Seen in", 1.);

/// What a wire says, else what it is; nothing for the usual one.
fn what(join: &Join) -> &str {
    match join.label.as_str() {
        "" if join.role == Role::Call => "",
        "" => join.role.label(),
        label => label,
    }
}

/// The connections that can have been seen somewhere: notes between them cannot.
fn seen(chart: &Chart) -> Vec<&Join> {
    chart.joins.iter().filter(|j| j.role != Role::Note).collect()
}

impl DiagramView {
    pub(super) fn about(&self, diagram: &Diagram, cx: &mut Context<Self>) -> AnyElement {
        let mut made = say::when(diagram.updated_at).to_string();
        if diagram.revision > 1 {
            made = format!("{made}, revision {}", diagram.revision);
        }
        let commit = (!diagram.commit_sha.is_empty()).then(|| cell::mono(say::sha(&diagram.commit_sha), cx));
        let facts = Facts::new()
            .label_width(dp(90.))
            .text("Kind", words::kind(diagram.kind))
            .text("Source", words::source(diagram).unwrap_or("The scan, not edited"))
            .text("Drawn by", words::reasoner(diagram))
            .maybe("Commit", commit)
            .text("Changed", made);
        let explained = diagram.explanation.trim();
        let explained = (!explained.is_empty()).then(|| {
            markdown(
                SharedString::from(format!("why-{}", diagram.id)),
                explained.to_owned(),
                cx,
            )
        });
        let joins = seen(&self.chart);
        let evidence = (self.chart.proven && !joins.is_empty()).then(|| self.evidence(&joins, cx));
        let key = SharedString::from(format!("about-{}", diagram.id));
        let scroll = scroll_memory(key.clone(), cx);
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id(key)
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(theme::READING_WIDTH + theme::XXL + theme::XXL)
                            .mx_auto()
                            .px(theme::XXL)
                            .py(theme::XL)
                            .gap(theme::XL)
                            .child(facts)
                            .children(explained)
                            .children(evidence),
                    ),
            )
            .vertical_scrollbar(&scroll)
            .into_any_element()
    }

    fn evidence(&self, joins: &[&Join], cx: &mut Context<Self>) -> AnyElement {
        const ALL: &str = "evidence";
        let shown = if self.whole.contains(ALL) { usize::MAX } else { SHOWN };
        let name = |ix: usize| self.chart.things[ix].name.as_str();
        let told = joins.iter().any(|join| !what(join).is_empty());
        let cols = if told {
            vec![CONNECTION, WHAT, SEEN]
        } else {
            vec![CONNECTION, SEEN]
        };
        let rows: Vec<TableRow> = joins
            .iter()
            .take(shown)
            .map(|join| {
                let place = match &join.evidence {
                    Some(path) => link(Route::code(self.project.clone(), path.clone()), path.clone(), cx),
                    None if self.chart.is_inferred(join) => cell::dim("Inferred", cx),
                    None => cell::dim(say::NONE, cx),
                };
                let ends = cell::text(format!("{} → {}", name(join.from), name(join.to)));
                let what = told.then(|| cell::dim(what(join).to_owned(), cx));
                TableRow::new([Some(ends), what, Some(place)].into_iter().flatten())
            })
            .collect();
        let more = (joins.len() > shown).then(|| {
            let words = format!("Show {} more", joins.len() - shown);
            let show = cx.listener(|this, _, _, cx| {
                this.whole.insert(ALL.into());
                cx.notify();
            });
            more_rows("more-evidence", words, show, cx)
        });
        let list = v_flex()
            .w_full()
            .gap(theme::XS)
            .child(section("Where the connections were seen", Some(joins.len() as i64), cx))
            .child(Table::new("evidence", cols).rows(rows))
            .children(more);
        outdent(list).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wire_without_words_says_what_it_is() {
        let mut join = Join {
            role: Role::Data,
            ..Join::default()
        };
        assert_eq!(what(&join), "data");
        join.label = "insert".into();
        assert_eq!(what(&join), "insert");
        assert_eq!(what(&Join::default()), "");
    }

    #[test]
    fn notes_are_no_connections() {
        let join = |role: Role| Join {
            role,
            ..Join::default()
        };
        let chart = Chart {
            joins: vec![join(Role::Call), join(Role::Note), join(Role::Answer)],
            ..Chart::default()
        };
        assert_eq!(seen(&chart).len(), 2);
    }
}
