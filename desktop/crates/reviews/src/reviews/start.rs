//! Starting a review: a project, then one of its open pull requests.

use gpui::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{Disableable as _, v_flex};
use sdi_client::models::{Project, PullRequestSummary, PullRequestsResponse};
use sdi_ui::parts::{
    Field, ListRow, Pick, Shape, Tone, button, choice, close_dialog, dialog_body, empty, note, primary, region,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Fetch, Query, Route, Work, Working, go, icons};

use crate::{looks, pulls};

pub struct Start {
    projects: Entity<Query<Vec<Project>>>,
    project: Option<SharedString>,
    pulls: Option<(Entity<Query<PullRequestsResponse>>, Subscription)>,
    /// Number of the chosen pull request.
    chosen: Option<i64>,
    error: Option<SharedString>,
    work: Work,
    _projects: Subscription,
}

impl Working for Start {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Start {
    pub fn new(project: Option<SharedString>, cx: &mut Context<Self>) -> Self {
        let projects = Query::new(
            Fetch::new("projects", |api| api.list_projects()).on([Family::Projects]),
            cx,
        );
        let seen = cx.observe(&projects, |_, _, cx| cx.notify());
        let mut this = Self {
            projects,
            project: None,
            pulls: None,
            chosen: None,
            error: None,
            work: Work::default(),
            _projects: seen,
        };
        if let Some(project) = project {
            this.look_into(project, cx);
        }
        this
    }

    fn look_into(&mut self, project: SharedString, cx: &mut Context<Self>) {
        let pulls = Query::new(pulls::fetch(&project, "open"), cx);
        let seen = cx.observe(&pulls, |_, _, cx| cx.notify());
        (self.project, self.pulls) = (Some(project), Some((pulls, seen)));
        (self.chosen, self.error) = (None, None);
        cx.notify();
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(project), Some(number)) = (self.project.clone(), self.chosen) else {
            return;
        };
        self.error = None;
        self.act_or(
            "start",
            move |api| api.start_review(&project, number),
            |_, review, window, cx| {
                close_dialog(window, cx);
                go(Route::review(review.id), cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }

    fn row(&self, pull: &PullRequestSummary, cx: &mut Context<Self>) -> ListRow {
        let number = pull.number;
        let mut row = ListRow::new(("pull", number as usize), pull.title.clone())
            .meta(format!("#{number}"))
            .meta(pull.author.clone())
            .detail(pull.head_ref.clone())
            .selected(self.chosen == Some(number))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.chosen = Some(number);
                cx.notify();
            }));
        for tag in looks::origin(pull) {
            row = row.trail(tag);
        }
        match (looks::pull_state(&pull.state), &pull.latest_review_id) {
            (Some(state), _) => row.trail(state),
            (None, Some(_)) => row.trail("Reviewed before"),
            _ => row,
        }
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some((pulls, _)) = &self.pulls else {
            return div()
                .text_color(palette(cx).dim)
                .child("Choose a project first.")
                .into_any_element();
        };
        let list = region(pulls, Shape::Rows(4), cx, |answer, cx| {
            if answer.pull_requests.is_empty() {
                let text = "Pull requests of this project appear here when they are opened on GitHub.";
                return empty(icons::pull_request(), "None is open", text, None, cx);
            }
            ListRow::list(
                answer
                    .pull_requests
                    .iter()
                    .map(|pull| self.row(pull, cx))
                    .collect::<Vec<_>>(),
            )
        });
        div()
            .id("pulls")
            .w_full()
            .max_h(dp(300.))
            .overflow_y_scroll()
            .child(list)
            .into_any_element()
    }
}

impl Render for Start {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let projects = self.projects.read(cx).value().cloned().unwrap_or_default();
        let name = |id: &SharedString| projects.iter().find(|p| *id == p.id).map(|p| p.name.clone());
        let current = self.project.as_ref().and_then(name);
        let picks = projects
            .iter()
            .map(|project| {
                let (this, id) = (cx.entity(), SharedString::from(project.id.clone()));
                let on = self.project.as_ref() == Some(&id);
                Pick::new(project.name.clone(), move |_, cx| {
                    this.update(cx, |this, cx| this.look_into(id.clone(), cx));
                })
                .chosen(on)
            })
            .collect();
        let chosen = current.unwrap_or_else(|| "Choose a project".into());
        let content = v_flex()
            .gap(theme::LG)
            .child(Field::new("Project", choice("project-of", chosen, picks, false)))
            .child(Field::new("Pull request", self.list(cx)))
            .children(self.error.clone().map(|error| note(Tone::Bad, error, None, cx)));
        dialog_body(
            content,
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("start-review", "Start the review")
                    .loading(self.work.is("start"))
                    .disabled(self.chosen.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}
