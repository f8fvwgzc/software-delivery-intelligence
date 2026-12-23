//! Policies: what SDI may do by itself, what waits for a person, and what never runs. The second tab
//! has the identities steps run as, and what those may do for a while.

mod grant;
mod identities;

use std::time::Duration;

use chrono::Utc;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div,
};
use gpui_component::h_flex;
use sdi_client::models::{Identity, Policy, PolicyDecision, RiskLevel, Role, UpdatePolicyRequest};
use sdi_ui::parts::{
    Col, Confirm, Frame, Page, Pick, Shape, Status, Table, TableRow, Tone, Width, cell, confirm, more_rows, region,
    stack, tabs, tip,
};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Family, Fetch, Query, Work, Working, icons, needs, toast, words};

use crate::rows::{only_for, pick_quiet};

/// What happens to a step before it runs. `approval` and `required` stop at the same gate; the
/// server only words the question differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Alone,
    Asks,
    Never,
}

const WAYS: [(Way, &str, &str); 3] = [
    (Way::Alone, "Runs by itself", "Nobody is asked"),
    (Way::Asks, "Waits for a person", "An approver decides each time"),
    (Way::Never, "Never runs", "Not even with an approval"),
];

fn way(decision: PolicyDecision) -> Way {
    match decision {
        PolicyDecision::Auto => Way::Alone,
        PolicyDecision::Approval | PolicyDecision::Required => Way::Asks,
        // A word nobody knows is treated as the server treats it: it does not run.
        _ => Way::Never,
    }
}

/// What a decision is called in the menu.
fn decision(decision: PolicyDecision) -> &'static str {
    match decision {
        PolicyDecision::Auto => "Runs by itself",
        PolicyDecision::Approval => "Asks a person",
        PolicyDecision::Required => "Always asks",
        _ => "Never runs",
    }
}

/// Only what is dangerous has a colour, so that it is seen.
fn risk(risk: RiskLevel, cx: &App) -> AnyElement {
    match risk {
        RiskLevel::High => Status::new("High", Tone::Bad).into_any_element(),
        RiskLevel::Blocked => Status::new("Too high", Tone::Bad).into_any_element(),
        RiskLevel::Medium => cell::text("Medium"),
        other => cell::dim(other.label(), cx),
    }
}

/// Whether the change lets something risky run without a person.
fn loosens(policy: &Policy, to: PolicyDecision) -> bool {
    way(policy.decision) != Way::Alone
        && way(to) == Way::Alone
        && !matches!(policy.risk, RiskLevel::Safe | RiskLevel::Unspecified)
}

/// The actions of one way: those that can be changed first, the riskiest of them on top.
fn of(way_: Way, policies: &[Policy]) -> Vec<Policy> {
    let mut some: Vec<Policy> = policies.iter().filter(|p| way(p.decision) == way_).cloned().collect();
    some.sort_by_cached_key(|p| (!p.editable, std::cmp::Reverse(p.risk), p.label.to_lowercase()));
    some
}

pub struct PoliciesView {
    policies: Entity<Query<Vec<Policy>>>,
    identities: Entity<Query<Vec<Identity>>>,
    /// Whether the identities are open instead of the actions.
    who: bool,
    /// Whether harmless actions that nobody can change are listed too.
    all: bool,
    work: Work,
}

impl Working for PoliciesView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl PoliciesView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let policies = Query::new(Fetch::new("policies", |api| api.list_policies()), cx);
        let identities = Query::new(
            Fetch::new("identities", |api| api.list_identities())
                // Resolving a blocked execution may give a permission too.
                .on([Family::Executions])
                .every(|all: &Vec<Identity>| next_end(all)),
            cx,
        );
        cx.observe(&policies, |_, _, cx| cx.notify()).detach();
        cx.observe(&identities, |_, _, cx| cx.notify()).detach();
        cx.observe(&sdi_ui::app(cx), |_, _, cx| cx.notify()).detach();
        Self {
            policies,
            identities,
            who: false,
            all: false,
            work: Work::default(),
        }
    }

    fn set(&mut self, policy: &Policy, to: PolicyDecision, window: &mut Window, cx: &mut Context<Self>) {
        let action = policy.action_type.clone();
        self.act(
            action.clone(),
            move |api| api.update_policy(&action, &UpdatePolicyRequest { decision: to }),
            |this, changed, window, cx| {
                let words = format!("{}: {}", changed.label, decision(changed.decision).to_lowercase());
                this.policies.update(cx, |query, cx| {
                    let Some(mut all) = query.value().map(|all| (**all).clone()) else {
                        return;
                    };
                    if let Some(old) = all.iter_mut().find(|p| p.action_type == changed.action_type) {
                        *old = changed;
                    }
                    query.put(all, cx);
                });
                toast::ok(words, window, cx);
            },
            window,
            cx,
        );
    }

    /// The decision as a menu, or as words with a lock where it is fixed.
    fn decide(&self, policy: &Policy, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        if !policy.editable {
            return h_flex()
                .id(("fixed", ix))
                .gap(theme::ICON_GAP)
                .text_color(p.dim)
                .child(icons::lock().size(theme::ICON_INLINE))
                .child(if way(policy.decision) == Way::Asks {
                    "Always asks"
                } else {
                    "Fixed"
                })
                .tooltip(tip("This cannot be changed: it is part of how SDI works"))
                .into_any_element();
        }
        if needs(Role::Admin, cx).is_some() {
            return cell::dim(decision(policy.decision), cx);
        }
        let view = cx.entity();
        let picks = [PolicyDecision::Auto, PolicyDecision::Approval, PolicyDecision::Required]
            .into_iter()
            .map(|to| {
                let (view, policy) = (view.clone(), policy.clone());
                let chosen = policy.decision == to;
                Pick::new(decision(to), move |window, cx| {
                    let set = {
                        let (view, policy) = (view.clone(), policy.clone());
                        move |window: &mut Window, cx: &mut App| {
                            view.update(cx, |this, cx| this.set(&policy, to, window, cx));
                        }
                    };
                    if !loosens(&policy, to) {
                        return set(window, cx);
                    }
                    let ask = Confirm::new(
                        "Let this run without asking?",
                        format!(
                            "“{}” has a {} risk. From the next execution on, nobody is asked before it runs, in any \
                             project.",
                            policy.label,
                            policy.risk.label().to_lowercase()
                        ),
                        "Let it run",
                    );
                    confirm(ask.danger(), set, window, cx);
                })
                .chosen(chosen)
            })
            .collect();
        let saving = self.work.is(&policy.action_type).then(|| "Saving…".into());
        pick_quiet(("decide", ix), decision(policy.decision), picks, saving)
    }

    fn row(&self, policy: &Policy, ix: usize, cx: &mut Context<Self>) -> TableRow {
        let about = Some(&policy.description).filter(|d| !d.is_empty() && **d != policy.label);
        let name = h_flex()
            .id(("action", ix))
            .min_w_0()
            .gap(theme::SM)
            .child(div().flex_none().text_size(theme::BODY).child(policy.label.clone()))
            .children(about.map(|about| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(palette(cx).dim)
                    .child(about.clone())
            }))
            .tooltip(tip(policy.action_type.clone()));
        TableRow::new([
            name.into_any_element(),
            risk(policy.risk, cx),
            self.decide(policy, ix, cx),
        ])
    }

    fn actions(&self, policies: &[Policy], cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 3] = [
            Col::flex("Action", 1.),
            Col::fixed("Risk", 90.),
            Col::fixed("Before it runs", 140.),
        ];
        let frames = WAYS.iter().enumerate().filter_map(|(ix, (one, title, hint))| {
            let all = of(*one, policies);
            if all.is_empty() {
                return None;
            }
            // Harmless ones that are fixed say nothing somebody could act on.
            let boring = |p: &Policy| !p.editable && *one == Way::Alone;
            let hidden = if self.all {
                0
            } else {
                all.iter().filter(|p| boring(p)).count()
            };
            let rows: Vec<TableRow> = all
                .iter()
                .filter(|p| hidden == 0 || !boring(p))
                .enumerate()
                .map(|(row, policy)| self.row(policy, ix * 1_000 + row, cx))
                .collect();
            let more = (hidden > 0).then(|| {
                let words = format!(
                    "Show {} that only read or check, and are fixed",
                    words::number(hidden as i64)
                );
                let show = cx.listener(|this, _, _, cx| {
                    this.all = true;
                    cx.notify();
                });
                more_rows("fixed-actions", words, show, cx)
            });
            Some(
                Frame::new(*title)
                    .count(all.len() as i64)
                    .hint(*hint)
                    .flush()
                    .child(Table::new(("policies", ix), COLS).rows(rows))
                    .children(more)
                    .into_any_element(),
            )
        });
        stack(frames.collect::<Vec<_>>()).into_any_element()
    }
}

/// When the first of the timed permissions ends: the list is asked for again then.
fn next_end(identities: &[Identity]) -> Option<Duration> {
    let ends = identities.iter().flat_map(|i| &i.grants).filter_map(|g| g.expires_at);
    let first = ends.filter(|end| *end > Utc::now()).min()?;
    // A second later, so that the server agrees that it has ended.
    (first - Utc::now())
        .to_std()
        .ok()
        .map(|left| left + Duration::from_secs(1))
}

impl Render for PoliciesView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let parts = tabs(
            "policy-parts",
            [("Actions", None), ("Identities", None::<i64>)],
            usize::from(self.who),
            move |ix, _, cx| {
                view.update(cx, |this, cx| {
                    this.who = ix == 1;
                    cx.notify();
                });
            },
            cx,
        );
        let page = Page::new("Policies").width(Width::Reading).tabs(parts);
        if self.who {
            return page.child(self.identities(cx));
        }
        let locked = only_for(Role::Admin, "Only admins change what may run.", cx);
        let list = region(&self.policies, Shape::Rows(10), cx, |policies, cx| {
            self.actions(policies, cx)
        });
        page.child(stack(locked.into_iter().chain([list])))
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;
    use sdi_client::models::PermissionGrant;

    use super::*;

    fn policy(label: &str, risk: RiskLevel, decision: PolicyDecision, editable: bool) -> Policy {
        Policy {
            label: label.into(),
            risk,
            decision,
            editable,
            ..Default::default()
        }
    }

    #[test]
    fn approval_and_required_both_wait_and_the_unknown_never_runs() {
        assert_eq!(way(PolicyDecision::Approval), Way::Asks);
        assert_eq!(way(PolicyDecision::Required), Way::Asks);
        assert_eq!(way(PolicyDecision::Unrecognized), Way::Never);
        assert_eq!(way(PolicyDecision::Unspecified), Way::Never);
    }

    #[test]
    fn only_a_risky_action_asks_before_it_runs_by_itself() {
        use PolicyDecision::{Approval, Auto, Required};
        let staging = policy("Deploy to staging", RiskLevel::High, Approval, true);
        assert!(loosens(&staging, Auto));
        assert!(!loosens(&staging, Required));
        assert!(!loosens(&policy("Tests", RiskLevel::Safe, Approval, true), Auto));
        assert!(!loosens(&policy("Build", RiskLevel::Medium, Auto, true), Auto));
    }

    #[test]
    fn what_can_be_changed_stands_first_then_the_riskiest() {
        use PolicyDecision::Auto;
        let all = [
            policy("Read", RiskLevel::Safe, Auto, false),
            policy("Test", RiskLevel::Safe, Auto, true),
            policy("Build", RiskLevel::Medium, Auto, true),
            policy("Sync", RiskLevel::High, PolicyDecision::Approval, true),
        ];
        let labels: Vec<_> = of(Way::Alone, &all).into_iter().map(|p| p.label).collect();
        assert_eq!(labels, ["Build", "Test", "Read"]);
    }

    #[test]
    fn the_list_is_asked_for_again_when_a_permission_ends() {
        let grant = |minutes: Option<i64>| PermissionGrant {
            permission: "cluster:write".into(),
            expires_at: minutes.map(|m| Utc::now() + TimeDelta::minutes(m)),
        };
        let identity = |grants| Identity {
            grants,
            ..Default::default()
        };
        assert_eq!(next_end(&[identity(vec![grant(None), grant(Some(-5))])]), None);
        let first = next_end(&[identity(vec![grant(Some(30))]), identity(vec![grant(Some(10))])]);
        let first = first.expect("one ends").as_secs();
        assert!((590..=601).contains(&first), "{first}");
    }
}
