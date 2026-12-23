//! Makes an application or changes one: where it comes from, where it goes, what it does by itself.

mod draft;
pub mod fields;

use std::collections::BTreeMap;

use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState, TextareaState};
use sdi_client::models::{Application, Cluster, Project};
use sdi_ui::parts::{Off as _, Status, Tone, button, close_dialog, dialog_body, form, listen, open_dialog, primary};
use sdi_ui::refusal::{Names, Refusal};
use sdi_ui::theme::dp;
use sdi_ui::{Family, Query, Route, Work, Working, go, toast, touch};

pub use draft::is_label;

use crate::fetch;
use draft::{Draft, FIELDS};

/// `application`: the one to change, or `None` for a new one.
pub fn open(project: SharedString, application: Option<Application>, window: &mut Window, cx: &mut App) {
    let title = match &application {
        Some(application) => format!("Edit {}", application.name),
        None => "New application".into(),
    };
    let view = cx.new(|cx| Editor::new(project, application, window, cx));
    open_dialog(title, dp(560.), view, window, cx);
}

/// One line that is typed, by the name of its field.
type Inputs = BTreeMap<&'static str, Entity<InputState>>;
/// Several lines that are typed.
type Areas = BTreeMap<&'static str, Entity<TextareaState>>;

struct Editor {
    project: SharedString,
    application: Option<Application>,
    inputs: Inputs,
    areas: Areas,
    /// What is chosen rather than typed; `draft` puts the rest in.
    chosen: Draft,
    clusters: Entity<Query<Vec<Cluster>>>,
    projects: Entity<Query<Vec<Project>>>,
    tried: bool,
    refused: Option<Refusal>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for Editor {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl Editor {
    fn new(
        project: SharedString,
        application: Option<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let chosen = application.as_ref().map_or_else(Draft::new, Draft::of);
        let typed = [
            ("name", &chosen.name, "web"),
            ("namespace", &chosen.namespace, ""),
            ("repo", &chosen.repo, ""),
            ("revision", &chosen.revision, ""),
            ("path", &chosen.path, "deploy/web"),
            ("release", &chosen.release, ""),
            ("retries", &chosen.retries, "3"),
        ];
        let inputs: Inputs = typed
            .into_iter()
            .map(|(field, value, example)| {
                let value = value.clone();
                let input = cx.new(|cx| InputState::new(window, cx).placeholder(example).default_value(value));
                (field, input)
            })
            .collect();
        let listed = [
            ("images", &chosen.images, "ghcr.io/acme/web=ghcr.io/acme/web:1.4.2"),
            ("files", &chosen.files, "values-production.yaml"),
            ("parameters", &chosen.parameters, "replicas=3"),
        ];
        let areas: Areas = listed
            .into_iter()
            .map(|(field, value, example)| {
                let value = value.clone();
                let area = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .auto_grow(2, 6)
                        .placeholder(example)
                        .default_value(value)
                });
                (field, area)
            })
            .collect();
        if application.is_none()
            && let Some(name) = inputs.get("name")
        {
            name.update(cx, |name, cx| name.focus(window, cx));
        }
        let clusters = Query::new(fetch::clusters(), cx);
        let projects = Query::new(fetch::projects(), cx);
        let mut subscriptions = vec![
            cx.observe(&clusters, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
        ];
        let fields: Vec<_> = inputs.values().collect();
        subscriptions.extend(listen(
            &fields,
            |form: &mut Self| &mut form.refused,
            Self::save,
            window,
            cx,
        ));
        for area in areas.values() {
            subscriptions.push(cx.subscribe(area, |this, _, event: &InputEvent, cx| this.typed(event, cx)));
        }
        Self {
            project,
            application,
            inputs,
            areas,
            chosen,
            clusters,
            projects,
            tried: false,
            refused: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn typed(&mut self, event: &InputEvent, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::Change) {
            self.refused = None;
            cx.notify();
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Draft), cx: &mut Context<Self>) {
        change(&mut self.chosen);
        self.refused = None;
        cx.notify();
    }

    fn draft(&self, cx: &App) -> Draft {
        let line = |field| {
            let input: Option<&Entity<InputState>> = self.inputs.get(field);
            input
                .map(|input| input.read(cx).value().to_string())
                .unwrap_or_default()
        };
        let list = |field| {
            let area: Option<&Entity<TextareaState>> = self.areas.get(field);
            area.map(|area| area.read(cx).value().to_string()).unwrap_or_default()
        };
        Draft {
            name: line("name"),
            namespace: line("namespace"),
            repo: line("repo"),
            revision: line("revision"),
            path: line("path"),
            release: line("release"),
            retries: line("retries"),
            images: list("images"),
            files: list("files"),
            parameters: list("parameters"),
            ..self.chosen.clone()
        }
    }

    /// What is wrong with a field: the server's word on it, or ours once somebody tried to save.
    fn error(&self, field: &str, cx: &App) -> Option<SharedString> {
        Refusal::of(self.refused.as_ref(), field).or_else(|| {
            let own = self.tried.then(|| self.draft(cx).errors().remove(field)).flatten();
            own.map(Into::into)
        })
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        self.tried = true;
        cx.notify();
        if !draft.errors().is_empty() {
            return;
        }
        let id = self.application.as_ref().map(|a| a.id.clone());
        let (new, body) = (id.is_none(), draft.request(&self.project));
        self.act_or(
            "save",
            move |api| match id {
                Some(id) => api.update_application(&id, &body),
                None => api.create_application(&body),
            },
            move |_, saved: Application, window, cx| {
                close_dialog(window, cx);
                touch([Family::Gitops, Family::GitopsRender], cx);
                if new {
                    let words = format!("{} is there. Nothing is applied until it is synced.", saved.name);
                    toast::ok(words, window, cx);
                    go(Route::application(saved.project_id, saved.id), cx);
                } else {
                    toast::ok(format!("{} is saved and compared again", saved.name), window, cx);
                }
            },
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &Names::table(FIELDS))),
            window,
            cx,
        );
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fields = self.fields(cx);
        // A long form is saved from its end: what is wrong further up is said there too.
        let wrong = self.tried && !self.draft(cx).errors().is_empty();
        let words = if self.application.is_some() { "Save" } else { "Create" };
        let left = div()
            .flex_1()
            .children(wrong.then(|| Status::new("Some fields need another look", Tone::Bad)));
        dialog_body(
            form(fields),
            [
                left.into_any_element(),
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("save", words)
                    .loading(self.work.is("save"))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .off(None),
            ],
        )
    }
}
