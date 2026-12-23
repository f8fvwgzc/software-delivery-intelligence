//! Giving an identity permissions for a while. They end by themselves.

use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::checkbox::Checkbox;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{GrantPermissionRequest, Identity};
use sdi_ui::parts::{Field, Off as _, button, close_dialog, dialog_body, form, primary, segmented};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Query, Work, Working, toast};

use crate::rows::refused;

/// Every permission a step may ask for (CONTRACT.md §5.3), and what it allows.
const PERMISSIONS: [(&str, &str); 16] = [
    ("repository:read", "Read repositories"),
    ("repository:write", "Write to repositories"),
    ("repository:admin", "Change repository settings"),
    ("container:build", "Build images"),
    ("container:run", "Run containers"),
    ("registry:read", "Look images up"),
    ("pipeline:trigger", "Start pipelines"),
    ("environment:write", "Make temporary environments"),
    ("database:write", "Change databases"),
    ("cloud:write", "Change cloud resources"),
    ("secrets:write", "Change secrets"),
    ("cluster:read", "Read clusters"),
    ("cluster:write", "Change clusters"),
    ("deploy:development", "Deploy to development"),
    ("deploy:staging", "Deploy to staging"),
    ("deploy:production", "Deploy to production"),
];

/// How long, in minutes. The server takes at most a day.
const TIMES: [(i64, &str); 5] = [
    (15, "15 min"),
    (30, "30 min"),
    (60, "1 h"),
    (240, "4 h"),
    (1_440, "24 h"),
];

/// What a permission allows; one this app does not know is its own name.
pub fn may(permission: &str) -> SharedString {
    PERMISSIONS
        .iter()
        .find(|(known, _)| *known == permission)
        .map_or_else(|| permission.to_owned().into(), |(_, words)| (*words).into())
}

/// What can be given: everything the identity does not always hold.
fn open_ones(identity: &Identity) -> Vec<&'static str> {
    let holds = |one: &str| {
        identity
            .grants
            .iter()
            .any(|g| g.permission == one && g.expires_at.is_none())
    };
    PERMISSIONS
        .iter()
        .map(|(permission, _)| *permission)
        .filter(|one| !holds(one))
        .collect()
}

pub struct GrantForm {
    id: String,
    name: String,
    /// What can be given, and whether it is chosen.
    choices: Vec<(&'static str, bool)>,
    /// Which of [`TIMES`].
    time: usize,
    identities: Entity<Query<Vec<Identity>>>,
    error: Option<SharedString>,
    work: Work,
}

impl Working for GrantForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl GrantForm {
    pub fn new(identity: &Identity, identities: Entity<Query<Vec<Identity>>>) -> Self {
        Self {
            id: identity.id.clone(),
            name: identity.name.clone(),
            choices: open_ones(identity).into_iter().map(|one| (one, false)).collect(),
            time: 1,
            identities,
            error: None,
            work: Work::default(),
        }
    }

    fn give(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let chosen = self.choices.iter().filter(|(_, on)| *on);
        let body = GrantPermissionRequest {
            permissions: chosen.map(|(one, _)| (*one).to_owned()).collect(),
            ttl_minutes: TIMES.get(self.time).map(|(minutes, _)| *minutes),
        };
        let id = self.id.clone();
        self.error = None;
        self.act_or(
            "give",
            move |api| api.grant_permission(&id, &body),
            |this, changed, window, cx| {
                this.identities.update(cx, |query, cx| {
                    let Some(mut all) = query.value().map(|all| (**all).clone()) else {
                        return;
                    };
                    if let Some(old) = all.iter_mut().find(|one| one.id == changed.id) {
                        *old = changed;
                    }
                    query.put(all, cx);
                });
                close_dialog(window, cx);
                let time = TIMES.get(this.time).map_or("", |(_, words)| *words);
                toast::ok(format!("Given to {} for {time}", this.name), window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for GrantForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let view = cx.entity();
        let list = v_flex()
            .gap(dp(7.))
            .children(self.choices.iter().enumerate().map(|(ix, (permission, on))| {
                h_flex()
                    .gap(theme::SM)
                    .child(
                        div()
                            .flex_1()
                            .child(Checkbox::new(*permission).label(may(permission)).checked(*on).on_click(
                                cx.listener(move |this, on: &bool, _, cx| {
                                    if let Some(choice) = this.choices.get_mut(ix) {
                                        choice.1 = *on;
                                    }
                                    cx.notify();
                                }),
                            )),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(theme::CAPTION)
                            .font_family(theme::mono(cx))
                            .text_color(p.dim)
                            .child(*permission),
                    )
            }));
        let times = segmented(
            "grant-time",
            TIMES.map(|(_, words)| words),
            self.time,
            move |ix, _, cx| {
                view.update(cx, |this, cx| {
                    this.time = ix;
                    cx.notify();
                });
            },
        );
        let none = !self.choices.iter().any(|(_, on)| *on);
        let mut fields: Vec<AnyElement> = refused(&self.error, cx).into_iter().collect();
        fields.push(Field::new("It may", list).into_any_element());
        fields.push(
            Field::new("For", h_flex().child(times))
                .hint("Then it ends by itself. Every execution that runs as this identity can use it until then.")
                .into_any_element(),
        );
        dialog_body(
            form(fields),
            [
                button("grant-cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("grant-give", "Give")
                    .loading(self.work.is("give"))
                    .on_click(cx.listener(|this, _, window, cx| this.give(window, cx)))
                    .off(none.then(|| "Choose what it may do".into())),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use sdi_client::models::PermissionGrant;

    use super::*;

    #[test]
    fn what_is_always_held_is_not_offered() {
        let identity = Identity {
            grants: vec![
                PermissionGrant {
                    permission: "repository:read".into(),
                    expires_at: None,
                },
                PermissionGrant {
                    permission: "cluster:write".into(),
                    expires_at: Some(Utc::now()),
                },
            ],
            ..Default::default()
        };
        let open = open_ones(&identity);
        assert!(!open.contains(&"repository:read"));
        // It can be given again, for longer; and what nobody ever holds can be given at all.
        assert!(open.contains(&"cluster:write") && open.contains(&"repository:admin"));
    }

    #[test]
    fn an_unknown_permission_keeps_its_name() {
        assert_eq!(may("deploy:staging"), "Deploy to staging");
        assert_eq!(may("queue:write"), "queue:write");
    }
}
