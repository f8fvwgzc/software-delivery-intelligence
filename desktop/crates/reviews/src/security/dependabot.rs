//! Turning on Dependabot: what is off is chosen, what is on is said and never sent.

use gpui::{
    Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div, relative,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::checkbox::Checkbox;
use gpui_component::{Disableable as _, h_flex, v_flex};
use sdi_client::models::{ConfigureDependabotRequest, SecurityOverview};
use sdi_ui::parts::{Tone, button, close_dialog, dialog_body, note, primary};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Query, Work, Working, toast, touch};

/// One of the three things that can be turned on.
struct Part {
    id: &'static str,
    label: &'static str,
    text: &'static str,
    /// It is on already.
    on: bool,
    /// What GitHub says about it now, when that matters.
    now: Option<&'static str>,
}

const UNKNOWN: &str = "GitHub did not say whether it is on.";

fn parts(overview: &SecurityOverview) -> [Part; 3] {
    [
        Part {
            id: "alerts",
            label: "Alerts",
            text: "GitHub says when a dependency has a known weakness.",
            on: overview.alerts == "enabled",
            now: (overview.alerts == "unknown").then_some(UNKNOWN),
        },
        Part {
            id: "fixes",
            label: "Fixes",
            text: "Dependabot opens a pull request for each alert. Alerts are turned on with them.",
            on: overview.security_updates == "enabled",
            now: match overview.security_updates.as_str() {
                "unknown" => Some(UNKNOWN),
                "paused" => Some("Paused now."),
                _ => None,
            },
        },
        Part {
            id: "file",
            label: "Regular updates",
            text: "Opens a pull request with a .github/dependabot.yml for what this repository uses. You merge it.",
            on: overview.config_present,
            now: None,
        },
    ]
}

/// Nothing is left to turn on.
pub fn is_all_on(overview: &SecurityOverview) -> bool {
    parts(overview).iter().all(|part| part.on)
}

/// What is known to be off. What GitHub did not tell is left to the person.
fn chosen_at_first(overview: &SecurityOverview) -> [bool; 3] {
    parts(overview).map(|part| !part.on && part.now != Some(UNKNOWN))
}

/// The request for what is chosen; `None` when that is nothing.
fn request(chosen: [bool; 3], overview: &SecurityOverview) -> Option<ConfigureDependabotRequest> {
    let parts = parts(overview);
    let send = |ix: usize| (chosen[ix] && !parts[ix].on).then_some(true);
    let request = ConfigureDependabotRequest {
        alerts: send(0),
        security_updates: send(1),
        config_file: send(2),
    };
    (request != ConfigureDependabotRequest::default()).then_some(request)
}

pub struct TurnOn {
    overview: SecurityOverview,
    query: Entity<Query<SecurityOverview>>,
    chosen: [bool; 3],
    error: Option<SharedString>,
    work: Work,
}

impl Working for TurnOn {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl TurnOn {
    pub fn new(overview: SecurityOverview, query: Entity<Query<SecurityOverview>>) -> Self {
        Self {
            chosen: chosen_at_first(&overview),
            overview,
            query,
            error: None,
            work: Work::default(),
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(body) = request(self.chosen, &self.overview) else {
            return;
        };
        let id = self.overview.project_id.clone();
        self.error = None;
        self.act_or(
            "turn-on",
            move |api| api.configure_dependabot(&id, &body),
            |this, answer, window, cx| {
                close_dialog(window, cx);
                toast::ok(
                    "Asked for. The run first waits for access to the repository's settings",
                    window,
                    cx,
                );
                let overview = SecurityOverview {
                    configure_execution_id: Some(answer.execution_id),
                    ..this.overview.clone()
                };
                this.query.update(cx, |query, cx| query.put(overview, cx));
                touch([Family::Executions, Family::Approvals], cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for TurnOn {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let working = self.work.is("turn-on");
        let chosen = self.chosen;
        let rows = parts(&self.overview).into_iter().enumerate().map(|(ix, part)| {
            let under = match part.now {
                _ if part.on => "It is on already.".to_owned(),
                Some(now) => format!("{} {now}", part.text),
                None => part.text.to_owned(),
            };
            h_flex()
                .w_full()
                .items_start()
                .gap(theme::MD)
                .py(dp(10.))
                .border_t_1()
                .border_color(p.hairline)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(dp(2.))
                        .child(
                            Checkbox::new(part.id)
                                .label(part.label)
                                .checked(part.on || chosen[ix])
                                .disabled(part.on || working)
                                .on_click(cx.listener(move |this, on, _, cx| {
                                    this.chosen[ix] = *on;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .pl(dp(21.))
                                .text_size(theme::CAPTION)
                                .line_height(relative(1.45))
                                .text_color(p.dim)
                                .child(under),
                        ),
                )
        });
        let rows: Vec<_> = rows.collect();
        let what = "An execution changes the settings of the repository. That takes admin access for a limited time, so \
                    the run first stops and asks for it. Nothing changes before.";
        let content = v_flex()
            .gap(theme::LG)
            .child(div().child(what))
            .child(v_flex().w_full().children(rows))
            .children(self.error.clone().map(|error| note(Tone::Bad, error, None, cx)));
        dialog_body(
            content,
            [
                button("keep", "Not now")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("turn-on", "Turn on")
                    .loading(working)
                    .disabled(request(chosen, &self.overview).is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overview(alerts: &str, updates: &str, file: bool) -> SecurityOverview {
        SecurityOverview {
            alerts: alerts.into(),
            security_updates: updates.into(),
            config_present: file,
            ..Default::default()
        }
    }

    #[test]
    fn what_is_on_is_never_sent() {
        let half = overview("enabled", "paused", false);
        assert_eq!(chosen_at_first(&half), [false, true, true]);
        let sent = request([true, true, false], &half).expect("something is off");
        assert_eq!(
            (sent.alerts, sent.security_updates, sent.config_file),
            (None, Some(true), None)
        );
        assert_eq!(request([true, false, false], &half), None);
    }

    #[test]
    fn what_github_did_not_tell_is_not_chosen_for_anybody() {
        assert_eq!(
            chosen_at_first(&overview("unknown", "unknown", false)),
            [false, false, true]
        );
        assert!(is_all_on(&overview("enabled", "enabled", true)));
        assert!(!is_all_on(&overview("unknown", "enabled", true)));
    }
}
