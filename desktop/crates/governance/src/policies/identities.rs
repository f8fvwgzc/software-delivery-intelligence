//! The identities steps run as: what each may always do, and what it may do for a while.

use chrono::{DateTime, Utc};
use gpui::{AnyElement, AppContext as _, Context, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Identity, PermissionGrant, Role};
use sdi_ui::parts::{Frame, Off as _, Tag, Tone, button, empty, open_dialog, region_of};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{icons, needs, words};

use super::PoliciesView;
use super::grant::{GrantForm, may};
use crate::rows::{Setting, minute};

/// What it may always do, and what until some time; what has ended is neither.
fn split(grants: &[PermissionGrant], now: DateTime<Utc>) -> (Vec<&str>, Vec<(&str, DateTime<Utc>)>) {
    let always = grants.iter().filter(|g| g.expires_at.is_none());
    let mut timed: Vec<_> = grants
        .iter()
        .filter_map(|g| Some((g.permission.as_str(), g.expires_at.filter(|end| *end > now)?)))
        .collect();
    timed.sort_by_key(|(_, end)| *end);
    (always.map(|g| g.permission.as_str()).collect(), timed)
}

impl PoliciesView {
    pub(super) fn identities(&self, cx: &mut Context<Self>) -> AnyElement {
        region_of(
            &self.identities,
            4,
            |cx| {
                empty(
                    icons::user(),
                    "No identities",
                    "SDI makes them with the first execution.",
                    None,
                    cx,
                )
            },
            cx,
            |identities, cx| {
                let rows: Vec<AnyElement> = identities.iter().map(|one| self.identity(one, cx)).collect();
                Frame::new("What steps run as")
                    .hint("A step that lacks a permission stops before it runs")
                    .flush()
                    .children(rows)
                    .into_any_element()
            },
        )
    }

    fn identity(&self, identity: &Identity, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let (always, timed) = split(&identity.grants, Utc::now());
        let words = if always.is_empty() {
            "Nothing always".to_owned()
        } else {
            always.iter().map(|one| may(one)).collect::<Vec<_>>().join(", ")
        };
        let timed = (!timed.is_empty()).then(|| {
            h_flex()
                .flex_wrap()
                .gap(theme::XS)
                .children(timed.into_iter().map(|(permission, end)| {
                    Tag::new(format!("{} until {}", may(permission), minute(end)))
                        .tone(Tone::Warn)
                        .tip(format!("{permission}, given until {}", words::when(end)))
                }))
        });
        let below = v_flex()
            .pt(dp(4.))
            .gap(dp(6.))
            .child(div().text_size(theme::CAPTION).text_color(p.ink).child(words))
            .children(timed);
        let give = {
            let (identity, query) = (identity.clone(), self.identities.clone());
            button(
                gpui::SharedString::from(format!("give-{}", identity.id)),
                "Give for a time…",
            )
            .on_click(move |_, window, cx| {
                let title = format!("Give {} a permission", identity.name);
                let view = cx.new(|_| GrantForm::new(&identity, query.clone()));
                open_dialog(title, dp(440.), view, window, cx);
            })
            .off(needs(Role::Approver, cx))
        };
        Setting::new(identity.name.clone())
            .text(identity.description.clone())
            .control(give)
            .below(Some(below.into_any_element()))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    #[test]
    fn what_has_ended_is_not_shown() {
        let now = Utc::now();
        let grant = |permission: &str, minutes: Option<i64>| PermissionGrant {
            permission: permission.into(),
            expires_at: minutes.map(|m| now + TimeDelta::minutes(m)),
        };
        let grants = [
            grant("cluster:read", None),
            grant("deploy:staging", Some(40)),
            grant("cluster:write", Some(10)),
            grant("cloud:write", Some(-1)),
        ];
        let (always, timed) = split(&grants, now);
        assert_eq!(always, ["cluster:read"]);
        assert_eq!(
            timed.iter().map(|(p, _)| *p).collect::<Vec<_>>(),
            ["cluster:write", "deploy:staging"]
        );
    }
}
