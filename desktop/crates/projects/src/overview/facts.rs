//! What was read from the repository, with the file that proves it; what was concluded from that; and
//! what people answered.

use std::cmp::Ordering;

use gpui::{AnyElement, Context, IntoElement, ParentElement as _, SharedString, Styled as _, div};
use gpui_component::h_flex;
use sdi_client::models::{Fact, FactCategory, FactKind, Project, Question};
use sdi_ui::parts::{Col, Frame, Meter, Shape, Table, TableRow, Tone, cell, empty, region, section, skeleton};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Route, icons, words};

use super::OverviewView;
use super::questions::is_open;

/// What the system is, then how it is built, run and shipped.
const ORDER: [FactCategory; 17] = [
    FactCategory::Repository,
    FactCategory::Language,
    FactCategory::Runtime,
    FactCategory::Framework,
    FactCategory::Datastore,
    FactCategory::Dependency,
    FactCategory::Testing,
    FactCategory::Container,
    FactCategory::CiCd,
    FactCategory::Iac,
    FactCategory::Cloud,
    FactCategory::Deployment,
    FactCategory::Migration,
    FactCategory::Security,
    FactCategory::Documentation,
    FactCategory::Configuration,
    FactCategory::Unspecified,
];

impl OverviewView {
    pub(super) fn facts_tab(&self, project: &Project, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(query) = self.facts.query() else {
            return vec![skeleton(Shape::Rows(10))];
        };
        let facts = region(query, Shape::Rows(10), cx, |facts, cx| {
            let read = Frame::new("Read from the repository")
                .flush()
                .child(read_facts(facts, project, cx));
            let concluded: Vec<&Fact> = concluded(facts);
            let concluded = (!concluded.is_empty()).then(|| {
                Frame::new("Concluded from it")
                    .hint("The least certain first")
                    .flush()
                    .child(concluded_facts(&concluded, cx))
            });
            sdi_ui::parts::stack([read.into_any_element()])
                .children(concluded)
                .into_any_element()
        });
        let answered = self.questions.read(cx).value().and_then(|questions| {
            let answered: Vec<&Question> = questions.iter().filter(|q| !is_open(q)).collect();
            (!answered.is_empty()).then(|| answers(&answered, cx))
        });
        [facts].into_iter().chain(answered).collect()
    }
}

fn read_facts(facts: &[Fact], project: &Project, cx: &gpui::App) -> AnyElement {
    const COLS: [Col; 4] = [
        Col::fixed("", 170.),
        Col::flex("", 1.),
        Col::flex("", 1.4),
        Col::flex("", 1.),
    ];
    let groups = grouped(facts);
    if groups.is_empty() {
        let text = "The scan found no manifest, configuration or workflow that it knows.";
        return empty(icons::search(), "Nothing was read", text, None, cx);
    }
    let group = |(category, facts): (FactCategory, Vec<&Fact>)| {
        let rows = facts.into_iter().map(|fact| {
            let value = match fact.value.as_str() {
                "" => cell::dim("Present", cx),
                value => cell::text(value.to_owned()),
            };
            let row = TableRow::new([
                cell::text(fact.label.clone()),
                value,
                div()
                    .min_w_0()
                    .font_family(theme::mono(cx))
                    .child(cell::dim(fact.evidence.clone(), cx))
                    .into_any_element(),
                cell::dim(fact.source_path.clone(), cx),
            ]);
            if fact.source_path.is_empty() {
                row
            } else {
                row.to(Route::code(project.id.clone(), fact.source_path.clone()))
            }
        });
        [
            section(category_label(category), None, cx),
            Table::new(SharedString::from(format!("facts-{category}")), COLS)
                .rows(rows)
                .into_any_element(),
        ]
    };
    div()
        .w_full()
        .children(groups.into_iter().flat_map(group))
        .into_any_element()
}

fn concluded_facts(facts: &[&Fact], cx: &gpui::App) -> AnyElement {
    const COLS: [Col; 4] = [
        Col::fixed("What", 170.),
        Col::flex("Value", 1.),
        Col::flex("Because", 2.4),
        Col::fixed("Certain", 110.),
    ];
    let rows = facts.iter().map(|fact| {
        let certain = h_flex()
            .w_full()
            .gap(theme::SM)
            .child(div().w(dp(56.)).child(Meter::new(fact.confidence, Tone::Plain)))
            .child(words::percent(fact.confidence));
        TableRow::new([
            cell::text(fact.label.clone()),
            cell::text(words::or_none(&fact.value)),
            cell::dim(words::or_none(&fact.evidence), cx),
            certain.into_any_element(),
        ])
    });
    Table::new("concluded", COLS).rows(rows).into_any_element()
}

fn answers(questions: &[&Question], cx: &gpui::App) -> AnyElement {
    const COLS: [Col; 4] = [
        Col::flex("Question", 1.6),
        Col::flex("Answer", 1.),
        Col::fixed("From", 90.),
        Col::fixed("When", 90.).right(),
    ];
    let rows = questions.iter().map(|question| {
        let from = match question.answered_by.as_deref() {
            Some("config") => ".sdi.yml",
            _ => "A person",
        };
        TableRow::new([
            cell::text(question.prompt.clone()),
            cell::text(question.answer.clone().unwrap_or_else(|| words::NONE.into())),
            cell::dim(from, cx),
            cell::maybe_ago(question.answered_at, cx),
        ])
    });
    Frame::new("Answered questions")
        .flush()
        .child(Table::new("answers", COLS).rows(rows))
        .into_any_element()
}

fn category_label(category: FactCategory) -> &'static str {
    match category {
        FactCategory::Repository => "Repository",
        FactCategory::Language => "Languages",
        FactCategory::Framework => "Frameworks",
        FactCategory::Datastore => "Datastores",
        FactCategory::Container => "Containers",
        FactCategory::CiCd => "CI/CD",
        FactCategory::Iac => "Infrastructure as code",
        FactCategory::Cloud => "Cloud",
        FactCategory::Testing => "Testing",
        FactCategory::Dependency => "Dependencies",
        FactCategory::Security => "Security",
        FactCategory::Documentation => "Documentation",
        FactCategory::Deployment => "Deployment",
        FactCategory::Migration => "Migrations",
        FactCategory::Runtime => "Runtime",
        FactCategory::Configuration => "Configuration",
        _ => "Other",
    }
}

/// Facts that stand in a file, by category in the order of [`ORDER`]. A category of a newer server is
/// among the last ones.
fn grouped(facts: &[Fact]) -> Vec<(FactCategory, Vec<&Fact>)> {
    let place = |fact: &Fact| {
        ORDER
            .iter()
            .position(|c| *c == fact.category)
            .unwrap_or(ORDER.len() - 1)
    };
    ORDER
        .iter()
        .enumerate()
        .filter_map(|(ix, category)| {
            let of: Vec<&Fact> = facts
                .iter()
                .filter(|f| f.kind != FactKind::Inferred && place(f) == ix)
                .collect();
            (!of.is_empty()).then_some((*category, of))
        })
        .collect()
}

/// What was concluded, the least certain first: that is what is worth a look.
fn concluded(facts: &[Fact]) -> Vec<&Fact> {
    let mut facts: Vec<&Fact> = facts.iter().filter(|f| f.kind == FactKind::Inferred).collect();
    facts.sort_by(|a, b| a.confidence.partial_cmp(&b.confidence).unwrap_or(Ordering::Equal));
    facts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(label: &str, kind: FactKind, category: FactCategory, confidence: f64) -> Fact {
        Fact {
            label: label.into(),
            kind,
            category,
            confidence,
            ..Default::default()
        }
    }

    #[test]
    fn facts_of_a_file_are_grouped_and_conclusions_stand_alone() {
        let facts = [
            fact("ci", FactKind::Detected, FactCategory::CiCd, 1.),
            fact("new", FactKind::Detected, FactCategory::Unrecognized, 1.),
            fact("lang", FactKind::Configured, FactCategory::Language, 1.),
            fact("sure", FactKind::Inferred, FactCategory::Cloud, 0.9),
            fact("guess", FactKind::Inferred, FactCategory::Cloud, 0.4),
        ];
        let groups: Vec<_> = grouped(&facts)
            .into_iter()
            .map(|(c, of)| (c, of.iter().map(|f| f.label.clone()).collect::<Vec<_>>()))
            .collect();
        assert_eq!(
            groups,
            [
                (FactCategory::Language, vec!["lang".to_owned()]),
                (FactCategory::CiCd, vec!["ci".into()]),
                (FactCategory::Unspecified, vec!["new".into()]),
            ]
        );
        let labels: Vec<_> = concluded(&facts).iter().map(|f| f.label.as_str()).collect();
        assert_eq!(labels, ["guess", "sure"]);
    }
}
