//! What was read from the image of a release (CONTRACT.md §22.1): the findings, the programs with
//! their hardening, and the packages in it.

use std::collections::BTreeMap;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{
    InspectedBinary, InspectedComponent, InspectionFinding, InspectionReport, InspectionToolRun, humanize,
};
use sdi_ui::parts::{Facts, ListRow, Status, Tone, code_block, mono, more_rows, tip};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::words;

use super::ReleaseSheet;
use crate::labels::severity_tone;
use crate::sheet::{nothing, opened, part};

/// A report keeps up to 2,000 packages.
const COMPONENTS: usize = 200;
const SEVERITIES: [&str; 5] = ["critical", "high", "medium", "low", "info"];

fn rank(severity: &str) -> usize {
    SEVERITIES
        .iter()
        .position(|s| *s == severity)
        .unwrap_or(SEVERITIES.len())
}

/// What a hardening property protects against is said by its usual name.
fn property(name: &str) -> String {
    match name {
        "pie" | "nx" | "relro" | "rpath" | "runpath" => name.to_ascii_uppercase(),
        "stack_protector" => "stack canary".into(),
        "fortify" => "fortify".into(),
        "stripped" => "stripped symbols".into(),
        other => humanize(other).to_lowercase(),
    }
}

/// The protections a program has, and those it lacks: `None` for what says nothing either way.
fn protects(name: &str, state: &str) -> Option<bool> {
    match (name, state) {
        // A path to search libraries in is the risk, not the protection.
        ("rpath" | "runpath", "enabled") => Some(false),
        ("rpath" | "runpath", _) | (_, "not_applicable" | "unknown") => None,
        // Symbols in a program are no hole.
        ("stripped", "enabled") => Some(true),
        ("stripped", _) => None,
        (_, "enabled") => Some(true),
        _ => Some(false),
    }
}

/// What a program was written with, and that it came with the system when nobody here wrote it.
fn language(binary: &InspectedBinary) -> String {
    let language: String = match binary.language.as_str() {
        "go" => "Go".into(),
        "rust" => "Rust".into(),
        "c" => "C".into(),
        "cpp" | "c++" | "c_cpp" => "C or C++".into(),
        "" => "An unknown language".into(),
        other => humanize(other),
    };
    let toolchain = binary.toolchain.as_deref().filter(|t| !t.is_empty());
    let whose = (!binary.application).then_some("not yours");
    let parts = [Some(language.as_str()), toolchain, whose];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// How many packages of each kind there are, the most first.
fn by_ecosystem(components: &[InspectedComponent]) -> Vec<(&str, usize)> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for component in components {
        *counts.entry(component.ecosystem.as_str()).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    counts
}

fn quiet(text: impl Into<gpui::SharedString>, cx: &App) -> gpui::Div {
    div()
        .text_size(theme::CAPTION)
        .text_color(palette(cx).dim)
        .child(text.into())
}

fn finding(finding: &InspectionFinding, first: bool, cx: &App) -> AnyElement {
    let p = palette(cx);
    v_flex()
        .w_full()
        .py(theme::MD)
        .gap(dp(4.))
        .when(!first, |s| s.border_t_1().border_color(p.hairline))
        .child(
            h_flex()
                .w_full()
                .gap(theme::MD)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_weight(FontWeight::MEDIUM)
                        .child(finding.title.clone()),
                )
                .child(Status::new(
                    humanize(&finding.severity),
                    severity_tone(&finding.severity),
                )),
        )
        .child(div().text_color(p.dim).child(finding.detail.clone()))
        .child(div().child(finding.fix.clone()))
        .child(
            h_flex()
                .gap(theme::MD)
                .text_color(p.dim)
                .child(mono(finding.rule.clone(), cx))
                .children(finding.path.clone().map(|path| mono(path, cx).min_w_0().truncate())),
        )
        .into_any_element()
}

pub fn findings(report: &InspectionReport, cx: &mut Context<ReleaseSheet>) -> AnyElement {
    let mut all: Vec<_> = report.findings.iter().collect();
    all.sort_by_key(|f| rank(&f.severity));
    let unread = (!report.limitations.is_empty()).then(|| {
        let list = report.limitations.iter().map(|text| nothing(text.clone(), cx));
        part("Not read", None, v_flex().w_full().gap(theme::XS).children(list), cx)
    });
    v_flex()
        .w_full()
        .gap(theme::LG)
        .when(all.is_empty(), |s| {
            s.child(quiet("Nothing was found in what was read.", cx))
        })
        .when(!all.is_empty(), |s| {
            s.child(
                v_flex()
                    .w_full()
                    .children(all.iter().enumerate().map(|(ix, f)| finding(f, ix == 0, cx))),
            )
        })
        .children(unread)
        .into_any_element()
}

fn tool(ix: usize, run: &InspectionToolRun, cx: &App) -> AnyElement {
    let (word, tone) = if run.ok {
        ("Done", Tone::Quiet)
    } else {
        ("Failed", Tone::Bad)
    };
    v_flex()
        .w_full()
        .gap(theme::XS)
        .child(
            h_flex()
                .gap(theme::MD)
                .child(
                    mono(format!("{} {}", run.command, run.path), cx)
                        .min_w_0()
                        .flex_1()
                        .truncate(),
                )
                .child(Status::new(word, tone)),
        )
        .child(code_block(("tool", ix), &run.summary, "text", cx))
        .into_any_element()
}

/// What a program was built from, and which protections it has. For one it lacks, what that was read
/// from says more than its name.
fn program_facts(binary: &InspectedBinary, cx: &App) -> Facts {
    let revision = binary.build_settings.as_ref().and_then(|b| b.get("vcs.revision"));
    let of_state = |wanted: bool| {
        let rows = binary.hardening.iter();
        rows.filter(move |row| protects(&row.property, &row.state) == Some(wanted))
    };
    let has: Vec<String> = of_state(true).map(|row| property(&row.property)).collect();
    let inside =
        (binary.embedded_dependencies == Some(true)).then(|| words::counted(binary.dependency_count, "package"));
    let mut facts = Facts::new()
        .label_width(dp(140.))
        .text(
            "Built for",
            format!("{}, {}", binary.machine, humanize(&binary.kind).to_lowercase()),
        )
        .maybe("Built from", revision.map(|sha| mono(words::sha(sha), cx)))
        .maybe("Module", binary.main_module.clone().map(|m| mono(m, cx)))
        .maybe("Has inside", inside)
        .text("Protected by", has.join(", "));
    for row in of_state(false) {
        facts = facts.text(format!("Without {}", property(&row.property)), &row.basis);
    }
    facts
}

impl ReleaseSheet {
    fn binary(&self, ix: usize, binary: &InspectedBinary, cx: &mut Context<Self>) -> AnyElement {
        let open = self.open.contains(&ix);
        let lacks: Vec<String> = binary
            .hardening
            .iter()
            .filter(|row| protects(&row.property, &row.state) == Some(false))
            .map(|row| property(&row.property))
            .collect();
        let state = if lacks.is_empty() {
            Status::new("Hardened", Tone::Good)
        } else {
            Status::new(format!("{} missing", lacks.len()), Tone::Warn).tip(format!("Missing: {}", lacks.join(", ")))
        };
        let row = ListRow::with(("binary", ix), mono(binary.path.clone(), cx).min_w_0().truncate())
            .first(ix == 0)
            .detail(language(binary))
            .trail(state)
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.open.remove(&ix) {
                    this.open.insert(ix);
                }
                cx.notify();
            }));
        let details = open.then(|| opened(program_facts(binary, cx)));
        v_flex().w_full().child(row).children(details).into_any_element()
    }

    pub(super) fn contents(&self, report: &InspectionReport, cx: &mut Context<Self>) -> AnyElement {
        let system = report.os.as_ref().map(|os| {
            if os.pretty_name.is_empty() {
                format!("{} {}", os.id, os.version_id)
            } else {
                os.pretty_name.clone()
            }
        });
        let read = format!(
            "{} of {}, {}",
            report.layers_read,
            words::counted(report.layers, "layer"),
            words::counted(report.files_seen, "file")
        );
        let facts = Facts::new()
            .label_width(dp(140.))
            .text("System", system.unwrap_or_default())
            .text("Platform", &report.platform)
            .text("Read", read);
        let programs = report
            .binaries
            .iter()
            .enumerate()
            .map(|(ix, binary)| self.binary(ix, binary, cx))
            .collect::<Vec<_>>();
        let tools = report.tools.as_deref().unwrap_or_default();
        let second = (!tools.is_empty()).then(|| {
            let list = tools.iter().enumerate().map(|(ix, run)| tool(ix, run, cx));
            let list = v_flex().w_full().px(theme::SM).gap(theme::MD).children(list);
            part("Second reading", None, list, cx)
        });
        v_flex()
            .w_full()
            .gap(theme::XL)
            .child(facts)
            .child(part(
                "Programs",
                None,
                if programs.is_empty() {
                    nothing("No program of its own is in the image.", cx)
                } else {
                    v_flex().w_full().children(programs).into_any_element()
                },
                cx,
            ))
            .child(self.components(&report.components, cx))
            .children(second)
            .into_any_element()
    }

    fn components(&self, components: &[InspectedComponent], cx: &mut Context<Self>) -> AnyElement {
        if components.is_empty() {
            return part("Packages", None, nothing("No list of packages was found.", cx), cx);
        }
        let kinds = by_ecosystem(components)
            .into_iter()
            .map(|(kind, n)| format!("{} {kind}", words::number(n as i64)))
            .collect::<Vec<_>>()
            .join(", ");
        let shown = if self.all_components { COMPONENTS } else { 0 };
        let p = palette(cx);
        let rows = components.iter().take(shown).enumerate().map(|(ix, c)| {
            h_flex()
                .id(("component", ix))
                .w_full()
                .h(dp(24.))
                .gap(theme::MD)
                .child(mono(c.name.clone(), cx).flex_1().min_w_0().truncate())
                .child(
                    mono(c.version.clone(), cx)
                        .flex_none()
                        .max_w(dp(200.))
                        .truncate()
                        .text_color(p.dim),
                )
                .child(quiet(c.ecosystem.clone(), cx).flex_none().w(dp(60.)).text_right())
                .tooltip(tip(c.path.clone()))
        });
        let rows: Vec<_> = rows.collect();
        let words_more = if self.all_components { "Hide them" } else { "List them" };
        let cut = (self.all_components && components.len() > COMPONENTS)
            .then(|| nothing(format!("These are the first {COMPONENTS}."), cx));
        let more = more_rows(
            "components",
            words_more,
            cx.listener(|this, _, _, cx| {
                this.all_components = !this.all_components;
                cx.notify();
            }),
            cx,
        );
        let list = v_flex()
            .w_full()
            .child(nothing(kinds, cx))
            .child(v_flex().w_full().px(theme::SM).pt(theme::SM).children(rows))
            .children(cut)
            .child(more);
        part("Packages", Some(components.len() as i64), list, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_path_is_a_risk_and_symbols_are_none() {
        assert_eq!(protects("pie", "enabled"), Some(true));
        assert_eq!(protects("pie", "disabled"), Some(false));
        assert_eq!(protects("relro", "partial"), Some(false));
        assert_eq!(protects("rpath", "enabled"), Some(false));
        assert_eq!(protects("rpath", "disabled"), None);
        assert_eq!(protects("stripped", "disabled"), None);
        assert_eq!(protects("fortify", "unknown"), None);
    }

    #[test]
    fn packages_are_counted_by_kind() {
        let of = |ecosystem: &str| InspectedComponent {
            ecosystem: ecosystem.into(),
            ..Default::default()
        };
        assert_eq!(
            by_ecosystem(&[of("npm"), of("deb"), of("npm")]),
            [("npm", 2), ("deb", 1)]
        );
    }

    #[test]
    fn severities_have_an_order() {
        let mut all = ["low", "strange", "critical", "medium"];
        all.sort_by_key(|s| rank(s));
        assert_eq!(all, ["critical", "medium", "low", "strange"]);
    }
}
