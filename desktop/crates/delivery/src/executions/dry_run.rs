//! Writes a plan by hand and creates an execution from it: a rehearsal that touches nothing, or the
//! same steps with Docker or GitHub.

use gpui::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::InputState;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Adapter, CreateExecutionRequest, Project};
use sdi_ui::parts::{
    Field, Off as _, Pick, Tone, button, choice, close_dialog, dialog_body, form, ghost, icon_button, note, primary,
    text_input,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Query, Route, Work, Working, go, icons, needs};

use super::plan::{self, ACTIONS, Draft, TEMPLATE};
use crate::{proposals, states};

const RUNTIMES: [Adapter; 3] = [Adapter::Simulated, Adapter::Docker, Adapter::Github];
const TITLE: &str = "Dry run: build and run the container";

/// A step of the plan, with the field its title is written in.
struct Row {
    title: Entity<InputState>,
    action: &'static str,
    after: Vec<usize>,
}

pub struct DryRun {
    /// Asked for from the page of a project: there is nothing to choose.
    fixed: bool,
    project: Option<SharedString>,
    projects: Entity<Query<Vec<Project>>>,
    title: Entity<InputState>,
    runtime: Adapter,
    rows: Vec<Row>,
    tried: bool,
    error: Option<SharedString>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for DryRun {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

fn row(title: &str, action: &'static str, after: Vec<usize>, window: &mut Window, cx: &mut Context<DryRun>) -> Row {
    let title = title.to_owned();
    let title = cx.new(|cx| {
        InputState::new(window, cx)
            .default_value(title)
            .placeholder("What the step does")
    });
    Row { title, action, after }
}

fn template(window: &mut Window, cx: &mut Context<DryRun>) -> Vec<Row> {
    TEMPLATE
        .iter()
        .map(|(title, action, after)| row(title, action, after.to_vec(), window, cx))
        .collect()
}

/// The steps by their numbers: `1`, `2, 4`, or that there is none.
fn after_words(after: &[usize]) -> String {
    if after.is_empty() {
        return "At the start".into();
    }
    let numbers: Vec<String> = after.iter().map(|at| (at + 1).to_string()).collect();
    format!("After {}", numbers.join(", "))
}

impl DryRun {
    pub fn new(project: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let projects = Query::new(proposals::projects(), cx);
        let title = cx.new(|cx| InputState::new(window, cx).default_value(TITLE));
        let subscriptions = vec![
            cx.observe(&projects, |_, _, cx| cx.notify()),
            cx.observe(&title, |_, _, cx| cx.notify()),
        ];
        Self {
            fixed: project.is_some(),
            project,
            projects,
            title,
            runtime: Adapter::Simulated,
            rows: template(window, cx),
            tried: false,
            error: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn drafts(&self, cx: &Context<Self>) -> Vec<Draft> {
        let draft = |row: &Row| Draft {
            title: row.title.read(cx).value().trim().to_owned(),
            action: row.action,
            after: row.after.clone(),
        };
        self.rows.iter().map(draft).collect()
    }

    /// What is missing before the plan can be sent.
    fn missing(&self, cx: &Context<Self>) -> Option<String> {
        let drafts = self.drafts(cx);
        if drafts.is_empty() {
            return Some("A plan needs a step".into());
        }
        if let Some(at) = drafts.iter().position(|step| step.title.is_empty()) {
            return Some(format!("Say what step {} does", at + 1));
        }
        let impossible = plan::impossible(self.runtime, &drafts);
        (!impossible.is_empty()).then(|| {
            let runtime = states::runtime(self.runtime.as_str());
            format!("{runtime} cannot do {}. Only a dry run can.", impossible.join(", "))
        })
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        self.error = None;
        cx.notify();
        let title = self.title.read(cx).value().trim().to_owned();
        let Some(project) = self.project.clone() else { return };
        if title.is_empty() || self.missing(cx).is_some() {
            return;
        }
        let body = CreateExecutionRequest {
            project_id: project.into(),
            title,
            adapter: Some(self.runtime),
            steps: plan::build(self.runtime, &self.drafts(cx)),
            ..Default::default()
        };
        self.act_or(
            "create",
            move |api| api.create_execution(&body),
            |_, execution, window, cx| {
                close_dialog(window, cx);
                go(Route::execution(execution.id), cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }

    fn project_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.projects.read(cx);
        let projects = query.value().cloned().unwrap_or_default();
        let chosen = |p: &Project| Some(p.id.as_str()) == self.project.as_deref();
        let current = projects.iter().find(|p| chosen(p));
        let current = current.map_or("Choose a project".into(), |p| p.name.clone());
        let failed = query.error().map(|e| format!("The projects could not be read: {e}"));
        let view = cx.entity().downgrade();
        let picks = projects.iter().map(|p| {
            let (view, id) = (view.clone(), SharedString::from(p.id.clone()));
            Pick::new(p.name.clone(), move |_, cx| {
                let id = id.clone();
                view.update(cx, |this, cx| {
                    this.project = Some(id);
                    cx.notify();
                })
                .ok();
            })
            .chosen(chosen(p))
        });
        let missing = (self.tried && self.project.is_none()).then(|| "Choose a project".to_owned());
        Field::new(
            "Project",
            choice("project", current, picks.collect(), projects.is_empty()),
        )
        .error(failed.or(missing))
        .into_any_element()
    }

    fn runtime_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let picks = RUNTIMES.map(|runtime| {
            let view = view.clone();
            Pick::new(states::runtime(runtime.as_str()), move |_, cx| {
                view.update(cx, |this, cx| {
                    this.runtime = runtime;
                    cx.notify();
                })
                .ok();
            })
            .chosen(runtime == self.runtime)
        });
        let hint = match self.runtime {
            Adapter::Simulated => "Walks through every check and approval. Touches nothing.",
            Adapter::Docker => "Really builds and runs, on the server's Docker.",
            _ => "Really commits to a branch and opens a pull request.",
        };
        let current = states::runtime(self.runtime.as_str());
        Field::new("Runs with", choice("runtime", current, picks.into(), false))
            .hint(hint)
            .into_any_element()
    }

    /// A step in one line: its title, its action, what it waits for.
    fn step(&self, ix: usize, row: &Row, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let actions = ACTIONS.map(|(action, _)| {
            let view = view.clone();
            Pick::new(action, move |_, cx| {
                view.update(cx, |this, cx| {
                    if let Some(row) = this.rows.get_mut(ix) {
                        row.action = action;
                    }
                    cx.notify();
                })
                .ok();
            })
            .chosen(action == row.action)
        });
        let earlier = (0..ix).map(|at| {
            let (view, title) = (view.clone(), self.rows[at].title.read(cx).value());
            Pick::new(format!("{}  {title}", at + 1), move |_, cx| {
                view.update(cx, |this, cx| {
                    if let Some(row) = this.rows.get_mut(ix) {
                        match row.after.iter().position(|a| *a == at) {
                            Some(place) => {
                                row.after.remove(place);
                            }
                            None => {
                                row.after.push(at);
                                row.after.sort_unstable();
                            }
                        }
                    }
                    cx.notify();
                })
                .ok();
            })
            .chosen(row.after.contains(&at))
        });
        let earlier: Vec<Pick> = earlier.collect();
        let after = after_words(&row.after);
        h_flex()
            .id(("step", ix))
            .w_full()
            .gap(theme::SM)
            .child(
                div()
                    .flex_none()
                    .w(dp(16.))
                    .text_size(theme::CAPTION)
                    .text_color(palette(cx).dim)
                    .child((ix + 1).to_string()),
            )
            .child(div().flex_1().min_w_0().child(text_input(&row.title)))
            .child(
                div()
                    .flex_none()
                    .w(dp(176.))
                    .child(choice("action", row.action, actions.into(), false)),
            )
            .child(
                div()
                    .flex_none()
                    .w(dp(108.))
                    .child(choice("after", after, earlier, ix == 0)),
            )
            .child(
                icon_button("remove", icons::close(), "Take this step out")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut drafts = this.drafts(cx);
                        plan::remove(&mut drafts, ix);
                        this.rows.remove(ix);
                        for (row, draft) in this.rows.iter_mut().zip(drafts) {
                            row.after = draft.after;
                        }
                        cx.notify();
                    }))
                    .into_any_element(),
            )
            .into_any_element()
    }

    fn steps(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = (self.rows.iter().enumerate())
            .map(|(ix, row)| self.step(ix, row, cx))
            .collect();
        let add = ghost("add", "Add a step").on_click(cx.listener(|this, _, window, cx| {
            let after = this.rows.len().checked_sub(1).into_iter().collect();
            let row = row("", "tests.run_local", after, window, cx);
            this.rows.push(row);
            cx.notify();
        }));
        let reset = ghost("reset", "Start over").on_click(cx.listener(|this, _, window, cx| {
            this.rows = template(window, cx);
            this.tried = false;
            cx.notify();
        }));
        let wrong = self
            .missing(cx)
            .filter(|_| self.tried || self.runtime != Adapter::Simulated);
        let list = v_flex()
            .id("steps")
            .w_full()
            .max_h(dp(272.))
            .overflow_y_scroll()
            .gap(dp(6.))
            .children(rows);
        Field::new(
            "Steps",
            v_flex()
                .w_full()
                .gap(theme::SM)
                .child(list)
                .child(h_flex().ml(dp(-10.)).gap(theme::XS).child(add).child(reset)),
        )
        .error(wrong)
        .into_any_element()
    }
}

impl Render for DryRun {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let untitled = self.tried && self.title.read(cx).value().trim().is_empty();
        let title = Field::new("Title", text_input(&self.title)).error(untitled.then_some("Give it a title"));
        let half = |field: AnyElement| div().flex_1().min_w_0().child(field);
        let mut fields = vec![title.into_any_element()];
        let runtime = self.runtime_field(cx);
        let line = h_flex().w_full().items_start().gap(theme::LG);
        let line = if self.fixed {
            line.child(half(runtime))
        } else {
            line.child(half(self.project_field(cx))).child(half(runtime))
        };
        fields.push(line.into_any_element());
        fields.push(self.steps(cx));
        if let Some(error) = &self.error {
            fields.push(note(Tone::Bad, error.clone(), None, cx));
        }
        let off = needs(states::role_for(self.runtime.as_str()), cx);
        dialog_body(
            form(fields),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("create", "Create")
                    .loading(self.work.is("create"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .off(off),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_step_waits_for_is_said_with_numbers() {
        assert_eq!(after_words(&[]), "At the start");
        assert_eq!(after_words(&[1, 3]), "After 2, 4");
    }
}
