//! The pull requests of a project, each with how far its review is, and what SDI does by itself.

mod automation;

use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::h_flex;
use sdi_client::ListPullRequestsQuery;
use sdi_client::models::{Project, PullRequestSummary, PullRequestsResponse, Review, Role, Settings};
use sdi_ui::parts::{
    Frame, ListRow, Off as _, Page, Shape, Status, Tag, Tone, button, cell, empty, icon_button, line, more_rows, note,
    open_sheet, open_url, region, segmented,
};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Family, Fetch, Query, Route, Work, Working, go, icons, needs, words};

use crate::{looks, reviews};

/// Asked for at once, the last changed first.
const LIMIT: i64 = 100;
/// Shown at first.
const SHOWN: usize = 25;

/// Words of the API with their names.
const STATES: [(&str, &str); 3] = [("open", "Open"), ("closed", "Closed"), ("all", "All")];

fn query(state: &str, refresh: bool) -> ListPullRequestsQuery {
    ListPullRequestsQuery {
        state: Some(state.into()),
        refresh: refresh.then_some(true),
        limit: Some(LIMIT),
    }
}

/// Pull requests of a project in one of the [`STATES`].
pub fn fetch(project: &str, state: &str) -> Fetch<PullRequestsResponse> {
    let (id, query) = (project.to_owned(), query(state, false));
    Fetch::new(format!("project/{project}/pulls/{state}"), move |api| {
        api.list_pull_requests(&id, &query)
    })
    .on([Family::PullRequests])
}

/// No event says that the watcher looked: its last time is asked for as often as it usually looks.
fn settings() -> Fetch<Settings> {
    Fetch::new("settings", |api| api.get_settings()).every(|_| Some(Duration::from_secs(60)))
}

/// How far the review of a pull request is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Reviewed<'a> {
    Never,
    /// It exists, and nothing more is known of it.
    Somehow(&'a str),
    /// Of the newest commit.
    Now(&'a Review),
    /// Of a commit before the newest.
    Before(&'a Review),
}

fn reviewed<'a>(pull: &'a PullRequestSummary, reviews: &'a [Review]) -> Reviewed<'a> {
    let Some(id) = pull.latest_review_id.as_deref() else {
        return Reviewed::Never;
    };
    match reviews.iter().find(|review| review.id == id) {
        Some(review) if review.head_sha == pull.head_sha => Reviewed::Now(review),
        Some(review) => Reviewed::Before(review),
        None => Reviewed::Somehow(id),
    }
}

/// The server looks through all projects and tells the first trouble, led by the name of its project. The
/// Automation sheet and the settings show any; the page of a project only its own.
fn is_of_another(error: &str, project: &str, projects: &[Project]) -> bool {
    projects
        .iter()
        .find(|p| {
            error
                .strip_prefix(p.name.as_str())
                .is_some_and(|rest| rest.starts_with(": "))
        })
        .is_some_and(|p| p.id != project)
}

pub struct PullsView {
    project: SharedString,
    state: usize,
    pulls: Entity<Query<PullRequestsResponse>>,
    reviews: Entity<Query<Vec<Review>>>,
    settings: Entity<Query<Settings>>,
    projects: Entity<Query<Vec<Project>>>,
    all: bool,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for PullsView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl PullsView {
    pub fn new(project: SharedString, cx: &mut Context<Self>) -> Self {
        let pulls = Query::new(fetch(&project, STATES[0].0), cx);
        let reviews = Query::new(reviews::fetch(Some(&project)), cx);
        let settings = Query::new(settings(), cx);
        let projects = Query::new(
            Fetch::new("projects", |api| api.list_projects()).on([Family::Projects]),
            cx,
        );
        let subscriptions = vec![
            cx.observe(&projects, |_, _, cx| cx.notify()),
            cx.observe(&pulls, |_, _, cx| cx.notify()),
            cx.observe(&reviews, |_, _, cx| cx.notify()),
            cx.observe(&settings, |_, _, cx| cx.notify()),
        ];
        Self {
            project,
            state: 0,
            pulls,
            reviews,
            settings,
            projects,
            all: false,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Lets the server read GitHub again, instead of answering with what it knows.
    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (id, state) = (self.project.clone(), self.state);
        let query = query(STATES[state].0, true);
        self.act(
            "refresh",
            move |api| api.list_pull_requests(&id, &query),
            move |this, answer, _, cx| {
                // Another list may be open by now.
                if this.state == state {
                    this.pulls.update(cx, |pulls, cx| pulls.put(answer, cx));
                }
            },
            window,
            cx,
        );
    }

    fn start(&mut self, number: i64, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.project.clone();
        self.act(
            format!("review-{number}"),
            move |api| api.start_review(&id, number),
            |_, review, _, cx| go(Route::review(review.id), cx),
            window,
            cx,
        );
    }

    fn row(&self, pull: &PullRequestSummary, reviews: &[Review], cx: &mut Context<Self>) -> ListRow {
        let number = pull.number;
        let state = looks::pull_state(&pull.state).map(Tag::new);
        let title = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(line(pull.title.clone()))
            .children(state)
            .children(looks::origin(pull));
        let branches = format!("{} → {}", pull.head_ref, pull.base_ref);
        let mut row = ListRow::with(("pull", number as usize), title)
            .meta(open_url(pull.html_url.clone(), format!("#{number}"), cx))
            .meta(pull.author.clone())
            .detail(branches)
            .meta(format!("+{} −{}", pull.additions, pull.deletions))
            .meta(cell::maybe_ago(pull.updated_at, cx));
        let reviewed = reviewed(pull, reviews);
        let (state, verb) = match reviewed {
            Reviewed::Never => (None, Some("Review")),
            Reviewed::Somehow(_) => (Some(Status::new("Reviewed", Tone::Quiet)), None),
            Reviewed::Now(review) => (Some(looks::review(review)), None),
            Reviewed::Before(_) => {
                let state = Status::new("New commits", Tone::Warn).tip("Its review read an older commit");
                (Some(state), Some("Review again"))
            }
        };
        if let Some(state) = state {
            row = row.trail(state);
        }
        if let Some(verb) = verb.filter(|_| looks::can_review(&pull.state)) {
            let key = format!("review-{number}");
            let start = button(SharedString::from(key.clone()), verb)
                .loading(self.work.is(&key))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.start(number, window, cx);
                }))
                .off(needs(Role::Member, cx));
            row = row.trail(start);
        }
        match reviewed {
            Reviewed::Never => row,
            Reviewed::Somehow(id) => row.to(Route::review(id.to_owned())),
            Reviewed::Now(review) | Reviewed::Before(review) => row.to(Route::review(review.id.clone())),
        }
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let reviews = self.reviews.read(cx).value().cloned().unwrap_or_default();
        region(&self.pulls, Shape::Rows(6), cx, |answer, cx| {
            let pulls = &answer.pull_requests;
            if pulls.is_empty() {
                let (title, text) = match self.state {
                    0 => (
                        "Nothing is open",
                        "Pull requests appear here when they are opened on GitHub.",
                    ),
                    1 => ("None was closed", "Merged and closed pull requests are listed here."),
                    _ => (
                        "No pull requests yet",
                        "They appear here when they are opened on GitHub.",
                    ),
                };
                return empty(icons::pull_request(), title, text, None, cx);
            }
            let shown = if self.all { pulls.len() } else { SHOWN };
            let rows: Vec<ListRow> = pulls
                .iter()
                .take(shown)
                .map(|pull| self.row(pull, &reviews, cx))
                .collect();
            let rest = pulls.len().saturating_sub(shown);
            let more = (rest > 0).then(|| {
                let all = cx.listener(|this, _, _, cx| {
                    this.all = true;
                    cx.notify();
                });
                more_rows("more-pulls", format!("Show {rest} more"), all, cx)
            });
            div()
                .w_full()
                .child(ListRow::list(rows))
                .children(more)
                .into_any_element()
        })
    }

    /// Why nobody looked for new pull requests, when somebody should have.
    fn trouble(&self, cx: &App) -> Option<AnyElement> {
        let settings = self.settings.read(cx).value()?;
        let error = settings.intelligence.pr_watch_last_error.clone()?;
        let projects = self.projects.read(cx).value()?;
        if is_of_another(&error, &self.project, projects) {
            return None;
        }
        let words = format!("The last look for new pull requests failed: {error}");
        Some(note(Tone::Warn, words, None, cx))
    }
}

impl Render for PullsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = self.list(cx);
        let answer = self.pulls.read(cx).value().cloned();
        let read = answer.as_ref().and_then(|a| a.synced_at).map(words::ago);
        let count = answer.map_or(0, |a| a.pull_requests.len());
        let hint = self
            .settings
            .read(cx)
            .value()
            .filter(|_| self.state == 0)
            .map(|settings| {
                if settings.intelligence.auto_review {
                    "SDI reviews new ones when they come"
                } else {
                    "A review starts when somebody asks"
                }
            });
        let pick = cx.listener(|this, ix: &usize, _, cx| {
            (this.state, this.all) = (*ix, false);
            let fetch = fetch(&this.project, STATES[*ix].0);
            this.pulls.update(cx, |pulls, cx| pulls.ask(fetch, cx));
            cx.notify();
        });
        let labels = STATES.map(|(_, label)| label);
        let states = segmented("states", labels, self.state, move |ix, window, cx| {
            pick(&ix, window, cx)
        });
        let settings = self.settings.clone();
        let automation = button("automation", "Automation").on_click(move |_, window, cx| {
            let view = cx.new(|cx| automation::Automation::new(settings.clone(), cx));
            open_sheet("Automation", dp(420.), view, window, cx);
        });
        let refresh = icon_button("refresh", icons::refresh(), "Read them from GitHub again")
            .loading(self.work.is("refresh"))
            .on_click(cx.listener(|this, _, window, cx| this.refresh(window, cx)));
        let mut frame = Frame::new(STATES[self.state].1)
            .count(count)
            .action(states)
            .flush()
            .child(list);
        if let Some(hint) = hint {
            frame = frame.hint(hint);
        }
        let mut page = Page::new("Pull requests").children(self.trouble(cx));
        if let Some(read) = read {
            page = page.subtitle(format!("Read from GitHub {read}"));
        }
        page.action(refresh).action(automation).child(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_tells_the_trouble_of_its_own_project() {
        let project = |id: &str, name: &str| Project {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        };
        let projects = [project("p1", "web"), project("p2", "web-api")];
        assert!(is_of_another("web-api: gone (and 1 more)", "p1", &projects));
        assert!(!is_of_another("web: gone", "p1", &projects));
        assert!(!is_of_another("GitHub answered 502", "p1", &projects));
    }

    #[test]
    fn a_review_of_an_older_commit_does_not_count_as_one_of_this() {
        let review = |id: &str, sha: &str| Review {
            id: id.into(),
            head_sha: sha.into(),
            ..Default::default()
        };
        let reviews = [review("r1", "new"), review("r2", "old")];
        let pull = |id: Option<&str>| PullRequestSummary {
            head_sha: "new".into(),
            latest_review_id: id.map(Into::into),
            ..Default::default()
        };
        assert_eq!(reviewed(&pull(None), &reviews), Reviewed::Never);
        assert_eq!(reviewed(&pull(Some("r1")), &reviews), Reviewed::Now(&reviews[0]));
        assert_eq!(reviewed(&pull(Some("r2")), &reviews), Reviewed::Before(&reviews[1]));
        assert_eq!(reviewed(&pull(Some("r9")), &reviews), Reviewed::Somehow("r9"));
    }
}
