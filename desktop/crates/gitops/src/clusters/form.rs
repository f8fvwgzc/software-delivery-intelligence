//! Adds a cluster or changes one. The kubeconfig itself is stored as a secret of the workspace: the
//! cluster only names it.

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::models::{Cluster, ClusterStatus, SecretInfo};
use sdi_ui::parts::{
    Field, Off as _, Pick, button, choice, close_dialog, dialog_body, form, open_dialog, primary, text_input,
};
use sdi_ui::refusal::{Names, Refusal};
use sdi_ui::theme::dp;
use sdi_ui::{Family, Query, Work, Working, toast, touch};

use super::draft::{Draft, FIELDS};
use super::{kubeconfig, reached};
use crate::editor::fields::pair;
use crate::fetch;

pub type OnSaved = Rc<dyn Fn(&Cluster, &mut Window, &mut App)>;

/// `cluster`: the one to change, or `None` for a new one. `on_saved` is for a form that needs it.
pub fn open(cluster: Option<Cluster>, on_saved: Option<OnSaved>, window: &mut Window, cx: &mut App) {
    let title = match &cluster {
        Some(cluster) => format!("Edit {}", cluster.name),
        None => "Add a cluster".into(),
    };
    let view = cx.new(|cx| ClusterForm::new(cluster, on_saved, window, cx));
    open_dialog(title, dp(500.), view, window, cx);
}

struct ClusterForm {
    cluster: Option<Cluster>,
    on_saved: Option<OnSaved>,
    inputs: BTreeMap<&'static str, Entity<InputState>>,
    secret: String,
    secrets: Entity<Query<Vec<SecretInfo>>>,
    tried: bool,
    refused: Option<Refusal>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for ClusterForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl ClusterForm {
    fn new(cluster: Option<Cluster>, on_saved: Option<OnSaved>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let draft = cluster.as_ref().map(Draft::of).unwrap_or_default();
        let typed = [
            ("name", &draft.name, "production"),
            ("context", &draft.context, ""),
            ("default", &draft.default, "default"),
            ("namespaces", &draft.namespaces, "shop, shop-staging"),
        ];
        let inputs: BTreeMap<_, _> = typed
            .into_iter()
            .map(|(field, value, example)| {
                let value = value.clone();
                let input = cx.new(|cx| InputState::new(window, cx).placeholder(example).default_value(value));
                (field, input)
            })
            .collect();
        if cluster.is_none()
            && let Some(name) = inputs.get("name")
        {
            name.update(cx, |name, cx| name.focus(window, cx));
        }
        let secrets = Query::new(fetch::secrets(cx), cx);
        let mut subscriptions = vec![cx.observe(&secrets, |_, _, cx| cx.notify())];
        for input in inputs.values() {
            subscriptions.push(cx.subscribe(input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refused = None;
                    cx.notify();
                }
            }));
        }
        Self {
            cluster,
            on_saved,
            inputs,
            secret: draft.secret,
            secrets,
            tried: false,
            refused: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn draft(&self, cx: &App) -> Draft {
        let line = |field| {
            let input: Option<&Entity<InputState>> = self.inputs.get(field);
            input
                .map(|input| input.read(cx).value().to_string())
                .unwrap_or_default()
        };
        Draft {
            name: line("name"),
            secret: self.secret.clone(),
            context: line("context"),
            default: line("default"),
            namespaces: line("namespaces"),
        }
    }

    fn choose(&mut self, secret: &str, cx: &mut Context<Self>) {
        self.secret = secret.to_owned();
        self.refused = None;
        cx.notify();
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        self.tried = true;
        cx.notify();
        if !draft.errors().is_empty() {
            return;
        }
        let id = self.cluster.as_ref().map(|c| c.id.clone());
        let done = if id.is_some() { "is saved." } else { "is added." };
        let body = draft.request();
        self.act_or(
            "save",
            move |api| match id {
                Some(id) => api.update_cluster(&id, &body),
                None => api.create_cluster(&body),
            },
            move |this, cluster: Cluster, window, cx| {
                close_dialog(window, cx);
                touch([Family::Gitops], cx);
                if let Some(on_saved) = this.on_saved.clone() {
                    on_saved(&cluster, window, cx);
                }
                let words = reached(&cluster, done);
                if cluster.status == ClusterStatus::Connected {
                    toast::ok(words, window, cx);
                } else {
                    toast::note(words, window, cx);
                }
            },
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &Names::table(FIELDS))),
            window,
            cx,
        );
    }

    fn error(&self, field: &str, cx: &App) -> Option<SharedString> {
        Refusal::of(self.refused.as_ref(), field).or_else(|| {
            let own = self.tried.then(|| self.draft(cx).errors().remove(field)).flatten();
            own.map(Into::into)
        })
    }

    fn line(&self, field: &'static str, label: &'static str, cx: &App) -> Field {
        let input = self.inputs.get(field).map(text_input);
        Field::new(label, div().children(input)).error(self.error(field, cx))
    }

    fn secret_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let pick = |name: &str, cx: &Context<Self>| {
            let (view, picked) = (cx.entity(), name.to_owned());
            Pick::new(name.to_owned(), move |_, cx| {
                view.update(cx, |this, cx| this.choose(&picked, cx));
            })
            .chosen(name == self.secret)
        };
        let names: Vec<String> = self
            .secrets
            .read(cx)
            .value()
            .into_iter()
            .flat_map(|all| all.iter().map(|s| s.name.clone()))
            .collect();
        let mut picks = Vec::new();
        // A name that is not stored any more stays what it is until another one is chosen.
        if !self.secret.is_empty() && !names.contains(&self.secret) {
            picks.push(pick(&self.secret, cx));
        }
        picks.extend(names.iter().map(|name| pick(name, cx)));
        let (view, secrets) = (cx.entity(), self.secrets.clone());
        picks.push(Pick::new("Store a kubeconfig…", move |window, cx| {
            let view = view.clone();
            // The name it had, or one after the cluster.
            let suggested = {
                let form = view.read(cx);
                let name = form.draft(cx).name;
                kubeconfig::secret_name(&form.secret, &name)
            };
            let stored = move |name: &str, cx: &mut App| view.update(cx, |this, cx| this.choose(name, cx));
            kubeconfig::open(suggested, secrets.clone(), Rc::new(stored), window, cx);
        }));
        let words = if self.secret.is_empty() {
            "Choose a secret".to_owned()
        } else {
            self.secret.clone()
        };
        Field::new("Kubeconfig", choice("secret", words, picks, false))
            .hint("A secret of this workspace. What is in it is never shown.")
            .error(self.error("secret", cx))
            .into_any_element()
    }
}

impl Render for ClusterForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut fields: Vec<AnyElement> = Refusal::whole(self.refused.as_ref(), cx).into_iter().collect();
        fields.push(self.line("name", "Name", cx).into_any_element());
        fields.push(self.secret_field(cx));
        fields.push(pair(
            self.line("context", "Context", cx)
                .optional()
                .hint("Empty means the current one of the kubeconfig."),
            self.line("default", "Default namespace", cx)
                .optional()
                .hint("For applications that name none."),
        ));
        fields.push(
            self.line("namespaces", "Only these namespaces", cx)
                .optional()
                .hint("For an account that may not read the whole cluster. Empty means all of it.")
                .into_any_element(),
        );
        let words = if self.cluster.is_some() { "Save" } else { "Add" };
        dialog_body(
            form(fields),
            [
                button("cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("save", words)
                    .tooltip("Saves it and reaches the cluster with it")
                    .loading(self.work.is("save"))
                    .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                    .off(None),
            ],
        )
    }
}
