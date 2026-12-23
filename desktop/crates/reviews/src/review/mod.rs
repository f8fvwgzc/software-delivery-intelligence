//! One review: a person decides finding by finding, publishes what was accepted, and asks for the
//! merge. Three views of one pull request: the findings, the text about the change, the merge.

mod ask_merge;
mod code;
mod finding;
mod findings;
mod fixes;
mod merge;
mod note;
mod order;
mod publish;
mod steps;
mod summary;

use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, IntoElement, Render, ScrollHandle, SharedString,
    Subscription, Window, div,
};
use sdi_client::models::{PullRequest, Review, ReviewStatus, Role};
use sdi_ui::parts::{
    Off as _, Page, PatchView, Person, Shape, Tone, button, cell, link, mono, note, open_dialog, open_url, primary,
    region, tabs,
};
use sdi_ui::theme::dp;
use sdi_ui::{Family, Fetch, ProjectTab, Query, Route, Work, Working, go, needs, toast, words};

use crate::looks;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Findings,
    Summary,
    Merge,
}

const TABS: [Tab; 3] = [Tab::Findings, Tab::Summary, Tab::Merge];

pub struct ReviewView {
    review: Entity<Query<Review>>,
    /// The change itself, read once: a commit does not change.
    pull: Option<Entity<Query<PullRequest>>>,
    tab: Tab,
    /// There while its tab is open: every answer to it is read from GitHub.
    merge: Option<(Entity<merge::MergeView>, Subscription)>,
    /// The id of the finding at the right.
    chosen: Option<SharedString>,
    /// The code of the chosen finding, and the patch it was made of.
    code: Option<(String, Option<Entity<PatchView>>)>,
    /// Why the model did not draft a fix, under the finding it was asked for.
    refused: Option<(SharedString, SharedString)>,
    /// Lines of the list that are drawn.
    limit: usize,
    focus: FocusHandle,
    list_scroll: ScrollHandle,
    detail_scroll: ScrollHandle,
    work: Work,
    subscriptions: Vec<Subscription>,
}

impl Working for ReviewView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl ReviewView {
    pub fn new(id: SharedString, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let fetch = Fetch::new(format!("review/{id}"), move |api| api.get_review(&id)).on([Family::Reviews]);
        let review = Query::new(fetch, cx);
        let subscriptions = vec![cx.observe(&review, |this, _, cx| this.arrived(cx))];
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut this = Self {
            review,
            pull: None,
            tab: Tab::Findings,
            merge: None,
            chosen: None,
            code: None,
            refused: None,
            limit: findings::SHOWN,
            focus,
            list_scroll: ScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            work: Work::default(),
            subscriptions,
        };
        this.arrived(cx);
        this
    }

    fn value(&self, cx: &App) -> Option<Arc<Review>> {
        self.review.read(cx).value().cloned()
    }

    /// The pull request, when its head is still the commit the review read: only then do the lines fit.
    fn change(&self, review: &Review, cx: &App) -> Option<Arc<PullRequest>> {
        let pull = self.pull.as_ref()?.read(cx).value().cloned()?;
        (pull.summary.head_sha == review.head_sha).then_some(pull)
    }

    /// An answer is there: the change is asked for once, and something is always chosen.
    fn arrived(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(review) = self.value(cx) else { return };
        if self.pull.is_none() && !looks::is_running(review.status) {
            let (project, number) = (review.project_id.clone(), review.pr_number);
            let key = format!("project/{project}/pull/{number}");
            let pull = Query::new(Fetch::new(key, move |api| api.get_pull_request(&project, number)), cx);
            self.subscriptions.push(cx.observe(&pull, |this, _, cx| {
                this.compose(cx);
                cx.notify();
            }));
            self.pull = Some(pull);
        }
        let known = |id: &SharedString| review.findings.iter().any(|f| f.id == id.as_ref());
        if !self.chosen.as_ref().is_some_and(known) {
            let first = order::next_open(&review.findings, None);
            self.chosen = first
                .or_else(|| order::neighbour(&review.findings, None, 0))
                .map(Into::into);
        }
        self.compose(cx);
    }

    fn show(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        if tab == Tab::Findings {
            window.focus(&self.focus, cx);
        }
        self.merge = match (tab, self.value(cx)) {
            (Tab::Merge, Some(review)) => {
                let merge = cx.new(|cx| merge::MergeView::new(&review, cx));
                let seen = cx.observe(&merge, |_, _, cx| cx.notify());
                Some((merge, seen))
            }
            _ => None,
        };
        cx.notify();
    }

    /// Reviews the pull request as it is now: after new commits, or after a failure.
    fn review_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(review) = self.value(cx) else { return };
        let (project, number) = (review.project_id.clone(), review.pr_number);
        self.act(
            "again",
            move |api| api.start_review(&project, number),
            |this, review, window, cx| {
                toast::ok(format!("The review of #{} started", review.pr_number), window, cx);
                if this.value(cx).is_some_and(|old| old.id == review.id) {
                    this.review.update(cx, |query, cx| query.put(review, cx));
                } else {
                    go(Route::review(review.id), cx);
                }
            },
            window,
            cx,
        );
    }

    fn facts(&self, review: &Review, cx: &App) -> Vec<AnyElement> {
        let project = Route::project(review.project_id.clone(), ProjectTab::PullRequests);
        let mut facts = vec![
            link(project, review.project_name.clone(), cx),
            Person::new(review.pr_author.clone()).into_any_element(),
            mono(words::sha(&review.head_sha), cx).into_any_element(),
            cell::ago(review.updated_at, cx),
        ];
        let pull = self.pull.as_ref().and_then(|pull| pull.read(cx).value().cloned());
        if let Some(pull) = pull.filter(|pull| !pull.summary.html_url.is_empty()) {
            facts.push(open_url(pull.summary.html_url.clone(), "Pull request", cx));
        }
        if let Some(url) = &review.published_url {
            facts.push(open_url(url.clone(), "Published review", cx));
        }
        if let Some(run) = &review.fix_execution_id {
            facts.push(link(Route::execution(run.clone()), "Fix run", cx));
        }
        if let Some(run) = &review.merge_execution_id {
            facts.push(link(Route::execution(run.clone()), "Merge run", cx));
        }
        facts
    }

    /// What somebody has to know before they trust what is on the page.
    fn notes(&self, review: &Review, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut notes = Vec::new();
        if let Some(error) = self.review.read(cx).error() {
            let words = format!("This is the last answer; refreshing failed: {error}");
            notes.push(note(Tone::Warn, words, None, cx));
        }
        if review.status == ReviewStatus::Failed {
            let why = review
                .error
                .clone()
                .unwrap_or_else(|| "The server gave no reason.".into());
            notes.push(note(Tone::Bad, format!("The review stopped: {why}"), None, cx));
        }
        let publish = review.steps.iter().find(|s| s.key == "publish" && s.status == "failed");
        if let Some(step) = publish.filter(|_| review.status == ReviewStatus::Proposed) {
            let words = format!("The last try to publish failed: {}", step.detail);
            notes.push(note(Tone::Bad, words, None, cx));
        }
        let pull = self.pull.as_ref().and_then(|pull| pull.read(cx).value().cloned());
        let newer = pull.filter(|pull| {
            looks::can_review(&pull.summary.state)
                && !pull.summary.head_sha.is_empty()
                && pull.summary.head_sha != review.head_sha
        });
        if let Some(pull) = newer {
            let later = pull.summary.latest_review_id.clone().filter(|id| *id != review.id);
            let action = match later {
                Some(id) => button("newer", "Open the newer review")
                    .on_click(move |_, _, cx| go(Route::review(id.clone()), cx))
                    .into_any_element(),
                None => self.again("Review them", cx),
            };
            let words = "The pull request has newer commits than this review read.";
            notes.push(note(Tone::Warn, words, Some(action), cx));
        }
        notes
    }

    fn again(&self, label: &'static str, cx: &mut Context<Self>) -> AnyElement {
        button("again", label)
            .loading(self.work.is("again"))
            .on_click(cx.listener(|this, _, window, cx| this.review_again(window, cx)))
            .off(needs(Role::Member, cx))
    }

    /// What can be done on GitHub from here. Each asks first and says what it will do.
    fn actions(&self, review: &Arc<Review>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if let Some((merge, _)) = &self.merge {
            return merge.update(cx, |merge, cx| merge.action(cx)).into_iter().collect();
        }
        let mut actions = Vec::new();
        if review.status == ReviewStatus::Failed {
            actions.push(self.again("Review again", cx));
        }
        if review.fixes_ready > 0 {
            let pull = self.pull.as_ref().and_then(|pull| pull.read(cx).value().cloned());
            let why = needs(Role::Approver, cx).or_else(|| {
                let fork = pull.as_ref().is_some_and(|pull| pull.summary.is_fork);
                let words = "The branch is in a fork, which SDI cannot commit to. Publish the review and the author \
                             can apply the suggestions.";
                fork.then(|| words.into())
            });
            let branch = pull.map(|pull| pull.summary.head_ref.clone()).unwrap_or_default();
            let (review, query) = (review.clone(), self.review.clone());
            let count = words::counted(review.fixes_ready, "fix");
            let apply = button("fixes", format!("Apply {count}")).on_click(move |_, window, cx| {
                let view = cx.new(|_| fixes::Apply::new(review.clone(), query.clone(), branch.clone()));
                let title = format!("Apply {count} to #{}?", review.pr_number);
                open_dialog(title, dp(460.), view, window, cx);
            });
            actions.push(apply.off(why));
        }
        if review.status == ReviewStatus::Proposed {
            // Black once nothing is left to decide: until then accepting is what the page is for.
            let ready = !review.findings.iter().any(looks::is_open);
            let (review, query) = (review.clone(), self.review.clone());
            let publish = if ready {
                primary("publish", "Publish")
            } else {
                button("publish", "Publish")
            };
            let publish = publish.on_click(move |_, window, cx| {
                let view = cx.new(|_| publish::Publish::new(review.clone(), query.clone()));
                let title = format!("Publish to #{} on GitHub?", review.pr_number);
                open_dialog(title, dp(520.), view, window, cx);
            });
            actions.push(publish.off(needs(Role::Approver, cx)));
        }
        actions
    }
}

impl Render for ReviewView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(review) = self.value(cx) else {
            let nothing = |_: &Arc<Review>, _: &mut Context<Self>| div().into_any_element();
            return Page::new("Review").child(region(&self.review, Shape::Text(6), cx, nothing));
        };
        let page = Page::new(format!("#{}", review.pr_number))
            .heading(review.pr_title.clone())
            .lead(looks::review(&review))
            .facts(self.facts(&review, cx))
            .actions(self.actions(&review, cx))
            .children(self.notes(&review, cx));
        if looks::is_running(review.status) || review.status == ReviewStatus::Failed {
            return page.child(steps::frame(&review, cx));
        }
        let at = TABS.iter().position(|tab| *tab == self.tab).unwrap_or(0);
        let labels = [
            ("Findings", Some(review.findings.len() as i64)),
            ("Summary", None),
            ("Merge", None),
        ];
        let pick = cx.listener(|this, ix: &usize, window, cx| this.show(TABS[*ix], window, cx));
        let page = page.tabs(tabs(
            "views",
            labels,
            at,
            move |ix, window, cx| pick(&ix, window, cx),
            cx,
        ));
        match (self.tab, &self.merge) {
            (Tab::Findings, _) if review.findings.is_empty() => page.child(findings::none(cx)),
            (Tab::Findings, _) => page.fill().child(self.findings(&review, window, cx)),
            (Tab::Merge, Some((merge, _))) => page.child(merge.clone()),
            _ => page.child(summary::view(&review, window, cx)),
        }
    }
}
