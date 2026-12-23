//! One resource in a sheet: what a sync would change in it, and both sides as a whole.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, ClipboardItem, Context, Entity, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div, relative,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Application, ApplicationDiff, HealthStatus, ResourceDiff, ResourceStatus, SyncStatus};
use sdi_ui::parts::{CodeView, PatchView, Shape, Tag, cell, ghost, open_sheet, region, tabs};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Query, toast};

use super::grouping::Key;
use crate::{fetch, labels};

/// The height of a sheet that is not the patch.
const REST: f32 = 165.;

pub fn open(application: Entity<Query<Application>>, id: &str, key: Key, window: &mut Window, cx: &mut App) {
    let title = format!("{} {}", key.kind, key.name);
    let view = cx.new(|cx| ResourceSheet::new(application, id, key, window, cx));
    open_sheet(title, dp(700.), view, window, cx);
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Changes,
    Git,
    Cluster,
}

const SIDES: [(Side, &str); 3] = [
    (Side::Changes, "What a sync changes"),
    (Side::Git, "In Git"),
    (Side::Cluster, "In the cluster"),
];

/// What is under the tabs.
enum Body {
    Patch(Entity<PatchView>),
    Code(Entity<CodeView>, SharedString),
    Words(&'static str),
}

struct ResourceSheet {
    application: Entity<Query<Application>>,
    diff: Entity<Query<ApplicationDiff>>,
    key: Key,
    side: Side,
    body: Body,
    _subscriptions: Vec<Subscription>,
}

/// What to say where there is no text to show, or the text.
fn text_of(diff: Option<&ResourceDiff>, side: Side) -> Result<&str, &'static str> {
    let Some(diff) = diff else {
        return Err("The comparison does not have this resource yet. Refresh the application, then open it again.");
    };
    let side_text = |text: &'_ Option<String>| text.as_deref().is_some_and(|t| !t.trim().is_empty());
    match side {
        Side::Changes => match (side_text(&diff.live), side_text(&diff.target)) {
            (false, false) => Err("Neither Git nor the cluster has it any more."),
            _ if diff.sync_status == SyncStatus::Synced => {
                Err("Nothing. The cluster has it as Git says, apart from what Kubernetes fills in itself.")
            }
            _ => Ok(""),
        },
        Side::Git => diff
            .target
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .ok_or("It is not in Git any more. A sync that prunes deletes it from the cluster."),
        Side::Cluster => diff
            .live
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .ok_or("It is not in the cluster yet. A sync creates it."),
    }
}

impl ResourceSheet {
    fn new(
        application: Entity<Query<Application>>,
        id: &str,
        key: Key,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let diff = Query::new(fetch::diff(id), cx);
        let subscriptions = vec![
            cx.observe(&application, |_, _, cx| cx.notify()),
            cx.observe_in(&diff, window, |this, _, window, cx| this.build(window, cx)),
        ];
        let mut this = Self {
            application,
            diff,
            key,
            side: Side::Changes,
            body: Body::Words(""),
            _subscriptions: subscriptions,
        };
        // Where nothing differs, what it is says more than what changes.
        if this.resource(cx).is_some_and(|r| r.sync_status == SyncStatus::Synced) {
            this.side = Side::Git;
        }
        this.build(window, cx);
        this
    }

    fn resource(&self, cx: &App) -> Option<ResourceStatus> {
        let application = self.application.read(cx).value()?;
        application.resources.iter().find(|r| Key::of(r) == self.key).cloned()
    }

    /// Makes what the chosen side shows, once for each answer.
    fn build(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = self.diff.read(cx).value().cloned();
        let diff = answer
            .as_ref()
            .and_then(|all| all.resources.iter().find(|d| Key::of_diff(d) == self.key));
        self.body = match (text_of(diff, self.side), diff) {
            (Err(words), _) => Body::Words(words),
            (Ok(_), Some(diff)) if self.side == Side::Changes => {
                let room = f32::from(window.viewport_size().height) / theme::zoom(cx) - REST;
                let path = format!("{}/{}.yaml", self.key.kind.to_lowercase(), self.key.name);
                let (live, target) = (diff.live.as_deref(), diff.target.as_deref());
                let max = dp(room.max(200.));
                match PatchView::between(&path, live.unwrap_or_default(), target.unwrap_or_default(), max, cx) {
                    Some(patch) => Body::Patch(patch),
                    None => Body::Words("Nothing that can be seen: only masked values differ."),
                }
            }
            (Ok(text), _) => {
                let text = SharedString::from(text.trim_end().to_owned());
                Body::Code(CodeView::new(text.clone(), "yaml", window, cx), text)
            }
        };
        cx.notify();
    }

    fn head(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = palette(cx);
        let resource = self.resource(cx)?;
        let version = if resource.group.is_empty() {
            resource.version.clone()
        } else {
            format!("{}/{}", resource.group, resource.version)
        };
        let place = match resource.namespace.as_deref().filter(|n| !n.is_empty()) {
            Some(namespace) => format!("in {namespace}"),
            None => "for the whole cluster".into(),
        };
        // Not in the cluster is one fact: the comparison says it.
        let missing = resource.sync_status == SyncStatus::Missing;
        let health = resource
            .health_status
            .filter(|health| !(missing && *health == HealthStatus::Missing));
        let line = h_flex()
            .w_full()
            .min_w_0()
            .flex_wrap()
            .gap_x(theme::LG)
            .gap_y(theme::XS)
            .text_size(theme::CAPTION)
            .text_color(p.dim)
            .when(!resource.hook, |s| s.child(labels::sync(resource.sync_status)))
            .children(health.map(|health| labels::health(health, None)))
            .children(resource.hook.then(|| Tag::new("Hook")))
            .child(cell::mono(version, cx))
            .child(place)
            .when(resource.sync_wave != 0, |s| {
                s.child(format!("in wave {} of a sync", resource.sync_wave))
            });
        let message = resource.health_message.filter(|m| !m.trim().is_empty()).map(|words| {
            div()
                .w_full()
                .text_size(theme::BODY)
                .line_height(relative(1.5))
                .child(words)
        });
        Some(
            v_flex()
                .w_full()
                .flex_none()
                .gap(theme::SM)
                .child(line)
                .children(message)
                .into_any_element(),
        )
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        match &self.body {
            Body::Words(words) => div()
                .text_size(theme::BODY)
                .text_color(p.dim)
                .child(*words)
                .into_any_element(),
            Body::Code(code, _) => code.clone().into_any_element(),
            Body::Patch(patch) => patch.clone().into_any_element(),
        }
    }
}

impl Render for ResourceSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let view = cx.entity();
        let selected = SIDES
            .iter()
            .position(|(side, _)| *side == self.side)
            .unwrap_or_default();
        let bar = tabs(
            "sides",
            SIDES.map(|(_, name)| (name, None)),
            selected,
            move |ix, window, cx| {
                view.update(cx, |this, cx| {
                    this.side = SIDES[ix].0;
                    this.build(window, cx);
                });
            },
            cx,
        );
        let aside = match &self.body {
            Body::Code(_, text) => {
                let text = text.to_string();
                let copy = ghost("copy", "Copy").on_click(move |_, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    toast::ok("Copied", window, cx);
                });
                Some(copy.into_any_element())
            }
            _ => None,
        };
        let masked = self.key.kind == "Secret" && !matches!(self.body, Body::Words(_));
        let content = region(&self.diff, Shape::Text(8), cx, |_, cx| self.body(cx));
        v_flex()
            .size_full()
            .pb(theme::LG)
            .gap(theme::MD)
            .children(self.head(cx))
            .child(
                h_flex()
                    .w_full()
                    .flex_none()
                    .justify_between()
                    .child(bar)
                    .children(aside),
            )
            .when(masked, |s| {
                s.child(
                    div()
                        .flex_none()
                        .text_size(theme::CAPTION)
                        .text_color(p.dim)
                        .child("The values are masked on both sides."),
                )
            })
            .child(div().flex_1().min_h_0().w_full().child(content))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diff(sync: SyncStatus, live: Option<&str>, target: Option<&str>) -> ResourceDiff {
        ResourceDiff {
            sync_status: sync,
            live: live.map(Into::into),
            target: target.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn each_side_has_its_text_or_says_why_not() {
        let changed = diff(SyncStatus::OutOfSync, Some("a: 1"), Some("a: 2"));
        assert_eq!(text_of(Some(&changed), Side::Git), Ok("a: 2"));
        assert_eq!(text_of(Some(&changed), Side::Cluster), Ok("a: 1"));
        assert!(text_of(Some(&changed), Side::Changes).is_ok());
        let new = diff(SyncStatus::Missing, None, Some("a: 2"));
        assert!(text_of(Some(&new), Side::Cluster).is_err_and(|words| words.contains("creates")));
        assert!(text_of(Some(&new), Side::Changes).is_ok());
        let gone = diff(SyncStatus::Extraneous, Some("a: 1"), None);
        assert!(text_of(Some(&gone), Side::Git).is_err_and(|words| words.contains("prunes")));
        let same = diff(SyncStatus::Synced, Some("a: 1"), Some("a: 1"));
        assert!(text_of(Some(&same), Side::Changes).is_err());
        assert!(text_of(None, Side::Git).is_err());
    }
}
