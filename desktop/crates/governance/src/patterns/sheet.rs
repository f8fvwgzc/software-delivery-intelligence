//! One pattern, whole: what it is, what speaks for and against it, what it costs, and its steps.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, relative,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Pattern, PatternSource, PatternStatus, humanize};
use sdi_ui::parts::{Facts, Shape, Tag, Tone, note, open_sheet, outdent, region, section};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Fetch, Query, words};

use super::{cost, kind};

struct PatternSheet {
    pattern: Entity<Query<Pattern>>,
}

/// Opens a pattern at the right. `known` is what the list has of it already.
pub fn open(id: &str, known: Option<Pattern>, window: &mut Window, cx: &mut App) {
    let title = known.as_ref().map_or_else(|| "Pattern".to_owned(), |p| p.name.clone());
    let id = id.to_owned();
    let view = cx.new(|cx: &mut Context<PatternSheet>| {
        let fetch = Fetch::new(format!("pattern/{id}"), move |api| api.get_pattern(&id)).on([Family::Patterns]);
        let pattern = Query::new(fetch, cx);
        if let Some(known) = known {
            pattern.update(cx, |query, cx| query.put(known, cx));
        }
        cx.observe(&pattern, |_, _, cx| cx.notify()).detach();
        PatternSheet { pattern }
    });
    open_sheet(title, dp(560.), view, window, cx);
}

fn cloud(word: &str) -> SharedString {
    match word {
        "azure" => "Azure",
        "aws" => "AWS",
        "gcp" => "Google Cloud",
        "github" => "GitHub",
        "any" => "Any cloud",
        "self_hosted" => "An own machine",
        other => return humanize(other).into(),
    }
    .into()
}

/// How it went so far: `96 % of 42 deployments, 1 incident`.
fn record(pattern: &Pattern) -> String {
    if pattern.deployments == 0 {
        return "Nothing deployed with it yet".into();
    }
    let mut line = format!(
        "{} of {}",
        words::percent(pattern.success_rate),
        words::counted(pattern.deployments, "deployment")
    );
    if pattern.incidents > 0 {
        line.push_str(&format!(", {}", words::counted(pattern.incidents, "incident")));
    }
    line
}

/// Short sentences under each other, with a small line before each.
fn points(name: &'static str, points: &[String], cx: &App) -> Option<AnyElement> {
    let p = palette(cx);
    (!points.is_empty()).then(|| {
        v_flex()
            .child(section(name, None, cx))
            .children(points.iter().map(|point| {
                h_flex()
                    .items_start()
                    .px(theme::SM)
                    .py(dp(3.))
                    .gap(theme::SM)
                    .child(div().text_color(p.dim).child("–"))
                    .child(div().flex_1().min_w_0().child(point.clone()))
            }))
            .into_any_element()
    })
}

fn facts(pattern: &Pattern) -> AnyElement {
    let tags = |words: &[String]| {
        (!words.is_empty()).then(|| {
            h_flex()
                .flex_wrap()
                .gap(theme::XS)
                .children(words.iter().map(|word| Tag::new(word.clone())))
        })
    };
    let runs = match pattern.runtime.as_str() {
        "" => cloud(&pattern.cloud).to_string(),
        runtime => format!("{}, {}", cloud(&pattern.cloud), humanize(runtime).to_lowercase()),
    };
    let from = match pattern.source {
        PatternSource::Learned => "Learned from what works here",
        _ => "SDI's catalog",
    };
    let text = |text: &str| (!text.is_empty()).then(|| div().min_w_0().child(SharedString::from(text.to_owned())));
    let mut used = if pattern.used_by.is_empty() {
        "No project".to_owned()
    } else {
        pattern.used_by.join(", ")
    };
    if let Some(at) = pattern.last_used_at {
        used.push_str(&format!(", last {}", words::ago(at)));
    }
    let facts = Facts::new()
        .label_width(dp(104.))
        .text("For", kind(&pattern.category))
        .text("Runs on", runs)
        .maybe("Delivered by", text(&pattern.delivery))
        .maybe("Set up with", text(&humanize(&pattern.iac)))
        .text("Worked", record(pattern))
        .text("Security", words::percent(pattern.security_score))
        .text("Effort", format!("{} of 5", pattern.complexity))
        .text("Costs a month", cost(pattern))
        .text("Used by", used)
        .maybe("A project needs", tags(&pattern.requires))
        .maybe("Made of", tags(&pattern.technologies))
        .text("From", from);
    div().px(theme::SM).child(facts).into_any_element()
}

fn costs(pattern: &Pattern, cx: &App) -> Option<AnyElement> {
    let p = palette(cx);
    (!pattern.cost_lines.is_empty()).then(|| {
        v_flex()
            .child(section("What it costs", None, cx))
            .children(pattern.cost_lines.iter().map(|line| {
                h_flex()
                    .px(theme::SM)
                    .py(dp(5.))
                    .gap(theme::MD)
                    .border_t_1()
                    .border_color(p.hairline)
                    .child(div().flex_1().min_w_0().child(line.item.clone()))
                    .child(
                        div()
                            .flex_none()
                            .max_w(relative(0.45))
                            .text_color(p.dim)
                            .child(line.note.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(dp(56.))
                            .text_right()
                            .font_features(theme::tabular())
                            .child(words::dollars(line.monthly_usd)),
                    )
            }))
            .into_any_element()
    })
}

fn steps(pattern: &Pattern, cx: &App) -> Option<AnyElement> {
    let p = palette(cx);
    let step = |ix: usize, step: &sdi_client::models::PlanStep| {
        h_flex()
            .items_start()
            .px(theme::SM)
            .py(theme::SM)
            .gap(theme::MD)
            .border_t_1()
            .border_color(p.hairline)
            .child(
                div()
                    .flex_none()
                    .w(dp(16.))
                    .text_color(p.dim)
                    .font_features(theme::tabular())
                    .child(SharedString::from((ix + 1).to_string())),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(dp(2.))
                    .child(div().font_weight(FontWeight::MEDIUM).child(step.title.clone()))
                    .child(div().text_color(p.dim).child(step.description.clone()))
                    .children((!step.verification.is_empty()).then(|| {
                        div()
                            .text_size(theme::CAPTION)
                            .text_color(p.dim)
                            .child(format!("Checked by: {}", step.verification))
                    })),
            )
    };
    (!pattern.plan.is_empty()).then(|| {
        v_flex()
            .child(section("Steps", Some(pattern.plan.len() as i64), cx))
            .children(pattern.plan.iter().enumerate().map(|(ix, one)| step(ix, one)))
            .into_any_element()
    })
}

impl Render for PatternSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        region(&self.pattern, Shape::Text(8), cx, |pattern, cx| {
            let retired = (pattern.status == PatternStatus::Deprecated)
                .then(|| note(Tone::Warn, "Retired: it is no longer proposed.", None, cx));
            outdent(
                v_flex()
                    .w_full()
                    .pb(theme::XXL)
                    .gap(theme::XL)
                    .text_size(theme::BODY)
                    .line_height(relative(1.45))
                    .children(retired)
                    .child(div().px(theme::SM).child(pattern.summary.clone()))
                    .child(facts(pattern))
                    .children(points("Speaks for it", &pattern.pros, cx))
                    .children(points("Speaks against it", &pattern.cons, cx))
                    .children(costs(pattern, cx))
                    .children(steps(pattern, cx)),
            )
            .into_any_element()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_counts_deployments_and_incidents() {
        let mut pattern = Pattern::default();
        assert_eq!(record(&pattern), "Nothing deployed with it yet");
        (pattern.deployments, pattern.success_rate) = (42, 0.95);
        let quiet = record(&pattern);
        assert!(quiet.ends_with("of 42 deployments"), "{quiet}");
        pattern.incidents = 1;
        assert!(record(&pattern).ends_with(", 1 incident"));
    }

    #[test]
    fn clouds_have_their_own_names() {
        assert_eq!(cloud("gcp"), "Google Cloud");
        assert_eq!(cloud("open_stack"), "Open stack");
    }
}
