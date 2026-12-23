//! Adds or changes an environment: which stage it is, which deployer brings a release there, and
//! what is checked on the way. Three parts of a few fields each instead of one long form.

mod fields;

use std::collections::BTreeMap;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState, TextareaState};
use gpui_component::v_flex;
use sdi_client::models::{Application, Environment, Registry, SecretInfo};
use sdi_ui::parts::{Tone, button, close_dialog, dialog_body, form, note, open_dialog, primary, tabs};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Family, Query, Work, Working, toast, touch};

use super::deployers::{self, CHECKS, Config, Control, DEPLOYERS, Setting, TIMEOUT};
use super::draft::{Draft, Part};
use crate::fetch;
use crate::refusal::Refusal;

/// Opens the form: for a new environment, or for one there is.
pub fn open(project: &SharedString, environment: Option<Environment>, window: &mut Window, cx: &mut App) {
    let title = match &environment {
        Some(environment) => format!("Edit {}", environment.name),
        None => "Add an environment".into(),
    };
    let project = project.clone();
    let view = cx.new(|cx| EnvironmentForm::new(project, environment, window, cx));
    open_dialog(title, dp(560.), view, window, cx);
}

struct EnvironmentForm {
    project: SharedString,
    /// The one that is changed.
    environment: Option<Environment>,
    part: Part,
    name: Entity<InputState>,
    url: Entity<InputState>,
    health_path: Entity<InputState>,
    /// What is typed for the settings, by key. Two deployers that share a key share what is typed.
    typed: BTreeMap<&'static str, Entity<InputState>>,
    json: Entity<TextareaState>,
    /// Everything that is chosen, with the settings this app does not know.
    chosen: Draft,
    registries: Entity<Query<Vec<Registry>>>,
    secrets: Entity<Query<Vec<SecretInfo>>>,
    applications: Entity<Query<Vec<Application>>>,
    /// Mistakes show once somebody tried to save.
    tried: bool,
    refused: Option<Refusal>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for EnvironmentForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

fn is_typed(setting: &Setting) -> bool {
    matches!(setting.control, Control::Text | Control::Number)
}

impl EnvironmentForm {
    fn new(
        project: SharedString,
        environment: Option<Environment>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let chosen = environment.as_ref().map(Draft::of).unwrap_or_else(|| Draft {
            kind: DEPLOYERS[0].kind.into(),
            ..Default::default()
        });
        let input = |value: &str, placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            let value = value.to_owned();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(value)
            })
        };
        let name = input(&chosen.name, "staging", window, cx);
        let url = input(&chosen.url, "https://staging.example.com", window, cx);
        let health_path = input(&chosen.health_path, "/health", window, cx);
        let mut typed = BTreeMap::new();
        let every = DEPLOYERS
            .iter()
            .flat_map(|d| d.settings)
            .chain([&TIMEOUT])
            .chain(CHECKS);
        for setting in every.filter(|s| is_typed(s)) {
            let value = chosen.config.get(setting.key).cloned().unwrap_or_default();
            typed
                .entry(setting.key)
                .or_insert_with(|| input(&value, setting.placeholder, window, cx));
        }
        let env = chosen.config.get("env").cloned().unwrap_or_default();
        let json = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder("{\"LOG_LEVEL\": \"debug\"}")
                .default_value(env)
        });
        if environment.is_none() {
            name.update(cx, |name, cx| name.focus(window, cx));
        }
        let registries = Query::new(fetch::registries(), cx);
        let secrets = Query::new(fetch::secrets(cx), cx);
        let applications = Query::new(fetch::applications(&project), cx);
        let mut subscriptions = vec![
            cx.observe(&registries, |_, _, cx| cx.notify()),
            cx.observe(&secrets, |_, _, cx| cx.notify()),
            cx.observe(&applications, |_, _, cx| cx.notify()),
            cx.subscribe(&json, |this, _, event: &InputEvent, cx| this.edited(event, cx)),
        ];
        for input in [&name, &url, &health_path].into_iter().chain(typed.values()) {
            subscriptions.push(cx.subscribe(input, |this, _, event: &InputEvent, cx| this.edited(event, cx)));
        }
        let mut form = Self {
            project,
            environment,
            part: Part::Stage,
            name,
            url,
            health_path,
            typed,
            json,
            chosen,
            registries,
            secrets,
            applications,
            tried: false,
            refused: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        };
        form.show_placeholders(window, cx);
        form
    }

    /// Any edit answers the last refusal.
    fn edited(&mut self, event: &InputEvent, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::Change) {
            self.refused = None;
            cx.notify();
        }
    }

    /// Two deployers can ask for the same key with another example.
    fn show_placeholders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for setting in deployers::settings(&self.chosen.kind) {
            if let Some(input) = self.typed.get(setting.key) {
                let placeholder = deployers::placeholder(&self.chosen.kind, setting);
                input.update(cx, |input, cx| input.set_placeholder(placeholder, window, cx));
            }
        }
    }

    fn set_kind(&mut self, kind: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.chosen.kind = kind.into();
        self.refused = None;
        // What belongs to the other deployer goes; what both know stays.
        self.chosen
            .config
            .retain(|key, _| deployers::settings(kind).any(|s| s.key == key));
        self.show_placeholders(window, cx);
        cx.notify();
    }

    fn set(&mut self, key: &str, value: &str, cx: &mut Context<Self>) {
        if value.is_empty() {
            self.chosen.config.remove(key);
        } else {
            self.chosen.config.insert(key.into(), value.into());
        }
        self.refused = None;
        cx.notify();
    }

    fn config(&self, cx: &App) -> Config {
        let mut config = self.chosen.config.clone();
        for setting in deployers::settings(&self.chosen.kind) {
            let typed = match &setting.control {
                Control::Json => Some(self.json.read(cx).value()),
                _ => self.typed.get(setting.key).map(|input| input.read(cx).value()),
            };
            if let Some(typed) = typed {
                config.insert(setting.key.into(), typed.to_string());
            }
        }
        config
    }

    fn draft(&self, cx: &App) -> Draft {
        Draft {
            name: self.name.read(cx).value().to_string(),
            url: self.url.read(cx).value().to_string(),
            health_path: self.health_path.read(cx).value().to_string(),
            config: self.config(cx),
            ..self.chosen.clone()
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        self.tried = true;
        cx.notify();
        let errors = draft.errors();
        // The part that is open is fixed first.
        let first = errors
            .keys()
            .find(|f| Part::of(f) == self.part)
            .or(errors.keys().next());
        if let Some(field) = first {
            self.part = Part::of(field);
            return;
        }
        let (project, id) = (self.project.clone(), self.environment.as_ref().map(|e| e.id.clone()));
        let (body, is_new) = (draft.request(), id.is_none());
        self.act_or(
            "save",
            move |api| match id {
                Some(id) => api.update_environment(&id, &body),
                None => api.create_environment(&project, &body),
            },
            move |_, saved: Environment, window, cx| {
                touch([Family::Pipeline], cx);
                close_dialog(window, cx);
                let words = if is_new {
                    format!("{} is the last stage of the pipeline now", saved.name)
                } else {
                    format!("{} is saved", saved.name)
                };
                toast::ok(words, window, cx);
            },
            move |this, error, _, _| {
                let refusal = Refusal::read(&error, &draft.names());
                if let Some(field) = &refusal.field {
                    this.part = Part::of(field);
                }
                this.refused = Some(refusal);
            },
            window,
            cx,
        );
    }

    fn error(&self, field: &str, cx: &App) -> Option<SharedString> {
        let refused = self.refused.as_ref().filter(|r| r.field.as_deref() == Some(field));
        refused
            .map(|r| r.message.clone())
            .or_else(|| self.tried.then(|| self.draft(cx).errors().remove(field)).flatten())
    }
}

impl Render for EnvironmentForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let config = self.config(cx);
        let fields = match self.part {
            Part::Stage => self.stage(cx),
            Part::Deployer => self.deployer(&config, cx),
            Part::Checks => self.checks(&config, cx),
        };
        let view = cx.entity();
        let selected = Part::ALL.iter().position(|part| *part == self.part).unwrap_or_default();
        let parts = tabs(
            "environment-parts",
            ["Stage", "Deployer", "Checks"].map(|label| (label, None)),
            selected,
            move |ix, _, cx| {
                view.update(cx, |this, cx| {
                    this.part = Part::ALL[ix];
                    cx.notify();
                })
            },
            cx,
        );
        let whole = self.refused.as_ref().filter(|r| r.field.is_none());
        let content = v_flex()
            .w_full()
            .gap(theme::LG)
            // As high as its largest usual part, so that the buttons stay where they are.
            .min_h(dp(330.))
            .child(parts)
            .when_some(whole, |s, refusal| {
                s.child(note(Tone::Bad, refusal.message.clone(), None, cx))
            })
            .child(form(fields));
        let verb = if self.environment.is_some() { "Save" } else { "Add" };
        dialog_body(
            content,
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("save", verb)
                    .loading(self.work.is("save"))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}
