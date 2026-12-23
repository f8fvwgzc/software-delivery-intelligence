//! What SDI stores about a workspace, how long, and whether that can be turned off. The same table is
//! part of the trust documents (CONTRACT.md §19); this one shows the values that are set here.

use gpui::{AnyElement, App, IntoElement, ParentElement as _, SharedString, Styled as _, div, relative};
use sdi_client::models::DataControls;
use sdi_ui::parts::{Col, Table, TableRow};
use sdi_ui::theme::{self, dp, palette};

use super::keep::{days, hours};

struct Kind {
    what: &'static str,
    detail: &'static str,
    long: SharedString,
    off: &'static str,
}

fn kinds(controls: &DataControls) -> Vec<Kind> {
    let kind = |what, detail, long: &str, off| Kind {
        what,
        detail,
        long: SharedString::from(long.to_owned()),
        off,
    };
    let files = match controls.code_cache.as_str() {
        "none" => "Not kept".into(),
        "session" => hours(controls.code_cache_ttl_hours),
        _ => "Until the project is disconnected".into(),
    };
    let excerpts = if controls.minimal_chunks {
        "At most 400 characters of each place, with its numbers for search"
    } else {
        "Pieces of files and documents, with their numbers for search"
    };
    let lines = match (controls.reasoner.as_str(), controls.code_to_model.as_str()) {
        ("off", _) | (_, "off") => "Off: nothing is sent",
        _ => "On: at most 120 lines around a finding, secrets taken out",
    };
    vec![
        kind(
            "What a scan found out",
            "Facts, the graph, dependencies, maturity, and data about pipelines and deployments",
            "Until the project is disconnected",
            "No, this is what SDI is for",
        ),
        kind(
            "Search index",
            excerpts,
            "Until the project is disconnected",
            "Can be made shorter",
        ),
        kind(
            "List of files",
            "Names and sizes, of the newest commit only",
            "Until the next scan",
            "No",
        ),
        kind(
            "Contents of files",
            "Those that were opened, or that a diagram needed",
            &files,
            "Yes",
        ),
        kind(
            "Proposals and what comes of them",
            "Decisions, documents, diagrams, reviews",
            "Until the workspace is deleted",
            "No",
        ),
        kind(
            "Executions",
            "Logs and outputs. The folder of a run is removed when it ends",
            "Until the workspace is deleted",
            "No",
        ),
        kind(
            "Questions to a language model",
            "Not stored, only how many tokens a day they took. Sent only while a model is allowed",
            "Counts only",
            "Yes",
        ),
        kind("Source lines for a language model", lines, "Not stored", "Yes"),
        kind(
            "Known vulnerabilities",
            "Name and version of packages a pull request adds are looked up at OSV",
            "24 hours",
            "By the server's operator",
        ),
        kind(
            "Contents of images",
            "Layers are deleted once read. The report names files, packages and variables, never their values",
            "The report as long as its release",
            "Yes, and it is off until an environment asks for it",
        ),
        kind(
            "Audit trail",
            "Who did what, when and from where",
            &days(controls.audit_retention_days),
            "No",
        ),
        kind(
            "Access to GitHub",
            "Made for each request and kept in memory for at most 55 minutes. Sign-ins are encrypted",
            "Until signing out",
            "No",
        ),
    ]
}

/// Words that wrap: this table is read, not scanned.
fn wrapped(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .py(dp(5.))
        .min_w_0()
        .line_height(relative(1.45))
        .child(text.into())
}

pub fn table(controls: &DataControls, cx: &App) -> AnyElement {
    const COLS: [Col; 3] = [
        Col::flex("What", 2.),
        Col::flex("How long", 1.),
        Col::flex("Can be turned off", 0.8),
    ];
    let p = palette(cx);
    let rows = kinds(controls).into_iter().map(|kind| {
        TableRow::new([
            div()
                .py(dp(5.))
                .min_w_0()
                .line_height(relative(1.45))
                .child(div().text_size(theme::BODY).child(kind.what))
                .child(div().text_color(p.dim).child(kind.detail))
                .into_any_element(),
            wrapped(kind.long).into_any_element(),
            wrapped(kind.off).text_color(p.dim).into_any_element(),
        ])
    });
    Table::new("stored", COLS).rows(rows).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_follows_the_controls() {
        let mut controls = DataControls {
            code_cache: "session".into(),
            code_cache_ttl_hours: 48,
            reasoner: "off".into(),
            code_to_model: "changed_lines".into(),
            ..Default::default()
        };
        let long = |controls: &DataControls, what: &str| {
            let kinds = kinds(controls);
            kinds.iter().find(|k| k.what == what).map(|k| k.long.to_string())
        };
        assert_eq!(long(&controls, "Contents of files").as_deref(), Some("2 days"));
        assert_eq!(long(&controls, "Audit trail").as_deref(), Some("Forever"));
        controls.code_cache = "none".into();
        assert_eq!(long(&controls, "Contents of files").as_deref(), Some("Not kept"));
        // Lines are only sent while a model is allowed at all.
        let lines = |c: &DataControls| kinds(c)[7].detail.to_owned();
        assert!(lines(&controls).starts_with("Off"));
        controls.reasoner = "claude".into();
        assert!(lines(&controls).starts_with("On"));
    }
}
