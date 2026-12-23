//! Reviews: those somebody has to decide first, then what is over.

mod start;

use std::collections::HashSet;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::h_flex;
use sdi_client::ListReviewsQuery;
use sdi_client::models::{Project, Review, ReviewStatus, Role};
use sdi_ui::parts::{
    Frame, ListRow, Off as _, Page, Pick, Status, Tone, cell, dropdown, empty, line, more_rows, open_dialog, primary,
    region_of,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Fetch, Query, Route, go_instead, icons, needs, words};

use crate::looks;

/// Asked for at once; the server gives the newest first.
const LIMIT: i64 = 200;
/// Finished ones that are shown at first.
const SHOWN: usize = 20;

/// The reviews of one project, or of all.
pub fn fetch(project: Option<&str>) -> Fetch<Vec<Review>> {
    let key = match project {
        Some(id) => format!("reviews/{id}"),
        None => "reviews".to_owned(),
    };
    let query = ListReviewsQuery {
        project_id: project.map(Into::into),
        limit: Some(LIMIT),
    };
    Fetch::new(key, move |api| api.list_reviews(&query)).on([Family::Reviews])
}

/// What somebody still has to look at, and what is over: published, or replaced because the pull
/// request got a newer review. The list has the newest first.
fn split(reviews: &[Review]) -> (Vec<&Review>, Vec<(&Review, bool)>) {
    let mut seen = HashSet::new();
    let (mut open, mut over) = (Vec::new(), Vec::new());
    for review in reviews {
        let newest = seen.insert((review.project_id.as_str(), review.pr_number));
        if newest && review.status != ReviewStatus::Published {
            open.push(review);
        } else {
            over.push((review, !newest && review.status != ReviewStatus::Published));
        }
    }
    (open, over)
}

/// What a review found, in a few words.
fn found(review: &Review) -> String {
    match (review.findings_total, review.findings_accepted) {
        _ if looks::is_running(review.status) || review.status == ReviewStatus::Failed => String::new(),
        (0, _) => "No findings".into(),
        (all, 0) => words::counted(all, "finding"),
        (all, accepted) => format!("{}, {accepted} accepted", words::counted(all, "finding")),
    }
}

pub struct ReviewsView {
    project: Option<SharedString>,
    reviews: Entity<Query<Vec<Review>>>,
    projects: Entity<Query<Vec<Project>>>,
    all: bool,
    _subscriptions: Vec<Subscription>,
}

impl ReviewsView {
    pub fn new(project: Option<SharedString>, cx: &mut Context<Self>) -> Self {
        let reviews = Query::new(fetch(project.as_deref()), cx);
        let projects = Query::new(
            Fetch::new("projects", |api| api.list_projects()).on([Family::Projects]),
            cx,
        );
        let subscriptions = vec![
            cx.observe(&reviews, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
        ];
        Self {
            project,
            reviews,
            projects,
            all: false,
            _subscriptions: subscriptions,
        }
    }

    fn row(&self, review: &Review, state: Status, cx: &App) -> ListRow {
        let title = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(line(review.pr_title.clone()))
            .child(
                div()
                    .flex_none()
                    .text_size(theme::CAPTION)
                    .text_color(palette(cx).dim)
                    .child(format!("#{}", review.pr_number)),
            );
        let mut row = ListRow::with(SharedString::from(format!("review-{}", review.id)), title)
            .trail(state)
            .trail(
                h_flex()
                    .w(dp(76.))
                    .justify_end()
                    .child(cell::ago(review.updated_at, cx)),
            )
            .to(Route::review(review.id.clone()));
        if self.project.is_none() {
            row = row.meta(review.project_name.clone());
        }
        row = row.meta(review.pr_author.clone());
        let found = found(review);
        if found.is_empty() { row } else { row.meta(found) }
    }

    /// Opens the choice of a pull request.
    fn start(&self, cx: &App) -> AnyElement {
        let project = self.project.clone();
        primary("start", "Review a pull request")
            .on_click(move |_, window, cx| {
                let view = cx.new(|cx| start::Start::new(project.clone(), cx));
                open_dialog("Review a pull request", dp(560.), view, window, cx);
            })
            .off(needs(Role::Member, cx))
    }

    fn filter(&self, cx: &App) -> Option<AnyElement> {
        let projects = self.projects.read(cx).value()?.clone();
        let label = |id: &str| projects.iter().find(|p| p.id == id).map(|p| p.name.clone());
        let current = self.project.as_deref().and_then(label);
        let to = |project: Option<SharedString>| {
            move |_: &mut Window, cx: &mut App| {
                let project = project.clone();
                go_instead(Route::Reviews { project }, cx);
            }
        };
        let mut picks = vec![Pick::new("All projects", to(None)).chosen(self.project.is_none())];
        picks.extend(projects.iter().map(|project| {
            let on = self.project.as_ref().is_some_and(|id| *id == project.id);
            Pick::new(project.name.clone(), to(Some(project.id.clone().into()))).chosen(on)
        }));
        Some(dropdown(
            "project",
            current.unwrap_or_else(|| "All projects".into()),
            picks,
        ))
    }

    fn lists(&self, reviews: &[Review], cx: &mut Context<Self>) -> AnyElement {
        let (open, over) = split(reviews);
        let mut frames = Vec::new();
        let waiting = Frame::new("Open").flush();
        frames.push(if open.is_empty() {
            let text = "Every review is published. A new one starts from a pull request.";
            waiting.child(empty(icons::ok(), "Nothing to decide", text, None, cx))
        } else {
            let rows = open.iter().map(|r| self.row(r, looks::review(r), cx));
            waiting.count(open.len()).child(ListRow::list(rows.collect::<Vec<_>>()))
        });
        if !over.is_empty() {
            let shown = if self.all { over.len() } else { SHOWN };
            let rows = over.iter().take(shown).map(|(review, replaced)| {
                let state = if *replaced {
                    Status::new("Replaced", Tone::Quiet).tip("The pull request has a newer review")
                } else {
                    looks::review(review)
                };
                self.row(review, state, cx)
            });
            let list = ListRow::list(rows.collect::<Vec<_>>());
            let rest = over.len().saturating_sub(shown);
            let more = (rest > 0).then(|| {
                let all = cx.listener(|this, _, _, cx| {
                    this.all = true;
                    cx.notify();
                });
                more_rows("more-reviews", format!("Show {rest} more"), all, cx)
            });
            frames.push(Frame::new("Finished").flush().child(list).children(more));
        }
        sdi_ui::parts::stack(frames.into_iter().map(IntoElement::into_any_element)).into_any_element()
    }
}

impl Render for ReviewsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let start = self.start(cx);
        let lists = region_of(
            &self.reviews,
            6,
            |cx| {
                let text = "SDI reads the change and says what it found. You decide what reaches GitHub.";
                empty(icons::reviews(), "No reviews yet", text, None, cx)
            },
            cx,
            |reviews, cx| self.lists(reviews, cx),
        );
        Page::new("Reviews").actions(self.filter(cx)).action(start).child(lists)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review(id: &str, number: i64, status: ReviewStatus) -> Review {
        Review {
            id: id.into(),
            project_id: "p1".into(),
            pr_number: number,
            status,
            ..Default::default()
        }
    }

    #[test]
    fn only_the_newest_review_of_a_pull_request_is_open() {
        let reviews = [
            review("newest", 7, ReviewStatus::Proposed),
            review("done", 8, ReviewStatus::Published),
            review("old", 7, ReviewStatus::Proposed),
            review("older", 7, ReviewStatus::Published),
            review("failed", 9, ReviewStatus::Failed),
        ];
        let (open, over) = split(&reviews);
        let open: Vec<&str> = open.iter().map(|r| r.id.as_str()).collect();
        let over: Vec<(&str, bool)> = over.iter().map(|(r, replaced)| (r.id.as_str(), *replaced)).collect();
        assert_eq!(open, ["newest", "failed"]);
        assert_eq!(over, [("done", false), ("old", true), ("older", false)]);
    }

    #[test]
    fn a_review_says_what_it_found_once_it_knows() {
        let mut one = review("r", 1, ReviewStatus::Proposed);
        assert_eq!(found(&one), "No findings");
        (one.findings_total, one.findings_accepted) = (3, 0);
        assert_eq!(found(&one), "3 findings");
        one.findings_accepted = 1;
        assert_eq!(found(&one), "3 findings, 1 accepted");
        one.status = ReviewStatus::Analyzing;
        assert_eq!(found(&one), "");
    }
}
