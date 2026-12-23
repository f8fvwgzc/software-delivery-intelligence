//! Secrets: what the pipelines sign in with. Names and what they are for; a value goes in once and
//! never comes back.

use gpui::{AnyElement, App, Context, IntoElement, Render, SharedString, Window};
use sdi_client::models::{Role, SecretInfo};
use sdi_ui::parts::{
    Col, Confirm, Frame, Page, Person, Pick, Table, TableRow, cell, confirm, empty, icon_button, menu_button,
    placeholder, primary, region_of,
};
use sdi_ui::secret::{Secrets, secrets, store};
use sdi_ui::{Query, Work, Working, app, can, icons, toast, words};

use crate::workspace;

pub struct SecretsView {
    /// Only asked for by an admin: nobody else may even read the names.
    secrets: Option<Secrets>,
    work: Work,
}

impl Working for SecretsView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl SecretsView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            secrets: None,
            work: Work::default(),
        };
        this.ask(cx);
        cx.observe(&app(cx), |this, _, cx| {
            this.ask(cx);
            cx.notify();
        })
        .detach();
        this
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        if self.secrets.is_some() || !can(Role::Admin, cx) {
            return;
        }
        let secrets = Query::new(secrets(cx), cx);
        cx.observe(&secrets, |_, _, cx| cx.notify()).detach();
        self.secrets = Some(secrets);
    }

    fn delete(&mut self, name: String, window: &mut Window, cx: &mut Context<Self>) {
        let (id, gone) = (workspace(cx), name.clone());
        self.act(
            format!("delete/{name}"),
            move |api| api.delete_secret(&id, &gone),
            move |this, _, window, cx| {
                if let Some(secrets) = &this.secrets {
                    secrets.update(cx, |query, cx| query.refetch(cx));
                }
                toast::ok(format!("{name} is deleted"), window, cx);
            },
            window,
            cx,
        );
    }

    fn table(&self, secrets: &Secrets, all: &[SecretInfo], cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 6] = [
            Col::flex("Name", 1.),
            Col::flex("What it is for", 1.6),
            Col::fixed("Ends in", 60.),
            Col::fixed("Stored by", 110.),
            Col::fixed("Stored", 90.),
            Col::fixed("", 28.),
        ];
        let rows = all.iter().map(|secret| {
            let view = cx.entity();
            let about = secret.description.clone().unwrap_or_default();
            let hint = secret.hint.as_deref().unwrap_or_default().trim_start_matches('…');
            let replace = {
                let (secrets, secret) = (secrets.clone(), secret.clone());
                move |window: &mut Window, cx: &mut App| store(&secrets, Some(&secret), |_, _, _| (), window, cx)
            };
            let delete = {
                let name = secret.name.clone();
                move |window: &mut Window, cx: &mut App| {
                    let (view, gone) = (view.clone(), name.clone());
                    confirm(
                        Confirm::new(
                            format!("Delete {name}?"),
                            "Whatever names it, a registry or an environment, fails until a secret with this name is \
                             stored again.",
                            "Delete",
                        )
                        .danger(),
                        move |window, cx| view.update(cx, |this, cx| this.delete(gone.clone(), window, cx)),
                        window,
                        cx,
                    );
                }
            };
            let busy = self.work.is(&format!("delete/{}", secret.name));
            let menu = menu_button(
                icon_button(
                    SharedString::from(format!("secret-{}", secret.name)),
                    icons::more(),
                    "Replace or delete",
                )
                .loading(busy),
                vec![
                    Pick::new("Replace…", replace.clone()),
                    Pick::new("Delete…", delete).danger(),
                ],
            );
            TableRow::new([
                cell::mono(secret.name.clone(), cx),
                cell::dim(words::or_none(&about), cx),
                if hint.is_empty() {
                    cell::dim(words::NONE, cx)
                } else {
                    cell::mono(hint.to_owned(), cx)
                },
                Person::new(secret.updated_by.clone().unwrap_or_default()).into_any_element(),
                cell::ago(secret.updated_at, cx),
                menu,
            ])
            .on_click(move |_, window, cx| replace(window, cx))
        });
        Frame::new("")
            .flush()
            .child(Table::new("secrets", COLS).rows(rows.collect::<Vec<_>>()))
            .foot("Every use of a secret is in the audit trail.")
            .into_any_element()
    }
}

impl Render for SecretsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::new("Secrets");
        let Some(secrets) = self.secrets.clone() else {
            return page.child(placeholder(empty(
                icons::secrets(),
                "Only for admins",
                "Even the names of secrets are only shown to the admins of this workspace.",
                None,
                cx,
            )));
        };
        let new = |id: &'static str| {
            let secrets = secrets.clone();
            primary(id, "Store a secret").on_click(move |_, window, cx| store(&secrets, None, |_, _, _| (), window, cx))
        };
        let (add, first) = (new("store"), new("store-first"));
        let list = region_of(
            &secrets,
            5,
            |cx| {
                empty(
                    icons::secrets(),
                    "No secrets yet",
                    "Tokens and passwords that registries and environments sign in with.",
                    Some(first.into_any_element()),
                    cx,
                )
            },
            cx,
            |all, cx| self.table(&secrets, all, cx),
        );
        let any = secrets.read(cx).value().is_some_and(|all| !all.is_empty());
        let page = page.child(list);
        if any { page.action(add) } else { page }
    }
}
