//! Adds, changes or deletes a registry. Credentials are never typed here: a registry names the
//! secrets that hold them.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::h_flex;
use gpui_component::input::{InputEvent, InputState};
use sdi_client::models::{Registry, SecretInfo};
use sdi_ui::parts::{
    Confirm, Field, Off as _, Pick, Tone, button, choice, close_dialog, confirm, dialog_body, form, ghost, note,
    open_dialog, primary, switch_row, text_input,
};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Family, Query, Work, Working, toast, touch};

use super::draft::{Draft, KINDS, auth_hint, auth_label, kind};
use crate::refusal::Refusal;
use crate::sheet::outdent;
use crate::{fetch, secret};

pub fn open(list: Entity<Query<Vec<Registry>>>, registry: Option<Registry>, window: &mut Window, cx: &mut App) {
    let title = match &registry {
        Some(registry) => format!("Edit {}", registry.name),
        None => "Add a registry".into(),
    };
    let view = cx.new(|cx| RegistryForm::new(list, registry, window, cx));
    open_dialog(title, dp(520.), view, window, cx);
}

struct RegistryForm {
    /// The list on the page, which is asked for again after a change: no event tells of one.
    list: Entity<Query<Vec<Registry>>>,
    registry: Option<Registry>,
    name: Entity<InputState>,
    host: Entity<InputState>,
    namespace: Entity<InputState>,
    chosen: Draft,
    secrets: Entity<Query<Vec<SecretInfo>>>,
    tried: bool,
    refused: Option<Refusal>,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for RegistryForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl RegistryForm {
    fn new(
        list: Entity<Query<Vec<Registry>>>,
        registry: Option<Registry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let chosen = registry.as_ref().map(Draft::of).unwrap_or_default();
        let of = kind(&chosen.kind);
        let input = |value: &str, placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            let value = value.to_owned();
            cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder(placeholder)
                    .default_value(value)
            })
        };
        let name = input(&chosen.name, "Production images", window, cx);
        let host = input(&chosen.host, of.host_example, window, cx);
        let namespace = input(&chosen.namespace, of.namespace_example, window, cx);
        if registry.is_none() {
            name.update(cx, |name, cx| name.focus(window, cx));
        }
        let secrets = Query::new(fetch::secrets(cx), cx);
        let mut subscriptions = vec![cx.observe(&secrets, |_, _, cx| cx.notify())];
        for input in [&name, &host, &namespace] {
            subscriptions.push(cx.subscribe(input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.refused = None;
                    cx.notify();
                }
            }));
        }
        Self {
            list,
            registry,
            name,
            host,
            namespace,
            chosen,
            secrets,
            tried: false,
            refused: None,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn draft(&self, cx: &App) -> Draft {
        Draft {
            name: self.name.read(cx).value().to_string(),
            host: self.host.read(cx).value().to_string(),
            namespace: self.namespace.read(cx).value().to_string(),
            ..self.chosen.clone()
        }
    }

    fn change(&mut self, change: impl FnOnce(&mut Draft), cx: &mut Context<Self>) {
        change(&mut self.chosen);
        self.refused = None;
        cx.notify();
    }

    fn set_kind(&mut self, to: &'static super::draft::Kind, window: &mut Window, cx: &mut Context<Self>) {
        let mut draft = self.draft(cx);
        draft.switch(to);
        self.host.update(cx, |host, cx| {
            host.set_value(draft.host.clone(), window, cx);
            host.set_placeholder(to.host_example, window, cx);
        });
        self.namespace
            .update(cx, |input, cx| input.set_placeholder(to.namespace_example, window, cx));
        self.change(|chosen| *chosen = draft, cx);
    }

    fn changed(&self, words: String, window: &mut Window, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| list.refetch(cx));
        // An environment shows where its images come from.
        touch([Family::Pipeline], cx);
        close_dialog(window, cx);
        toast::ok(words, window, cx);
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        self.tried = true;
        cx.notify();
        if !draft.errors().is_empty() {
            return;
        }
        let id = self.registry.as_ref().map(|r| r.id.clone());
        let (body, verb) = (draft.request(), if id.is_some() { "saved" } else { "added" });
        self.act_or(
            "save",
            move |api| match id {
                Some(id) => api.update_registry(&id, &body),
                None => api.create_registry(&body),
            },
            move |this, saved: Registry, window, cx| this.changed(format!("{} is {verb}", saved.name), window, cx),
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &Draft::names())),
            window,
            cx,
        );
    }

    fn ask_delete(&mut self, registry: &Registry, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Confirm::new(
            format!("Delete {}?", registry.name),
            "Environments that name it use the default registry from then on. The images there stay where they are.",
            "Delete",
        );
        let (view, registry) = (cx.weak_entity(), registry.clone());
        confirm(
            ask.danger(),
            move |window, cx| {
                view.update(cx, |view, cx| view.delete(&registry, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    fn delete(&mut self, registry: &Registry, window: &mut Window, cx: &mut Context<Self>) {
        let (id, name) = (registry.id.clone(), registry.name.clone());
        self.act_or(
            "delete",
            move |api| api.delete_registry(&id),
            move |this, _, window, cx| this.changed(format!("{name} is deleted"), window, cx),
            |this, error, _, _| this.refused = Some(Refusal::read(&error, &[])),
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

    fn kind_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let picks = KINDS
            .iter()
            .map(|k| {
                let view = cx.entity();
                Pick::new(k.label, move |window, cx| {
                    view.update(cx, |this, cx| this.set_kind(k, window, cx));
                })
                .chosen(k.kind == self.chosen.kind)
            })
            .collect();
        Field::new("Kind", choice("kind", kind(&self.chosen.kind).label, picks, false))
            .error(self.error("kind", cx))
            .into_any_element()
    }

    fn auth_field(&self, cx: &mut Context<Self>) -> AnyElement {
        let ways = kind(&self.chosen.kind).auth;
        let picks = ways
            .iter()
            .map(|way| {
                let view = cx.entity();
                Pick::new(auth_label(way), move |_, cx| {
                    view.update(cx, |this, cx| this.change(|d| d.auth = (*way).into(), cx));
                })
                .chosen(*way == self.chosen.auth)
            })
            .collect();
        let control = choice("auth", auth_label(&self.chosen.auth), picks, ways.len() < 2);
        Field::new("Signs in with", control)
            .hint(auth_hint(&self.chosen.auth))
            .error(self.error("auth", cx))
            .into_any_element()
    }

    fn secret_fields(&self, cx: &mut Context<Self>) -> [AnyElement; 2] {
        let user = secret::secret_choice(
            "username-secret",
            &self.chosen.username_secret,
            false,
            &self.secrets,
            |this: &mut Self, name, cx| this.change(|d| d.username_secret = name.to_string(), cx),
            cx,
        );
        let password = secret::secret_choice(
            "password-secret",
            &self.chosen.password_secret,
            false,
            &self.secrets,
            |this: &mut Self, name, cx| this.change(|d| d.password_secret = name.to_string(), cx),
            cx,
        );
        [
            Field::new("User", user)
                .error(self.error("usernameSecret", cx))
                .into_any_element(),
            Field::new("Password or token", password)
                .error(self.error("passwordSecret", cx))
                .into_any_element(),
        ]
    }

    fn delete_button(&self, registry: &Registry, cx: &mut Context<Self>) -> AnyElement {
        let why = registry
            .is_default
            .then(|| "This is the default. Make another registry the default first.".into());
        let asked = registry.clone();
        let delete = ghost("delete", "Delete")
            .loading(self.work.is("delete"))
            .on_click(cx.listener(move |this, _, window, cx| this.ask_delete(&asked, window, cx)))
            .off(why);
        // At the other end of the row, away from what saves.
        h_flex().flex_1().child(delete).into_any_element()
    }
}

impl Render for RegistryForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let was_default = self.registry.as_ref().is_some_and(|r| r.is_default);
        let view = cx.entity();
        let pair = |left: AnyElement, right: AnyElement| {
            h_flex()
                .w_full()
                .items_start()
                .gap(theme::LG)
                .child(div().flex_1().min_w_0().child(left))
                .child(div().flex_1().min_w_0().child(right))
                .into_any_element()
        };
        let whole = self.refused.as_ref().filter(|r| r.field.is_none());
        let mut fields = Vec::new();
        if let Some(refusal) = whole {
            fields.push(note(Tone::Bad, refusal.message.clone(), None, cx));
        }
        let name = Field::new("Name", text_input(&self.name)).error(self.error("name", cx));
        fields.push(pair(name.into_any_element(), self.kind_field(cx)));
        let host = Field::new("Host", text_input(&self.host)).error(self.error("host", cx));
        let namespace = Field::new("Images go under", text_input(&self.namespace)).error(self.error("namespace", cx));
        fields.push(pair(host.into_any_element(), namespace.into_any_element()));
        fields.push(self.auth_field(cx));
        if self.chosen.auth == "secret" {
            let [user, password] = self.secret_fields(cx);
            fields.push(pair(user, password));
        }
        let about_default = if was_default {
            "Make another registry the default to change this."
        } else {
            "Images of every project go here unless an environment names another one."
        };
        let default = switch_row(
            "is-default",
            "Default",
            about_default,
            self.chosen.is_default,
            was_default,
            move |on, _, cx| view.update(cx, |this, cx| this.change(|d| d.is_default = on, cx)),
            cx,
        );
        fields.push(outdent(default).into_any_element());
        let buttons = [
            self.registry
                .clone()
                .map_or_else(|| div().flex_1().into_any_element(), |r| self.delete_button(&r, cx)),
            button("cancel", "Cancel")
                .ghost()
                .on_click(|_, window, cx| close_dialog(window, cx))
                .into_any_element(),
            primary("save", if self.registry.is_some() { "Save" } else { "Add" })
                .loading(self.work.is("save"))
                .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                .into_any_element(),
        ];
        dialog_body(form(fields), buttons)
    }
}
