//! Security: the dependencies with a known weakness, and whether Dependabot watches them.

mod dependabot;
mod vulnerability;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use sdi_client::SecurityOverviewQuery;
use sdi_client::models::{Review, Role, SecurityOverview, SeverityCount};
use sdi_ui::parts::{
    Col, Facts, Frame, Off as _, Page, Shape, Status, Table, TableRow, Tone, button, cell, columns, empty, icon_button,
    link, mono, more_rows, open_dialog, primary, region, segmented, stack,
};
use sdi_ui::theme::dp;
use sdi_ui::{Family, Fetch, ProjectTab, Query, Route, Work, Working, icons, needs, words};

use crate::{looks, reviews};

/// Rows shown at first.
const SHOWN: usize = 30;

const COLS: [Col; 5] = [
    Col::fixed("Severity", 74.),
    Col::flex("Package", 1.1),
    Col::flex("What is wrong", 2.),
    Col::flex("Fixed in", 0.9),
    Col::fixed("Update", 64.).right(),
];

/// Severities that have something, in the server's order.
fn present(counts: &[SeverityCount]) -> Vec<&SeverityCount> {
    counts.iter().filter(|row| row.count > 0).collect()
}

/// Where the list comes from.
fn source(source: &str) -> &str {
    match source {
        "dependabot" => "Dependabot",
        "osv" => "the OSV database",
        other => other,
    }
}

/// How one of Dependabot's two switches stands.
fn switch(state: &str) -> Status {
    match state {
        "enabled" => Status::new("On", Tone::Good),
        "paused" => Status::new("Paused", Tone::Warn),
        "disabled" => Status::new("Off", Tone::Warn),
        _ => Status::new("Not known", Tone::Quiet).tip("The access SDI has may not read this setting"),
    }
}

pub struct SecurityView {
    project: SharedString,
    overview: Entity<Query<SecurityOverview>>,
    /// Leads from an update to its review.
    reviews: Entity<Query<Vec<Review>>>,
    /// The chosen severity; `None` is all.
    severity: Option<String>,
    /// The row that is open.
    open: Option<usize>,
    all: bool,
    /// Dependabot was being turned on in the last answer.
    configuring: bool,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for SecurityView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl SecurityView {
    pub fn new(project: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let id = project.clone();
        let fetch = Fetch::new(format!("project/{project}/security"), move |api| {
            api.security_overview(&id, &SecurityOverviewQuery::default())
        })
        .on([Family::Security])
        .about(project.clone());
        let overview = Query::new(fetch, cx);
        let reviews = Query::new(reviews::fetch(Some(&project)), cx);
        let known = overview.read(cx).value();
        let configuring = known.is_some_and(|overview| overview.configure_execution_id.is_some());
        let subscriptions = vec![
            cx.observe_in(&overview, window, |this, _, window, cx| this.arrived(window, cx)),
            cx.observe(&reviews, |_, _, cx| cx.notify()),
        ];
        Self {
            project,
            overview,
            reviews,
            severity: None,
            open: None,
            all: false,
            configuring,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    /// When the run that turns Dependabot on has ended, the settings are new: GitHub is asked at once,
    /// as the server would answer with the old ones for minutes.
    fn arrived(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.notify();
        let Some(overview) = self.overview.read(cx).value() else {
            return;
        };
        let configuring = overview.configure_execution_id.is_some();
        if std::mem::replace(&mut self.configuring, configuring) && !configuring {
            self.refresh(window, cx);
        }
    }

    /// Lets the server ask GitHub, instead of answering with what it read up to five minutes ago.
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.project.clone();
        let query = SecurityOverviewQuery { refresh: Some(true) };
        self.act(
            "refresh",
            move |api| api.security_overview(&id, &query),
            |this, answer, _, cx| {
                // This one is new already.
                this.configuring = false;
                this.overview.update(cx, |overview, cx| overview.put(answer, cx));
            },
            window,
            cx,
        );
    }

    /// Where an update is decided: its review, or the list of pull requests when it has none.
    fn update_route(&self, number: i64, cx: &App) -> Route {
        let reviews = self.reviews.read(cx).value();
        let review = reviews.and_then(|reviews| reviews.iter().find(|review| review.pr_number == number));
        match review {
            Some(review) => Route::review(review.id.clone()),
            None => Route::project(self.project.clone(), ProjectTab::PullRequests),
        }
    }

    fn table(&self, overview: &SecurityOverview, cx: &mut Context<Self>) -> AnyElement {
        let found: Vec<_> = overview
            .vulnerabilities
            .iter()
            .enumerate()
            .filter(|(_, v)| self.severity.as_ref().is_none_or(|severity| *severity == v.severity))
            .collect();
        let shown = if self.all { found.len() } else { SHOWN };
        let rows: Vec<TableRow> = found
            .iter()
            .take(shown)
            .map(|(ix, v)| {
                let (word, tone) = looks::advisory_look(&v.severity);
                let ix = *ix;
                let is_open = self.open == Some(ix);
                TableRow::new([
                    Status::new(word, tone).into_any_element(),
                    cell::name(v.package.clone()),
                    cell::text(v.summary.clone()),
                    match &v.fixed_version {
                        Some(version) => cell::mono(version.clone(), cx),
                        None => cell::dim("No fix yet", cx),
                    },
                    match v.fix_pull_request {
                        Some(number) => link(self.update_route(number, cx), format!("#{number}"), cx),
                        None => cell::dim(words::NONE, cx),
                    },
                ])
                .selected(is_open)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.open = (this.open != Some(ix)).then_some(ix);
                    cx.notify();
                }))
                .below(is_open.then(|| vulnerability::details(v, cx)))
            })
            .collect();
        let rest = found.len().saturating_sub(shown);
        let more = (rest > 0).then(|| {
            let all = cx.listener(|this, _, _, cx| {
                this.all = true;
                cx.notify();
            });
            more_rows("more-vulnerabilities", format!("Show {rest} more"), all, cx)
        });
        div()
            .w_full()
            .child(Table::new("vulnerabilities", COLS).rows(rows))
            .children(more)
            .into_any_element()
    }

    fn list(&self, overview: &SecurityOverview, cx: &mut Context<Self>) -> Frame {
        let frame = Frame::new("Vulnerable dependencies").flush();
        if overview.source == "none" {
            let text = overview
                .source_note
                .clone()
                .unwrap_or_else(|| "Neither Dependabot nor the OSV database answered.".into());
            let again = button("again", "Try again")
                .icon(icons::refresh())
                .loading(self.work.is("refresh"))
                .on_click(cx.listener(|this, _, window, cx| this.refresh(window, cx)))
                .into_any_element();
            return frame.child(empty(
                icons::alert(),
                "The list could not be read",
                text,
                Some(again),
                cx,
            ));
        }
        if overview.vulnerabilities.is_empty() {
            let text = if overview.source == "dependabot" {
                "Dependabot has no open alert for this repository."
            } else {
                "No advisory names a version this project uses. Ranges of versions are not looked up."
            };
            return frame.child(empty(icons::ok(), "Nothing known is wrong", text, None, cx));
        }
        let counts = present(&overview.by_severity);
        let filter = (counts.len() > 1).then(|| {
            let severities: Vec<String> = counts.iter().map(|row| row.severity.clone()).collect();
            let at = self
                .severity
                .as_ref()
                .and_then(|severity| severities.iter().position(|s| s == severity))
                .map_or(0, |at| at + 1);
            let labels: Vec<String> = std::iter::once("All".to_owned())
                .chain(counts.iter().map(|row| {
                    let (word, _) = looks::advisory_look(&row.severity);
                    format!("{word} {}", words::number(row.count))
                }))
                .collect();
            let pick = cx.listener(move |this, ix: &usize, _, cx| {
                this.severity = ix.checked_sub(1).and_then(|ix| severities.get(ix).cloned());
                (this.open, this.all) = (None, false);
                cx.notify();
            });
            segmented("severities", labels, at, move |ix, window, cx| pick(&ix, window, cx))
        });
        let cut = overview
            .truncated
            .then(|| div().child("GitHub has more. The least severe ones are left out."));
        let frame = frame
            .count(overview.vulnerabilities.len())
            .hint(format!("From {}", source(&overview.source)))
            .actions(filter)
            .child(self.table(overview, cx));
        match cut {
            Some(cut) => frame.foot(cut),
            None => frame,
        }
    }

    fn watch(&self, overview: &SecurityOverview, cx: &App) -> Frame {
        let ecosystems = overview.config_ecosystems.iter().map(|e| vulnerability::ecosystem(e));
        let ecosystems = ecosystems.collect::<Vec<_>>().join(", ");
        let file = match &overview.config_path {
            Some(path) if overview.config_present => mono(looks::file_name(path).to_owned(), cx).into_any_element(),
            None if overview.config_present => div().child("There").into_any_element(),
            _ => cell::dim("None", cx),
        };
        let updates = match overview.open_dependabot_pull_requests {
            0 => cell::dim("None is open", cx),
            n => {
                let pulls = Route::project(self.project.clone(), ProjectTab::PullRequests);
                link(pulls, words::counted(n, "pull request"), cx)
            }
        };
        let facts = Facts::new()
            .label_width(dp(84.))
            .fact("Alerts", switch(&overview.alerts))
            .fact("Fixes", switch(&overview.security_updates))
            .fact("Open", updates)
            .fact("File", file)
            .maybe(
                "Updates",
                (!ecosystems.is_empty()).then(|| div().min_w_0().child(ecosystems)),
            );
        Frame::new("Dependabot").child(facts)
    }

    fn actions(&self, overview: &SecurityOverview, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let refresh = icon_button("refresh", icons::refresh(), "Ask GitHub again")
            .loading(self.work.is("refresh"))
            .on_click(cx.listener(|this, _, window, cx| this.refresh(window, cx)))
            .into_any_element();
        if let Some(run) = &overview.configure_execution_id {
            let words = "Dependabot is being turned on";
            return vec![refresh, link(Route::execution(run.clone()), words, cx)];
        }
        if dependabot::is_all_on(overview) {
            return vec![refresh];
        }
        let (overview, query) = (overview.clone(), self.overview.clone());
        let turn_on = primary("dependabot", "Turn on Dependabot")
            .on_click(move |_, window, cx| {
                let view = cx.new(|_| dependabot::TurnOn::new(overview.clone(), query.clone()));
                open_dialog("Turn on Dependabot", dp(460.), view, window, cx);
            })
            .off(needs(Role::Admin, cx));
        vec![refresh, turn_on]
    }
}

impl Render for SecurityView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let overview = self.overview.read(cx).value().cloned();
        let mut page = Page::new("Security");
        if let Some(overview) = overview {
            page = page
                .subtitle(format!("Read {}", words::ago(overview.checked_at)))
                .actions(self.actions(&overview, cx));
        }
        page.child(region(&self.overview, Shape::Rows(6), cx, |overview, cx| {
            let list = self.list(overview, cx);
            // Why it is not Dependabot's list. Without any list the reason stands in its place.
            let why = overview.source_note.clone().filter(|_| overview.source != "none");
            let mut aside = vec![self.watch(overview, cx).into_any_element()];
            aside.extend(why.map(|why| {
                Frame::new("About this list")
                    .child(div().text_size(sdi_ui::theme::CAPTION).child(why))
                    .into_any_element()
            }));
            columns(list, stack(aside), window, cx)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_severity_nothing_has_is_no_choice() {
        let count = |severity: &str, count| SeverityCount {
            severity: severity.into(),
            count,
        };
        let counts = [count("critical", 0), count("high", 2), count("low", 1)];
        let present: Vec<&str> = present(&counts).iter().map(|row| row.severity.as_str()).collect();
        assert_eq!(present, ["high", "low"]);
    }
}
