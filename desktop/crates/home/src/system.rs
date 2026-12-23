//! System: whether the server's services answer, whose GitHub access it uses, and what it holds.

use chrono::TimeDelta;
use gpui::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use sdi_client::DeliveryStatsQuery;
use sdi_client::models::{
    DeliveryStats, GithubAccount, IntelligenceStats, KnowledgeStats, ServiceStatus, SystemStatus, humanize,
};
use sdi_ui::parts::{
    Col, Facts, Frame, Meter, Page, Shape, Status, Table, TableRow, Tone, button, cell, columns, mono, open_url,
    region, stack,
};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Family, Fetch, Query, app, icons, words};

pub struct SystemView {
    system: Entity<Query<SystemStatus>>,
    github: Entity<Query<GithubAccount>>,
    knowledge: Entity<Query<KnowledgeStats>>,
    intelligence: Entity<Query<IntelligenceStats>>,
    delivery: Entity<Query<DeliveryStats>>,
}

/// `3 d 4 h`, `4 h 12 min`, `12 min`.
fn uptime(seconds: i64) -> String {
    let seconds = seconds.max(0);
    let (days, hours, minutes) = (seconds / 86_400, seconds / 3_600 % 24, seconds / 60 % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, hours) => format!("{hours} h {minutes} min"),
        (days, hours) => format!("{days} d {hours} h"),
    }
}

/// The clock of the check counts whole milliseconds.
fn answers_in(ms: i64) -> String {
    if ms < 1 { "< 1 ms".into() } else { format!("{ms} ms") }
}

fn service_name(name: &str) -> String {
    if name == "gitops" {
        "GitOps".into()
    } else {
        humanize(name)
    }
}

fn state(status: ServiceStatus) -> Status {
    match status {
        ServiceStatus::Serving => Status::new("Answers", Tone::Good),
        ServiceStatus::NotServing => Status::new("Starting or stopping", Tone::Warn),
        ServiceStatus::Unreachable => Status::new("Not reachable", Tone::Bad),
        _ => Status::new("Unknown", Tone::Quiet),
    }
}

impl SystemView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let system = Query::new(Fetch::new("system", |api| api.system_status()), cx);
        let github = Query::new(Fetch::new("github/account", |api| api.get_account()), cx);
        let knowledge = Query::new(
            Fetch::new("stats/knowledge", |api| api.knowledge_stats()).on([Family::Scans]),
            cx,
        );
        let intelligence = Query::new(
            Fetch::new("stats/intelligence", |api| api.intelligence_stats()).on([Family::Proposals]),
            cx,
        );
        let delivery = Query::new(
            Fetch::new("stats/delivery", |api| {
                api.delivery_stats(&DeliveryStatsQuery::default())
            })
            .on([Family::Executions]),
            cx,
        );
        cx.observe(&system, |_, _, cx| cx.notify()).detach();
        cx.observe(&github, |_, _, cx| cx.notify()).detach();
        cx.observe(&knowledge, |_, _, cx| cx.notify()).detach();
        cx.observe(&intelligence, |_, _, cx| cx.notify()).detach();
        cx.observe(&delivery, |_, _, cx| cx.notify()).detach();
        Self {
            system,
            github,
            knowledge,
            intelligence,
            delivery,
        }
    }

    fn refresh(&self, cx: &mut Context<Self>) {
        self.system.update(cx, |query, cx| query.refetch(cx));
        self.github.update(cx, |query, cx| query.refetch(cx));
        self.knowledge.update(cx, |query, cx| query.refetch(cx));
        self.intelligence.update(cx, |query, cx| query.refetch(cx));
        self.delivery.update(cx, |query, cx| query.refetch(cx));
    }

    fn services(&self, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 4] = [
            Col::flex("Service", 1.),
            Col::fixed("State", 150.),
            Col::flex("Address", 1.4),
            Col::fixed("Answers in", 80.).right(),
        ];
        region(&self.system, Shape::Rows(5), cx, |system, cx| {
            let rows = system.services.iter().map(|service| {
                let up = service.status == ServiceStatus::Serving;
                let why = service.detail.clone().filter(|_| !up).map(|why| {
                    div()
                        .px(theme::SM)
                        .pb(theme::SM)
                        .text_size(theme::CAPTION)
                        .text_color(palette(cx).dim)
                        .child(why)
                        .into_any_element()
                });
                TableRow::new([
                    cell::name(service_name(&service.name)),
                    state(service.status).into_any_element(),
                    cell::dim(service.url.clone(), cx),
                    if up {
                        cell::text(answers_in(service.latency_ms))
                    } else {
                        cell::dim(words::NONE, cx)
                    },
                ])
                .below(why)
            });
            Table::new("services", COLS).rows(rows).into_any_element()
        })
    }

    fn server(&self, cx: &mut Context<Self>) -> AnyElement {
        let address: SharedString = app(cx).read(cx).client().server().to_owned().into();
        region(&self.system, Shape::Text(3), cx, |system, _| {
            Facts::new()
                .text("Address", &address)
                .text("Version", &system.version)
                .text("Running for", uptime(system.uptime_seconds))
                .into_any_element()
        })
    }

    fn github(&self, cx: &mut Context<Self>) -> AnyElement {
        region(&self.github, Shape::Text(4), cx, |account, cx| {
            if !account.token_configured {
                return div()
                    .text_color(palette(cx).dim)
                    .child("The server has no GitHub access of its own. People sign in with theirs.")
                    .into_any_element();
            }
            let access = match &account.error {
                Some(error) => Status::new("Refused by GitHub", Tone::Bad).tip(error.clone()),
                None => Status::new("Works", Tone::Good),
            };
            Facts::new()
                .fact("Account", open_url(account.html_url.clone(), account.login.clone(), cx))
                .fact("Access", access)
                .text(
                    "Repositories",
                    format!(
                        "{} private, {} public",
                        words::number(account.private_repos),
                        words::number(account.public_repos)
                    ),
                )
                .fact(
                    "Scopes",
                    mono(words::or_none(&account.scopes.join(", ")), cx)
                        .min_w_0()
                        .whitespace_normal(),
                )
                .into_any_element()
        })
    }

    fn held(&self, cx: &mut Context<Self>) -> AnyElement {
        let known = region(&self.knowledge, Shape::Text(5), cx, |stats, _| {
            numbers([
                ("Projects", stats.projects),
                ("Facts", stats.facts),
                ("Open questions", stats.open_questions),
                ("Parts on maps", stats.nodes),
                ("Connections", stats.edges),
                ("Passages for search", stats.chunks),
                ("Patterns", stats.patterns),
            ])
        });
        let decided = region(&self.intelligence, Shape::Text(4), cx, |stats, _| {
            numbers([
                ("Proposals", stats.proposals),
                ("Open", stats.proposals_open),
                ("Accepted", stats.proposals_accepted),
                ("Decisions", stats.decisions_active),
                ("Documents", stats.documents),
            ])
        });
        columns_of([
            Frame::new("Knowledge").child(known).into_any_element(),
            Frame::new("Proposals and decisions").child(decided).into_any_element(),
        ])
    }

    fn runs(&self, cx: &mut Context<Self>) -> AnyElement {
        region(&self.delivery, Shape::Text(5), cx, |stats, _| {
            Facts::new()
                .text("In all", words::number(stats.executions_total))
                .text("Under way", words::number(stats.executions_active))
                .text("Paused", words::number(stats.executions_paused))
                .text("Succeeded", words::percent(stats.success_rate))
                .text("Failures recovered", words::number(stats.failures_recovered))
                .text(
                    "Take on average",
                    words::duration(TimeDelta::seconds(stats.avg_duration_seconds)),
                )
                .label_width(theme::dp(120.))
                .into_any_element()
        })
    }

    fn model(&self, cx: &mut Context<Self>) -> AnyElement {
        region(&self.intelligence, Shape::Text(3), cx, |stats, cx| {
            let (used, cap) = (stats.reasoner_tokens_today, stats.reasoner_daily_token_cap);
            let facts = Facts::new()
                .text("Calls today", words::number(stats.reasoner_calls_today))
                .text("Tokens today", words::number(used))
                .maybe("Allowed a day", (cap > 0).then(|| words::number(cap)))
                .label_width(theme::dp(120.));
            let share = (cap > 0).then(|| used as f64 / cap as f64);
            stack([facts.into_any_element()])
                .gap(theme::MD)
                .children(share.map(|share| Meter::new(share, model_tone(share))))
                .text_color(palette(cx).ink)
                .into_any_element()
        })
    }
}

/// Ink until the day's allowance is nearly used.
fn model_tone(share: f64) -> Tone {
    match share {
        s if s >= 1. => Tone::Bad,
        s if s >= 0.8 => Tone::Warn,
        _ => Tone::Plain,
    }
}

fn numbers(facts: impl IntoIterator<Item = (&'static str, i64)>) -> AnyElement {
    facts
        .into_iter()
        .fold(Facts::new().label_width(theme::dp(130.)), |all, (name, n)| {
            all.text(name, words::number(n))
        })
        .into_any_element()
}

/// Frames beside each other that share the room.
fn columns_of(frames: impl IntoIterator<Item = AnyElement>) -> AnyElement {
    gpui_component::h_flex()
        .w_full()
        .items_start()
        .gap(theme::XXL)
        .children(frames.into_iter().map(|frame| div().flex_1().min_w_0().child(frame)))
        .into_any_element()
}

impl Render for SystemView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let asking = self.system.read(cx).is_loading();
        let refresh = button("refresh", "Check again")
            .icon(icons::refresh())
            .loading(asking)
            .on_click(cx.listener(|this, _, _, cx| this.refresh(cx)));
        let main = stack([
            Frame::new("Services")
                .flush()
                .child(self.services(cx))
                .into_any_element(),
            self.held(cx),
        ]);
        let aside = stack([
            Frame::new("Server").child(self.server(cx)).into_any_element(),
            Frame::new("GitHub").child(self.github(cx)).into_any_element(),
            Frame::new("Executions").child(self.runs(cx)).into_any_element(),
            Frame::new("Language model").child(self.model(cx)).into_any_element(),
        ]);
        let app: &App = cx;
        Page::new("System")
            .action(refresh)
            .child(columns(main, aside, window, app))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_running_has_two_parts_at_most() {
        assert_eq!(uptime(59), "0 min");
        assert_eq!(uptime(12 * 60), "12 min");
        assert_eq!(uptime(4 * 3_600 + 720), "4 h 12 min");
        assert_eq!(uptime(3 * 86_400 + 4 * 3_600), "3 d 4 h");
    }

    #[test]
    fn the_allowance_warns_before_it_is_used_up() {
        assert_eq!(model_tone(0.4), Tone::Plain);
        assert_eq!(model_tone(0.85), Tone::Warn);
        assert_eq!(model_tone(1.2), Tone::Bad);
    }
}
