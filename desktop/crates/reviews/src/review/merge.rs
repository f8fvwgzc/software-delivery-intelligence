//! Whether the pull request can be merged now: what GitHub and SDI ask for, what stands in the way,
//! and the request itself.

use std::sync::Arc;
use std::time::Duration;

use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Window, div, relative,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{MergeReadiness, Review, Role};
use sdi_ui::parts::{
    Facts, Frame, Off as _, Shape, Status, Tone, cell, ghost, link, mono, open_dialog, primary, region,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Fetch, Query, Route, icons, needs, words};

use super::ask_merge;
use crate::looks;

/// How soon GitHub is asked again while it is working something out.
const AGAIN: Duration = Duration::from_secs(10);

pub struct MergeView {
    readiness: Entity<Query<MergeReadiness>>,
}

fn blocks(readiness: &MergeReadiness, code: &str) -> bool {
    readiness.blockers.iter().any(|blocker| blocker.code == code)
}

/// GitHub is not done: a check runs, or it does not know yet whether the branches fit.
fn is_moving(readiness: &MergeReadiness) -> bool {
    blocks(readiness, "mergeability_unknown") || blocks(readiness, "checks_pending")
}

/// One thing a merge depends on.
#[derive(Debug, Clone, PartialEq)]
struct Condition {
    name: &'static str,
    word: String,
    tone: Tone,
    busy: bool,
    /// What the server says about it, and what to do.
    says: Vec<String>,
    /// Checks by name.
    names: Vec<String>,
}

fn condition(name: &'static str, word: impl Into<String>, tone: Tone) -> Condition {
    Condition {
        name,
        word: word.into(),
        tone,
        busy: false,
        says: Vec::new(),
        names: Vec::new(),
    }
}

/// The names the server gave, and how many it left out.
fn names(names: &[String], total: i64) -> Vec<String> {
    let rest = total - names.len() as i64;
    let more = (rest > 0 && !names.is_empty()).then(|| format!("and {rest} more"));
    names.iter().cloned().chain(more).collect()
}

fn checks(r: &MergeReadiness) -> Condition {
    let of = format!("of {}", words::counted(r.checks_total, "check"));
    if r.checks_failed > 0 {
        let mut failed = condition("Checks", format!("{} {of} failed", r.checks_failed), Tone::Bad);
        if r.checks_pending > 0 {
            failed.word += &format!(", {} still running", r.checks_pending);
        }
        failed.names = names(&r.failed_checks, r.checks_failed);
        failed
    } else if r.checks_pending > 0 {
        let mut running = condition(
            "Checks",
            format!("{} {of} still running", r.checks_pending),
            Tone::Accent,
        );
        running.busy = true;
        running.names = names(&r.pending_checks, r.checks_pending);
        running
    } else if r.checks_total > 0 {
        condition(
            "Checks",
            format!("{} passed", words::counted(r.checks_total, "check")),
            Tone::Good,
        )
    } else {
        condition("Checks", "None on this commit", Tone::Quiet)
    }
}

fn approvals(r: &MergeReadiness) -> Condition {
    let name = "GitHub reviews";
    if r.changes_requested > 0 {
        let who = words::counted(r.changes_requested, "reviewer");
        condition(name, format!("{who} asked for changes"), Tone::Bad)
    } else if r.approvals > 0 {
        condition(name, words::counted(r.approvals, "approval"), Tone::Good)
    } else {
        condition(name, "No approval", Tone::Quiet)
    }
}

fn branch(r: &MergeReadiness) -> Condition {
    let mut branch = match r.mergeable.as_str() {
        "mergeable" => condition("Branch", format!("Fits onto {}", r.base_ref), Tone::Good),
        "conflicting" => condition("Branch", format!("Conflicts with {}", r.base_ref), Tone::Bad),
        _ => {
            let mut unknown = condition("Branch", "GitHub is still comparing", Tone::Accent);
            unknown.busy = true;
            unknown
        }
    };
    if r.behind_by > 0 {
        branch.word += &format!(", {} behind", words::counted(r.behind_by, "commit"));
    }
    branch
}

fn own_review(r: &MergeReadiness) -> Condition {
    let name = "SDI review";
    if r.undecided_blocking_findings > 0 {
        let count = words::counted(r.undecided_blocking_findings, "serious finding");
        return condition(name, format!("{count} to decide"), Tone::Warn);
    }
    if blocks(r, "review_outdated") {
        return condition(name, "Read an older commit", Tone::Warn);
    }
    match r.review_status.as_deref() {
        Some("proposed" | "published") => condition(name, "Nothing serious is open", Tone::Good),
        Some("context" | "analyzing") => {
            let mut running = condition(name, "Under way", Tone::Accent);
            running.busy = true;
            running
        }
        Some("failed") => condition(name, "Failed", Tone::Bad),
        _ => condition(name, "None of the newest commit", Tone::Quiet),
    }
}

/// Everything the merge depends on, each with the server's blockers that are about it. A blocker this
/// app does not know stands by itself.
fn conditions(r: &MergeReadiness) -> Vec<Condition> {
    let state = match r.state.as_str() {
        "merged" => condition("Pull request", "Merged", Tone::Good),
        "closed" => condition("Pull request", "Closed", Tone::Quiet),
        "draft" => condition("Pull request", "Draft", Tone::Warn),
        _ => condition("Pull request", "Open", Tone::Good),
    };
    let mut all = vec![state, checks(r), approvals(r), branch(r), own_review(r)];
    for blocker in &r.blockers {
        let about = match blocker.code.as_str() {
            "not_open" | "draft" => 0,
            "checks_failing" | "checks_pending" => 1,
            "changes_requested" => 2,
            "conflicts" | "mergeability_unknown" | "blocked_by_github" => 3,
            "no_review" | "review_outdated" | "review_running" | "findings_undecided" => 4,
            // The way to it is on the page.
            "merge_in_progress" if r.merge_execution_id.is_some() => continue,
            _ => {
                all.push(condition("Also", "In the way", Tone::Warn));
                all.len() - 1
            }
        };
        let about = &mut all[about];
        // What blocks is never green.
        if matches!(about.tone, Tone::Good | Tone::Quiet) && blocker.code != "not_open" {
            about.tone = Tone::Warn;
        }
        about.says.push(blocker.message.replace('`', ""));
    }
    if r.base_protected {
        let words = format!("{} is protected: GitHub checks its rules at the merge.", r.base_ref);
        all[3].says.push(words);
    }
    for condition in &mut all {
        // A message that has the name says it already.
        let says = &condition.says;
        condition
            .names
            .retain(|name| !says.iter().any(|words| words.contains(name.as_str())));
    }
    all
}

/// Nothing is left to merge.
fn is_over(r: &MergeReadiness) -> bool {
    blocks(r, "not_open") || matches!(r.state.as_str(), "merged" | "closed")
}

impl MergeView {
    pub fn new(review: &Review, cx: &mut Context<Self>) -> Self {
        let (project, number) = (review.project_id.clone(), review.pr_number);
        let key = format!("project/{project}/pull/{number}/merge");
        let scope = SharedString::from(project.clone());
        let fetch = Fetch::new(key, move |api| api.merge_readiness(&project, number))
            .on([Family::MergeReadiness])
            .about(scope)
            .every(|readiness| is_moving(readiness).then_some(AGAIN));
        let readiness = Query::new(fetch, cx);
        cx.observe(&readiness, |_, _, cx| cx.notify()).detach();
        Self { readiness }
    }

    /// The button of the page's bar while this view is open.
    pub fn action(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let readiness = self.readiness.read(cx).value().cloned()?;
        if is_over(&readiness) || readiness.merge_execution_id.is_some() {
            return None;
        }
        let why = needs(Role::Approver, cx).or_else(|| {
            let first = readiness.blockers.first().map(|b| b.message.replace('`', ""));
            let first = first.unwrap_or_else(|| "It cannot be merged yet".into());
            (!readiness.can_merge).then(|| first.into())
        });
        let query = self.readiness.clone();
        let merge = primary("merge", "Merge").on_click(move |_, window, cx| {
            let view = cx.new(|_| ask_merge::AskMerge::new(readiness.clone(), query.clone()));
            let title = format!("Merge #{} into {}?", readiness.pr_number, readiness.base_ref);
            open_dialog(title, dp(440.), view, window, cx);
        });
        Some(merge.off(why))
    }

    fn content(&self, readiness: &Arc<MergeReadiness>, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let facts = conditions(readiness)
            .into_iter()
            .fold(Facts::new(), |facts, condition| {
                let names = (!condition.names.is_empty()).then(|| mono(condition.names.join(", "), cx));
                let says = condition.says.into_iter().map(|words| {
                    div()
                        .max_w(theme::READING_WIDTH)
                        .text_size(theme::CAPTION)
                        .line_height(relative(1.5))
                        .text_color(p.dim)
                        .child(words)
                });
                let value = v_flex()
                    .min_w_0()
                    .gap(dp(2.))
                    .child(
                        h_flex()
                            .min_h(dp(18.))
                            .child(Status::new(condition.word, condition.tone).busy(condition.busy)),
                    )
                    .children(names)
                    .children(says);
                facts.fact(condition.name, value)
            });
        let from = h_flex()
            .gap(theme::SM)
            .child(mono(readiness.head_ref.clone(), cx))
            .child(icons::arrow_right().size(theme::ICON_INLINE).text_color(p.dim))
            .child(mono(readiness.base_ref.clone(), cx))
            .child(mono(words::sha(&readiness.head_sha), cx).text_color(p.dim));
        let loading = self.readiness.read(cx).is_loading();
        let query = self.readiness.clone();
        let again = ghost("again", "Check again")
            .loading(loading)
            .on_click(move |_, _, cx| query.update(cx, |query, cx| query.refetch(cx)));
        let foot = h_flex()
            .w_full()
            .justify_between()
            .child(
                h_flex()
                    .gap(theme::XS)
                    .child("Read from GitHub")
                    .child(cell::ago(readiness.checked_at, cx))
                    .children(is_moving(readiness).then_some("and again every 10 seconds")),
            )
            .child(again);
        let (title, hint) = if is_over(readiness) {
            (looks::pull_state(&readiness.state).unwrap_or("Closed"), "")
        } else if readiness.merge_execution_id.is_some() {
            ("The merge is under way", "It merges once its run is approved")
        } else if readiness.can_merge {
            ("Ready to merge", "Nothing stands in the way")
        } else {
            ("Not ready to merge", "")
        };
        let run = readiness.merge_execution_id.clone();
        Frame::new(title)
            .hint(hint)
            .actions(run.map(|run| link(Route::execution(run), "Open its run", cx)))
            .child(from)
            .child(div().pb(theme::SM).child(facts))
            .foot(foot)
            .into_any_element()
    }
}

impl Render for MergeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        region(&self.readiness, Shape::Text(6), cx, |readiness, cx| {
            self.content(readiness, cx)
        })
    }
}

#[cfg(test)]
mod tests {
    use sdi_client::models::MergeBlocker;

    use super::*;

    fn ready() -> MergeReadiness {
        MergeReadiness {
            state: "open".into(),
            mergeable: "mergeable".into(),
            base_ref: "main".into(),
            checks_total: 12,
            checks_passed: 12,
            approvals: 1,
            review_status: Some("published".into()),
            can_merge: true,
            ..Default::default()
        }
    }

    fn blocker(code: &str) -> MergeBlocker {
        MergeBlocker {
            code: code.into(),
            message: format!("About `{code}`"),
        }
    }

    #[test]
    fn everything_is_green_when_nothing_blocks() {
        let all = conditions(&ready());
        assert_eq!(all.len(), 5);
        assert!(all.iter().all(|c| c.tone == Tone::Good && c.says.is_empty()), "{all:?}");
    }

    #[test]
    fn a_blocker_stands_where_it_belongs_and_is_never_green() {
        let readiness = MergeReadiness {
            checks_failed: 2,
            failed_checks: vec!["failing".into(), "unit".into()],
            blockers: [
                "checks_failing",
                "blocked_by_github",
                "findings_undecided",
                "moon_phase",
            ]
            .map(blocker)
            .into(),
            ..ready()
        };
        let all = conditions(&readiness);
        assert_eq!(
            (all[1].tone, all[1].names.as_slice()),
            (Tone::Bad, ["unit".to_owned()].as_slice())
        );
        assert_eq!((all[3].tone, all[4].tone), (Tone::Warn, Tone::Warn));
        assert_eq!(all[3].says, ["About blocked_by_github"]);
        assert_eq!((all[5].name, all[5].says.len()), ("Also", 1));
    }

    #[test]
    fn github_is_asked_again_only_while_it_works() {
        let with = |code| MergeReadiness {
            blockers: vec![blocker(code)],
            ..ready()
        };
        assert!(is_moving(&with("checks_pending")) && is_moving(&with("mergeability_unknown")));
        assert!(!is_moving(&with("checks_failing")) && !is_moving(&ready()));
        assert!(is_over(&with("not_open")) && !is_over(&ready()));
    }

    #[test]
    fn names_say_how_many_are_left_out() {
        let two = ["a".to_owned(), "b".to_owned()];
        assert_eq!(names(&two, 2), ["a", "b"]);
        assert_eq!(names(&two, 5), ["a", "b", "and 3 more"]);
        assert!(names(&[], 5).is_empty());
    }
}
