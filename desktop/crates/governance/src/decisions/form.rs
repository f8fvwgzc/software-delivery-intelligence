//! Writing a decision down.

use gpui::{AnyElement, AppContext as _, Context, Entity, IntoElement, Render, SharedString, Subscription, Window};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputState, TextareaState};
use sdi_client::models::{CreateDecisionRequest, Decision, DecisionScope, Project};
use sdi_ui::parts::{
    Field, Pick, button, choice, close_dialog, dialog_body, form, listen, primary, text_area, text_input,
};
use sdi_ui::{Family, Query, Work, Working, toast, touch};

use super::reach;
use crate::rows::refused;

const SCOPES: [DecisionScope; 4] = [
    DecisionScope::Project,
    DecisionScope::Team,
    DecisionScope::Department,
    DecisionScope::Organization,
];

/// One reason per line; empty lines and the dashes people start a list with are not part of them.
fn lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|line| line.trim().trim_start_matches(['-', '•', '*']).trim())
        .filter(|line| !line.is_empty())
        .map(Into::into)
        .collect()
}

/// `cloud:azure, database` as two tags.
fn tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for tag in text.split([',', ' ', '\n']).map(|tag| tag.trim().to_lowercase()) {
        if !tag.is_empty() && !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

/// `None` where nothing was written: the server then fills in its own.
fn some<T>(list: Vec<T>) -> Option<Vec<T>> {
    Some(list).filter(|list| !list.is_empty())
}

pub struct DecisionForm {
    decisions: Entity<Query<Vec<Decision>>>,
    projects: Entity<Query<Vec<Project>>>,
    scope: DecisionScope,
    project: Option<String>,
    title: Entity<InputState>,
    statement: Entity<TextareaState>,
    reasons: Entity<TextareaState>,
    tags: Entity<InputState>,
    approved_by: Entity<InputState>,
    tried: bool,
    error: Option<SharedString>,
    work: Work,
    _typed: Vec<Subscription>,
}

impl Working for DecisionForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl DecisionForm {
    pub fn new(
        decisions: Entity<Query<Vec<Decision>>>,
        projects: Entity<Query<Vec<Project>>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Everything runs on Azure"));
        let statement = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder("What holds from now on, in a sentence or two")
        });
        let reasons = cx.new(|cx| TextareaState::new(window, cx).rows(3).placeholder("One on each line"));
        let tags = cx.new(|cx| InputState::new(window, cx).placeholder("cloud:azure, database"));
        let approved_by = cx.new(|cx| InputState::new(window, cx).placeholder("You"));
        let lines = [&title, &tags, &approved_by];
        let typed = listen(&lines, |form| &mut form.error, Self::record, window, cx);
        Self {
            decisions,
            projects,
            scope: DecisionScope::Project,
            project: None,
            title,
            statement,
            reasons,
            tags,
            approved_by,
            tried: false,
            error: None,
            work: Work::default(),
            _typed: typed,
        }
    }

    fn record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.tried = true;
        self.error = None;
        cx.notify();
        let title = self.title.read(cx).value().trim().to_owned();
        let statement = self.statement.read(cx).value().trim().to_owned();
        let project = self.project.clone().filter(|_| self.scope == DecisionScope::Project);
        if title.is_empty() || statement.is_empty() || (self.scope == DecisionScope::Project && project.is_none()) {
            return;
        }
        let approved_by = self.approved_by.read(cx).value().trim().to_owned();
        let body = CreateDecisionRequest {
            title,
            statement,
            scope: self.scope,
            project_id: project,
            reasons: some(lines(&self.reasons.read(cx).value())),
            tags: some(tags(&self.tags.read(cx).value())),
            approved_by: Some(approved_by).filter(|by| !by.is_empty()),
        };
        self.act_or(
            "record",
            move |api| api.create_decision(&body),
            |this, _, window, cx| {
                this.decisions.update(cx, |query, cx| query.refetch(cx));
                touch([Family::Decisions], cx);
                close_dialog(window, cx);
                toast::ok("The decision is recorded", window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }

    fn scopes(&self, cx: &Context<Self>) -> AnyElement {
        let view = cx.entity();
        let picks = SCOPES
            .into_iter()
            .map(|scope| {
                let view = view.clone();
                Pick::new(reach(scope), move |_, cx| {
                    view.update(cx, |this, cx| {
                        this.scope = scope;
                        cx.notify();
                    });
                })
                .chosen(self.scope == scope)
            })
            .collect();
        choice("decision-scope", reach(self.scope), picks, false)
    }

    fn which_project(&self, cx: &Context<Self>) -> AnyElement {
        let view = cx.entity();
        let all = self.projects.read(cx).value().cloned();
        let all = all.as_ref().map_or(&[][..], |all| all.as_slice());
        let chosen = all.iter().find(|p| Some(&p.id) == self.project.as_ref());
        let picks = all
            .iter()
            .map(|project| {
                let (view, id) = (view.clone(), project.id.clone());
                Pick::new(project.name.clone(), move |_, cx| {
                    let id = id.clone();
                    view.update(cx, |this, cx| {
                        this.project = Some(id);
                        cx.notify();
                    });
                })
                .chosen(Some(&project.id) == self.project.as_ref())
            })
            .collect();
        let label = chosen.map_or_else(|| "Choose a project".to_owned(), |p| p.name.clone());
        choice("decision-project", label, picks, all.is_empty())
    }

    /// What is missing in a field, once somebody tried to send the form.
    fn missing(&self, is: bool, words: &'static str) -> Option<&'static str> {
        (self.tried && is).then_some(words)
    }
}

impl Render for DecisionForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let blank = |text: SharedString| text.trim().is_empty();
        let no_title = blank(self.title.read(cx).value());
        let no_statement = blank(self.statement.read(cx).value());
        let mut fields: Vec<AnyElement> = refused(&self.error, cx).into_iter().collect();
        fields.extend([
            Field::new("Title", text_input(&self.title))
                .error(self.missing(no_title, "Give it a short title."))
                .into_any_element(),
            Field::new("Decision", text_area(&self.statement))
                .error(self.missing(no_statement, "Write down what was decided."))
                .into_any_element(),
            Field::new("Reasons", text_area(&self.reasons))
                .optional()
                .into_any_element(),
            Field::new("Holds for", self.scopes(cx)).into_any_element(),
        ]);
        if self.scope == DecisionScope::Project {
            fields.push(
                Field::new("Project", self.which_project(cx))
                    .error(self.missing(self.project.is_none(), "Choose the project it holds for."))
                    .into_any_element(),
            );
        }
        fields.extend([
            Field::new("Tags", text_input(&self.tags))
                .optional()
                .hint("Proposals are ranked by them: cloud:azure speaks for options on Azure.")
                .into_any_element(),
            Field::new("Approved by", text_input(&self.approved_by))
                .optional()
                .into_any_element(),
        ]);
        dialog_body(
            form(fields),
            [
                button("decision-cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("decision-record", "Record")
                    .loading(self.work.is("record"))
                    .on_click(cx.listener(|this, _, window, cx| this.record(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reasons_are_lines_without_their_dashes() {
        assert_eq!(
            lines("- cheap\n\n  • known to us \nfast"),
            ["cheap", "known to us", "fast"]
        );
        assert_eq!(some(lines(" \n")), None);
    }

    #[test]
    fn tags_are_written_with_commas_or_spaces() {
        assert_eq!(tags("Cloud:Azure, database  cloud:azure"), ["cloud:azure", "database"]);
    }
}
