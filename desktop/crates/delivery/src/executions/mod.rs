//! Executions: what runs or waits first, then what is over. Of all projects or of one.

mod dry_run;
mod plan;

use gpui::{AnyElement, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Subscription, Window};
use sdi_client::ListExecutionsQuery;
use sdi_client::models::{Execution, Role, StepStatus};
use sdi_ui::parts::{
    Col, Frame, ListRow, Off as _, Page, Pick, Table, TableRow, cell, dropdown, empty, more_rows, open_dialog, primary,
    region_of, stack,
};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Family, Fetch, Query, Route, icons, needs, words};

use crate::pages::{self, PAGE};
use crate::states;
use dry_run::DryRun;

pub struct ExecutionsView {
    project: Option<SharedString>,
    executions: Entity<Query<Vec<Execution>>>,
    rows: usize,
    /// Only what runs with this adapter.
    runtime: Option<String>,
    _subscription: Subscription,
}

fn fetch(project: Option<&SharedString>, rows: usize) -> Fetch<Vec<Execution>> {
    let project = project.map(|p| p.to_string());
    let scope = project.as_deref().unwrap_or("all");
    Fetch::new(format!("executions/{scope}/{rows}"), move |api| {
        pages::newest(
            rows,
            |e: &Execution| e.created_at,
            |before| {
                api.list_executions(&ListExecutionsQuery {
                    project_id: project.clone(),
                    limit: Some(PAGE as i64),
                    before,
                })
            },
        )
    })
    .on([Family::Executions])
}

/// Where an execution stands: `Step 3 of 7: Deploy to staging`.
fn progress(execution: &Execution) -> String {
    let steps = &execution.steps;
    if steps.is_empty() {
        return "No steps".into();
    }
    let settled = |s: StepStatus| matches!(s, StepStatus::Succeeded | StepStatus::Skipped);
    let done = steps.iter().filter(|s| settled(s.status)).count();
    if done == 0
        && steps
            .iter()
            .all(|s| matches!(s.status, StepStatus::Pending | StepStatus::Ready))
    {
        return words::counted(steps.len(), "step");
    }
    let now = steps
        .iter()
        .filter(|s| !settled(s.status) && s.status != StepStatus::Pending)
        .min_by_key(|s| s.position);
    match now {
        Some(step) => format!(
            "Step {} of {}: {}",
            (done + 1).min(steps.len()),
            steps.len(),
            step.title
        ),
        None => format!("{done} of {} steps done", steps.len()),
    }
}

/// `web #42`, or `#42` where the project is clear.
fn number(execution: &Execution, in_project: bool) -> String {
    if in_project {
        format!("#{}", execution.number)
    } else {
        format!("{} #{}", execution.project_name, execution.number)
    }
}

impl ExecutionsView {
    pub fn new(project: Option<SharedString>, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let executions = Query::new(fetch(project.as_ref(), PAGE), cx);
        let subscription = cx.observe(&executions, |_, _, cx| cx.notify());
        Self {
            project,
            executions,
            rows: PAGE,
            runtime: None,
            _subscription: subscription,
        }
    }

    fn new_run(&self, id: &'static str, cx: &mut Context<Self>) -> AnyElement {
        primary(id, "New dry run")
            .on_click(cx.listener(|this, _, window, cx| {
                let project = this.project.clone();
                let view = cx.new(|cx| DryRun::new(project, window, cx));
                open_dialog("New dry run", dp(620.), view, window, cx);
            }))
            .off(needs(Role::Member, cx))
    }

    /// Filters by what the executions run with, offering what there is.
    fn runtimes(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mut there: Vec<String> = self.runtime.iter().cloned().collect();
        there.extend(self.executions.read(cx).value()?.iter().map(|e| e.adapter.clone()));
        there.sort_unstable();
        there.dedup();
        if there.len() < 2 && self.runtime.is_none() {
            return None;
        }
        let label = |runtime: Option<&String>| match runtime {
            Some(runtime) => states::runtime(runtime),
            None => "All runtimes".into(),
        };
        let view = cx.entity().downgrade();
        let picks = std::iter::once(None)
            .chain(there.into_iter().map(Some))
            .map(|runtime| {
                let (view, words) = (view.clone(), label(runtime.as_ref()));
                let chosen = runtime == self.runtime;
                Pick::new(words, move |_, cx| {
                    let runtime = runtime.clone();
                    view.update(cx, |this, cx| {
                        this.runtime = runtime;
                        cx.notify();
                    })
                    .ok();
                })
                .chosen(chosen)
            })
            .collect();
        Some(dropdown("runtime", label(self.runtime.as_ref()), picks))
    }

    fn under_way(&self, executions: &[&Execution], cx: &mut Context<Self>) -> AnyElement {
        if executions.is_empty() {
            let text = "What runs, waits for an approval or stopped on a failure is listed here.";
            return empty(icons::executions(), "Nothing runs", text, None, cx);
        }
        ListRow::list(executions.iter().map(|e| {
            ListRow::new(SharedString::from(format!("execution-{}", e.id)), e.title.clone())
                .meta(number(e, self.project.is_some()))
                .meta(states::runtime(&e.adapter))
                .detail(progress(e))
                .trail(states::execution(e.status))
                .trail(cell::ago(e.updated_at, cx))
                .to(Route::execution(e.id.clone()))
        }))
    }

    fn over(&self, executions: &[&Execution], narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let in_project = self.project.is_some();
        let mut cols = vec![
            Col::flex("Execution", 1.),
            if in_project {
                Col::fixed("Number", 64.)
            } else {
                Col::fixed("Project", 150.)
            },
            Col::fixed("Result", 100.),
        ];
        // In a small window the title needs the room; the filter still tells the runtimes apart.
        if !narrow {
            cols.push(Col::fixed("Runtime", 90.));
        }
        cols.extend([Col::fixed("Took", 84.).right(), Col::fixed("When", 90.).right()]);
        let rows = executions.iter().map(|e| {
            let took = e.started_at.zip(e.finished_at);
            let took = took.map_or(words::NONE.to_owned(), |(from, to)| words::took(from, Some(to)));
            let mut cells = vec![
                cell::name(e.title.clone()),
                cell::dim(number(e, in_project), cx),
                states::execution(e.status).into_any_element(),
            ];
            if !narrow {
                cells.push(cell::dim(states::runtime(&e.adapter), cx));
            }
            cells.extend([
                cell::dim(took, cx),
                cell::ago(e.finished_at.unwrap_or(e.updated_at), cx),
            ]);
            TableRow::new(cells).to(Route::execution(e.id.clone()))
        });
        Table::new("over", cols).rows(rows).into_any_element()
    }

    fn lists(&self, all: &[Execution], narrow: bool, cx: &mut Context<Self>) -> AnyElement {
        let (over, mut open): (Vec<&Execution>, Vec<&Execution>) = all
            .iter()
            .filter(|e| self.runtime.as_ref().is_none_or(|runtime| *runtime == e.adapter))
            .partition(|e| states::is_over(e.status));
        open.sort_by_key(|e| states::urgency(e.status));
        let mut frames = vec![
            Frame::new("Under way")
                .count(open.len())
                .flush()
                .child(self.under_way(&open, cx))
                .into_any_element(),
        ];
        let more = pages::has_more(all.len());
        if !over.is_empty() || more {
            let mut frame = Frame::new("Finished").flush().child(self.over(&over, narrow, cx));
            if more {
                frame = frame.child(more_rows(
                    "earlier",
                    "Show earlier executions",
                    cx.listener(|this, _, _, cx| {
                        this.rows += PAGE;
                        let fetch = fetch(this.project.as_ref(), this.rows);
                        this.executions.update(cx, |query, cx| query.ask(fetch, cx));
                    }),
                    cx,
                ));
            }
            frames.push(frame.into_any_element());
        }
        stack(frames).into_any_element()
    }
}

impl Render for ExecutionsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = theme::room(window, cx) < 860.;
        let nothing = self.executions.read(cx).value().is_some_and(|all| all.is_empty());
        let list = region_of(
            &self.executions,
            6,
            |cx| {
                let text = "Accept a proposal to run its plan, or rehearse one: a dry run goes through every step \
                            and touches nothing.";
                let action = self.new_run("new-first", cx);
                empty(icons::executions(), "Nothing has run yet", text, Some(action), cx)
            },
            cx,
            |all, cx| self.lists(all, narrow, cx),
        );
        let mut page = Page::new("Executions").subtitle("Plans that run step by step, each step checked");
        // An empty page has the button where one looks.
        if !nothing {
            page = page.actions(self.runtimes(cx)).action(self.new_run("new", cx));
        }
        page.child(list)
    }
}

#[cfg(test)]
mod tests {
    use sdi_client::models::Step;

    use super::*;

    #[test]
    fn progress_names_the_step_that_counts() {
        use StepStatus::*;
        let run = |states: &[StepStatus]| {
            let steps = states.iter().enumerate().map(|(ix, status)| Step {
                title: format!("S{}", ix + 1),
                position: ix as i64,
                status: *status,
                ..Default::default()
            });
            progress(&Execution {
                steps: steps.collect(),
                ..Default::default()
            })
        };
        assert_eq!(run(&[]), "No steps");
        assert_eq!(run(&[Pending, Pending]), "2 steps");
        assert_eq!(run(&[Succeeded, Running, Pending]), "Step 2 of 3: S2");
        assert_eq!(run(&[Succeeded, Failed, Blocked]), "Step 2 of 3: S2");
        assert_eq!(run(&[Succeeded, Skipped, Succeeded]), "3 of 3 steps done");
        assert_eq!(run(&[Succeeded, Pending]), "1 of 2 steps done");
        assert_eq!(run(&[WaitingApproval, Pending]), "Step 1 of 2: S1");
    }

    #[test]
    fn a_number_names_its_project_where_there_are_several() {
        let execution = Execution {
            number: 42,
            project_name: "web".into(),
            ..Default::default()
        };
        assert_eq!(number(&execution, false), "web #42");
        assert_eq!(number(&execution, true), "#42");
    }
}
