//! Patterns: ways of delivering that are known to work, from SDI's catalog and learned here.

mod sheet;

use std::cmp::Reverse;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::h_flex;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::ListPatternsQuery;
use sdi_client::models::{Pattern, PatternSource, PatternStatus, humanize};
use sdi_ui::parts::{Col, Page, Pick, Table, TableRow, cell, dropdown, empty, more_rows, region_of, search_box, stack};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Family, Fetch, Query, icons, words};

pub use sheet::open;

/// Patterns that are shown at first, and that a click adds.
const STEP: usize = 30;

/// What a pattern is for: the word of the API, and ours.
const KINDS: [(&str, &str); 8] = [
    ("deployment", "Deployment"),
    ("ci_cd", "CI and CD"),
    ("testing", "Testing"),
    ("infrastructure", "Infrastructure"),
    ("security", "Security"),
    ("documentation", "Documentation"),
    ("dependency", "Dependencies"),
    ("modernization", "Modernization"),
];

fn kind(word: &str) -> SharedString {
    KINDS
        .iter()
        .find(|(known, _)| *known == word)
        .map_or_else(|| humanize(word).into(), |(_, label)| (*label).into())
}

/// How often it worked. A pattern nobody has deployed with has only a guess, which is no figure.
fn success(pattern: &Pattern) -> Option<String> {
    (pattern.deployments > 0).then(|| words::percent(pattern.success_rate))
}

fn cost(pattern: &Pattern) -> String {
    if pattern.estimated_monthly_cost_usd <= 0. {
        "Free".into()
    } else {
        words::dollars(pattern.estimated_monthly_cost_usd)
    }
}

/// The words of a pattern somebody may look for it by.
fn matches(pattern: &Pattern, typed: &str) -> bool {
    let typed = typed.trim().to_lowercase();
    let has = |text: &str| text.to_lowercase().contains(&typed);
    typed.is_empty()
        || has(&pattern.name)
        || has(&pattern.summary)
        || has(&pattern.cloud)
        || has(&pattern.runtime)
        || has(&pattern.iac)
        || pattern.technologies.iter().any(|t| has(t))
}

/// Those that are used most first; the rest by name.
fn chosen(patterns: &[Pattern], kind: &str, typed: &str) -> Vec<Pattern> {
    let mut some: Vec<Pattern> = patterns
        .iter()
        .filter(|p| kind.is_empty() || p.category == kind)
        .filter(|p| matches(p, typed))
        .cloned()
        .collect();
    some.sort_by_cached_key(|p| {
        (
            p.status == PatternStatus::Deprecated,
            Reverse(p.used_by.len()),
            Reverse(p.deployments),
            p.name.to_lowercase(),
        )
    });
    some
}

pub struct PatternsView {
    patterns: Entity<Query<Vec<Pattern>>>,
    search: Entity<InputState>,
    /// One of [`KINDS`]; empty for all.
    kind: &'static str,
    retired: bool,
    shown: usize,
    _typed: Subscription,
}

fn fetch(retired: bool) -> Fetch<Vec<Pattern>> {
    let query = ListPatternsQuery {
        include_deprecated: retired.then_some(true),
        ..Default::default()
    };
    Fetch::new(format!("patterns/{retired}"), move |api| api.list_patterns(&query)).on([Family::Patterns])
}

impl PatternsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let patterns = Query::new(fetch(false), cx);
        cx.observe(&patterns, |_, _, cx| cx.notify()).detach();
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Name, cloud, technology"));
        let typed = cx.subscribe(&search, |this: &mut Self, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                this.shown = STEP;
                cx.notify();
            }
        });
        Self {
            patterns,
            search,
            kind: "",
            retired: false,
            shown: STEP,
            _typed: typed,
        }
    }

    fn row(pattern: &Pattern, cx: &App) -> TableRow {
        let p = palette(cx);
        let mark = match (pattern.status, pattern.source) {
            (PatternStatus::Deprecated, _) => Some("retired"),
            (_, PatternSource::Learned) => Some("learned here"),
            _ => None,
        };
        let name = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(theme::BODY)
                    .child(pattern.name.clone()),
            )
            .children(mark.map(|mark| div().flex_none().text_color(p.dim).child(mark)));
        let known = pattern.clone();
        TableRow::new([
            name.into_any_element(),
            cell::dim(kind(&pattern.category), cx),
            match pattern.used_by.len() {
                0 => cell::dim(words::NONE, cx),
                n => cell::number(n as i64),
            },
            match success(pattern) {
                Some(rate) => cell::text(rate),
                None => cell::dim(words::NONE, cx),
            },
            match cost(pattern) {
                free if pattern.estimated_monthly_cost_usd <= 0. => cell::dim(free, cx),
                dollars => cell::text(dollars),
            },
        ])
        .on_click(move |_, window, cx| open(&known.id, Some(known.clone()), window, cx))
    }

    fn list(&self, all: &[Pattern], cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 5] = [
            Col::flex("Pattern", 1.),
            Col::fixed("For", 120.),
            Col::fixed("Used by", 60.).right(),
            Col::fixed("Worked", 60.).right(),
            Col::fixed("A month", 70.).right(),
        ];
        let some = chosen(all, self.kind, &self.search.read(cx).value());
        if some.is_empty() {
            return empty(
                icons::search(),
                "No pattern matches",
                "Try another word, or everything.",
                None,
                cx,
            );
        }
        let rows: Vec<TableRow> = some.iter().take(self.shown).map(|p| Self::row(p, cx)).collect();
        let mut parts = vec![Table::new("patterns", COLS).rows(rows).into_any_element()];
        if some.len() > self.shown {
            let words = format!("Show {} more", (some.len() - self.shown).min(STEP));
            let more = cx.listener(|this, _, _, cx| {
                this.shown += STEP;
                cx.notify();
            });
            parts.push(more_rows("more-patterns", words, more, cx));
        }
        gpui_component::v_flex().w_full().children(parts).into_any_element()
    }
}

impl Render for PatternsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let set = |kind: &'static str| {
            let view = view.clone();
            move |_: &mut Window, cx: &mut App| {
                view.update(cx, |this, cx| {
                    (this.kind, this.shown) = (kind, STEP);
                    cx.notify();
                });
            }
        };
        let mut picks = vec![Pick::new("Everything", set("")).chosen(self.kind.is_empty())];
        picks.extend(
            KINDS
                .iter()
                .map(|(word, label)| Pick::new(*label, set(word)).chosen(self.kind == *word)),
        );
        let label = if self.kind.is_empty() {
            "Everything".into()
        } else {
            kind(self.kind)
        };
        let retired = {
            let view = view.clone();
            Pick::new("Also retired ones", move |_, cx| {
                view.update(cx, |this, cx| {
                    this.retired = !this.retired;
                    let fetch = fetch(this.retired);
                    this.patterns.update(cx, |query, cx| query.ask(fetch, cx));
                    cx.notify();
                });
            })
            .chosen(self.retired)
        };
        picks.push(retired);
        let list = region_of(
            &self.patterns,
            10,
            |cx| {
                empty(
                    icons::patterns(),
                    "No patterns yet",
                    "The catalog comes with the first scan; more are learned from what works here.",
                    None,
                    cx,
                )
            },
            cx,
            |all, cx| self.list(all, cx),
        );
        Page::new("Patterns")
            .action(search_box(&self.search, cx))
            .action(dropdown("pattern-kind", label, picks))
            .child(stack([list]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(name: &str, category: &str, used_by: usize) -> Pattern {
        Pattern {
            name: name.into(),
            category: category.into(),
            used_by: vec!["a project".into(); used_by],
            status: PatternStatus::Active,
            technologies: vec!["Terraform".into()],
            ..Default::default()
        }
    }

    #[test]
    fn the_most_used_stand_first_and_the_retired_last() {
        let mut old = pattern("Old", "deployment", 9);
        old.status = PatternStatus::Deprecated;
        let all = [
            old,
            pattern("Fly", "deployment", 0),
            pattern("Azure", "deployment", 0),
            pattern("Fargate", "deployment", 2),
            pattern("Matrix", "ci_cd", 5),
        ];
        let names = |kind, typed| -> Vec<String> { chosen(&all, kind, typed).into_iter().map(|p| p.name).collect() };
        assert_eq!(names("deployment", ""), ["Fargate", "Azure", "Fly", "Old"]);
        assert_eq!(names("", "FARG"), ["Fargate"]);
        assert_eq!(names("ci_cd", "terraform"), ["Matrix"]);
    }

    #[test]
    fn a_guess_is_not_shown_as_a_figure() {
        let mut fly = pattern("Fly", "deployment", 0);
        fly.success_rate = 0.9;
        assert_eq!(success(&fly), None);
        fly.deployments = 10;
        assert!(success(&fly).is_some_and(|s| s.starts_with("90")));
        assert_eq!(cost(&fly), "Free");
    }
}
