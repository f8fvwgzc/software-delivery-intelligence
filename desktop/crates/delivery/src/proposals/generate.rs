//! Asks for a proposal: for which project, about what, for how much, and what else matters.

use gpui::{
    AnyElement, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::h_flex;
use gpui_component::input::{InputState, TextareaState};
use sdi_client::models::{GenerateProposalRequest, Project, ProposalKind};
use sdi_ui::parts::{
    Field, Pick, Tone, button, choice, close_dialog, dialog_body, form, note, primary, text_area, text_input,
};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Query, Route, Work, Working, go};

use crate::states;

pub struct Generate {
    /// Asked for from the page of a project: there is nothing to choose.
    fixed: bool,
    project: Option<SharedString>,
    projects: Entity<Query<Vec<Project>>>,
    kind: ProposalKind,
    budget: Entity<InputState>,
    prompt: Entity<TextareaState>,
    /// Somebody tried to send it: what is missing is said from now on.
    tried: bool,
    error: Option<SharedString>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for Generate {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// A monthly amount, or nothing for "no budget"; `Err` for what is neither.
fn read_budget(text: &str) -> Result<Option<f64>, &'static str> {
    let text = text.trim().trim_start_matches('$').replace(',', "");
    if text.is_empty() {
        return Ok(None);
    }
    match text.trim().parse::<f64>() {
        Ok(amount) if amount.is_finite() && amount >= 0. => Ok((amount > 0.).then_some(amount)),
        _ => Err("Enter an amount in dollars, or leave it empty"),
    }
}

impl Generate {
    pub fn new(project: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let projects = Query::new(super::projects(), cx);
        let budget = cx.new(|cx| InputState::new(window, cx).placeholder("No limit"));
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder("Private networking only, keep the current region")
        });
        let subscriptions = vec![
            cx.observe(&projects, |_, _, cx| cx.notify()),
            cx.observe(&budget, |_, _, cx| cx.notify()),
        ];
        Self {
            fixed: project.is_some(),
            project,
            projects,
            kind: ProposalKind::Deployment,
            budget,
            prompt,
            tried: false,
            error: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        self.error = None;
        cx.notify();
        let budget = read_budget(&self.budget.read(cx).value());
        let (Some(project), Ok(budget_monthly_usd)) = (self.project.clone(), budget) else {
            return;
        };
        let prompt = self.prompt.read(cx).value().trim().to_owned();
        let body = GenerateProposalRequest {
            project_id: project.into(),
            kind: self.kind,
            budget_monthly_usd,
            prompt: Some(prompt).filter(|p| !p.is_empty()),
        };
        self.act_or(
            "generate",
            move |api| api.generate_proposal(&body),
            |_, proposal, window, cx| {
                close_dialog(window, cx);
                go(Route::proposal(proposal.id), cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }

    fn project_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let query = self.projects.read(cx);
        let projects = query.value().cloned().unwrap_or_default();
        let current = projects
            .iter()
            .find(|p| Some(p.id.as_str()) == self.project.as_deref())
            .map_or("Choose a project".into(), |p| p.name.clone());
        let failed = query.error().map(|e| format!("The projects could not be read: {e}"));
        let view = cx.entity().downgrade();
        let picks = projects
            .iter()
            .map(|p| {
                let (view, id) = (view.clone(), SharedString::from(p.id.clone()));
                Pick::new(p.name.clone(), move |_, cx| {
                    let id = id.clone();
                    view.update(cx, |this, cx| {
                        this.project = Some(id);
                        cx.notify();
                    })
                    .ok();
                })
                .chosen(Some(p.id.as_str()) == self.project.as_deref())
            })
            .collect();
        let missing = (self.tried && self.project.is_none()).then(|| "Choose a project".to_owned());
        Field::new("Project", choice("project", current, picks, projects.is_empty()))
            .error(failed.or(missing))
            .into_any_element()
    }

    fn kind_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let picks = states::proposal_kinds()
            .map(|kind| {
                let view = view.clone();
                Pick::new(states::proposal_kind(kind), move |_, cx| {
                    view.update(cx, |this, cx| {
                        this.kind = kind;
                        cx.notify();
                    })
                    .ok();
                })
                .chosen(kind == self.kind)
            })
            .collect();
        Field::new("About", choice("about", states::proposal_kind(self.kind), picks, false)).into_any_element()
    }
}

impl Render for Generate {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut fields = Vec::new();
        if !self.fixed {
            fields.push(self.project_field(cx));
        }
        let wrong = read_budget(&self.budget.read(cx).value()).err();
        let budget = Field::new("Budget a month", text_input(&self.budget).prefix("$"))
            .optional()
            .error(wrong);
        fields.push(
            h_flex()
                .w_full()
                .items_start()
                .gap(theme::LG)
                .child(div().flex_1().min_w_0().child(self.kind_field(cx)))
                .child(div().flex_none().w(dp(170.)).child(budget))
                .into_any_element(),
        );
        fields.push(
            Field::new("What matters to you", text_area(&self.prompt))
                .optional()
                .hint("It counts from the first ranking on. An option over the budget is kept and marked.")
                .into_any_element(),
        );
        if let Some(error) = &self.error {
            fields.push(note(Tone::Bad, error.clone(), None, cx));
        }
        dialog_body(
            form(fields),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("generate", "Generate")
                    .loading(self.work.is("generate"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_budget_is_an_amount_or_nothing() {
        for (text, amount) in [
            ("", None),
            ("  ", None),
            ("0", None),
            ("$1,200", Some(1200.)),
            (" 80.5 ", Some(80.5)),
        ] {
            assert_eq!(read_budget(text), Ok(amount), "{text:?}");
        }
        for text in ["cheap", "-5", "inf", "NaN"] {
            assert!(read_budget(text).is_err(), "{text:?}");
        }
    }
}
