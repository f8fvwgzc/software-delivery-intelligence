//! One stage in a sheet: what runs there, what can be done about it, how it is set up, and what was
//! deployed to it last.

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Subscription, Window, div,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::{WindowExt as _, h_flex, v_flex};
use sdi_client::models::{Application, DeliveryPipeline, DeploymentRun, Environment, PipelineStage, Registry, Role};
use sdi_ui::parts::{Confirm, Facts, ListRow, Off as _, Shape, button, cell, confirm, open_sheet, open_url, region};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Query, Work, Working, needs, toast, touch};

use super::promote::{blocked, key};
use super::rollback;
use super::stages::next_action;
use crate::environment::{self, deployers};
use crate::labels::{host_of, is_rollback, live_since, registry_path, run_status, stage_status, web_url};
use crate::sheet::{nothing, part};
use crate::{fetch, run};

/// Runs of the stage that are listed; the page has them all.
const RUNS: i64 = 8;

pub fn open(project: &SharedString, id: &str, name: &str, window: &mut Window, cx: &mut App) {
    let (project, id) = (project.clone(), id.to_owned());
    let view = cx.new(|cx| Stage::new(project, id, cx));
    open_sheet(name.to_owned(), dp(460.), view, window, cx);
}

struct Stage {
    project: SharedString,
    id: String,
    pipeline: Entity<Query<DeliveryPipeline>>,
    runs: Entity<Query<Vec<DeploymentRun>>>,
    registries: Entity<Query<Vec<Registry>>>,
    applications: Entity<Query<Vec<Application>>>,
    /// Also the settings of the deployer are listed.
    all_settings: bool,
    work: Work,
    _subscriptions: Vec<Subscription>,
}

impl Working for Stage {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// `.sdi.yml` is the source of an environment that the repository declares.
fn is_declared(environment: &Environment) -> bool {
    environment.source == "config"
}

/// What an environment is told, as short facts: a setting that is not set has nothing to say.
fn settings(environment: &Environment) -> Vec<(&'static str, String)> {
    deployers::in_use(&environment.kind, &environment.config)
        // An id says nothing to a person; the sheet looks its name up.
        .filter(|setting| !matches!(setting.control, deployers::Control::Application))
        .filter_map(|setting| {
            let value = environment.config.get(setting.key).filter(|v| !v.is_empty())?;
            Some((setting.label, deployers::value_label(setting, value)))
        })
        .collect()
}

impl Stage {
    fn new(project: SharedString, id: String, cx: &mut Context<Self>) -> Self {
        let pipeline = Query::new(fetch::pipeline(&project), cx);
        let runs = Query::new(fetch::runs_of(&project, &id, RUNS), cx);
        let registries = Query::new(fetch::registries(), cx);
        let applications = Query::new(fetch::applications(&project), cx);
        let subscriptions = vec![
            cx.observe(&pipeline, |_, _, cx| cx.notify()),
            cx.observe(&runs, |_, _, cx| cx.notify()),
            cx.observe(&registries, |_, _, cx| cx.notify()),
            cx.observe(&applications, |_, _, cx| cx.notify()),
        ];
        Self {
            project,
            id,
            pipeline,
            runs,
            registries,
            applications,
            all_settings: false,
            work: Work::default(),
            _subscriptions: subscriptions,
        }
    }

    fn ask_delete(&mut self, environment: &Environment, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Confirm::new(
            format!("Delete {}?", environment.name),
            "The stage leaves the pipeline and releases go around it. Its past deployments stay in the history, and \
             what runs there now keeps running: nothing is undeployed.",
            "Delete",
        );
        let (view, environment) = (cx.weak_entity(), environment.clone());
        confirm(
            ask.danger(),
            move |window, cx| {
                view.update(cx, |view, cx| view.delete(&environment, window, cx)).ok();
            },
            window,
            cx,
        );
    }

    fn delete(&mut self, environment: &Environment, window: &mut Window, cx: &mut Context<Self>) {
        let (id, name) = (environment.id.clone(), environment.name.clone());
        self.act(
            "delete",
            move |api| api.delete_environment(&id),
            move |_, _, window, cx| {
                touch([Family::Pipeline], cx);
                window.close_sheet(cx);
                toast::ok(format!("{name} is no longer part of the pipeline"), window, cx);
            },
            window,
            cx,
        );
    }

    /// What runs, and what can be done about it.
    fn now(&self, stage: &PipelineStage, cx: &mut Context<Self>) -> AnyElement {
        let version = stage.current.as_ref().map(|release| {
            div()
                .text_size(theme::TITLE)
                .font_weight(FontWeight::SEMIBOLD)
                .child(release.version.clone())
        });
        let since = live_since(stage).map(|at| {
            h_flex()
                .gap(dp(4.))
                .text_color(palette(cx).dim)
                .child("deployed")
                .child(cell::ago(at, cx))
        });
        let next = next_action(true, stage, self.work.is(&key(stage)), cx);
        let nothing = || "Nothing was deployed here yet.".into();
        let back_off = needs(Role::Approver, cx)
            .or_else(|| stage.current.is_none().then(nothing))
            .or_else(|| blocked(stage));
        let (project, opened) = (self.project.clone(), stage.clone());
        let back = button("roll-back", "Roll back")
            .on_click(move |_, window, cx| rollback::open(&project, &opened, window, cx))
            .off(back_off);
        v_flex()
            .gap(theme::MD)
            .child(
                h_flex()
                    .gap(theme::MD)
                    .children(version)
                    .child(stage_status(stage))
                    .children(since),
            )
            .child(h_flex().gap(theme::SM).children(next).child(back))
            .into_any_element()
    }

    fn facts(&self, environment: &Environment, cx: &mut Context<Self>) -> AnyElement {
        let address = environment.url.as_deref().map(|url| match web_url(Some(url)) {
            Some(url) => open_url(url.to_owned(), host_of(url).to_owned(), cx),
            None => cell::text(url.to_owned()),
        });
        let registries = self.registries.read(cx).value().cloned().unwrap_or_default();
        let registry = match &environment.registry_id {
            Some(id) => registries.iter().find(|r| r.id == *id),
            None => registries.iter().find(|r| r.is_default),
        };
        let applications = self.applications.read(cx).value().cloned().unwrap_or_default();
        let application = environment.config.get("application");
        let application = application.and_then(|id| applications.iter().find(|a| a.id == *id));
        let rules = match (environment.protected, environment.auto_promote) {
            (true, true) => "Promotes by itself, then waits for an approval",
            (true, false) => "Waits for an approval",
            (false, true) => "Promotes by itself",
            (false, false) => "Promoted by hand",
        };
        let mut facts = Facts::new()
            .label_width(dp(150.))
            .maybe("Address", address)
            .maybe("Health check", environment.health_path.clone().map(cell::text))
            .text("Releases", rules)
            .maybe("Images from", registry.map(|r| cell::text(registry_path(r))))
            .text("Deployer", deployers::label(&environment.kind))
            .maybe("Application", application.map(|a| cell::text(a.name.clone())));
        if self.all_settings {
            for (name, value) in settings(environment) {
                facts = facts.text(name, value);
            }
        }
        facts.into_any_element()
    }

    fn history(&self, cx: &mut Context<Self>) -> AnyElement {
        region(&self.runs, Shape::Rows(3), cx, |runs, cx| {
            if runs.is_empty() {
                return nothing("Nothing was deployed here yet.", cx);
            }
            ListRow::list(runs.iter().enumerate().map(|(ix, item)| {
                let opened = item.clone();
                let title = if is_rollback(item) {
                    format!("Back to {}", item.release_version)
                } else {
                    item.release_version.clone()
                };
                let at = h_flex().w(dp(80.)).justify_end().child(cell::ago(item.created_at, cx));
                ListRow::new(SharedString::from(format!("stage-run-{}", item.id)), title)
                    .first(ix == 0)
                    .trail(h_flex().w(dp(150.)).child(run_status(item)))
                    .trail(at)
                    .on_click(move |_, window, cx| run::open(&opened, window, cx))
            }))
        })
    }

    /// How it can be changed, and the settings nobody needs every day.
    fn foot(&self, environment: &Environment, cx: &mut Context<Self>) -> AnyElement {
        let words = if self.all_settings {
            "Fewer settings"
        } else {
            "All settings"
        };
        let more = (!settings(environment).is_empty()).then(|| {
            button("settings", words)
                .ghost()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.all_settings = !this.all_settings;
                    cx.notify();
                }))
        });
        if is_declared(environment) {
            return h_flex()
                .gap(theme::MD)
                .child(
                    div()
                        .flex_1()
                        .text_color(palette(cx).dim)
                        .child("Written in .sdi.yml: change it there and commit."),
                )
                .children(more)
                .into_any_element();
        }
        let (project, edited, deleted) = (self.project.clone(), environment.clone(), environment.clone());
        let off = needs(Role::Admin, cx);
        h_flex()
            .gap(theme::SM)
            .child(
                button("edit", "Edit")
                    .on_click(move |_, window, cx| environment::open(&project, Some(edited.clone()), window, cx))
                    .off(off.clone()),
            )
            .child(
                button("delete", "Delete")
                    .loading(self.work.is("delete"))
                    .on_click(cx.listener(move |this, _, window, cx| this.ask_delete(&deleted, window, cx)))
                    .off(off),
            )
            .child(div().flex_1())
            .children(more)
            .into_any_element()
    }
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.id.clone();
        region(&self.pipeline, Shape::Text(8), cx, |pipeline, cx| {
            let Some(stage) = pipeline.stages.iter().find(|s| s.environment.id == id) else {
                return div()
                    .text_color(palette(cx).dim)
                    .child("This environment is gone.")
                    .into_any_element();
            };
            v_flex()
                .w_full()
                .pb(theme::XL)
                .gap(theme::XL)
                .text_size(theme::BODY)
                .child(self.now(stage, cx))
                .child(self.facts(&stage.environment, cx))
                .child(self.foot(&stage.environment, cx))
                .child(part("Last deployments", None, self.history(cx), cx))
                .into_any_element()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_set_is_a_fact() {
        let environment = Environment {
            kind: "gitops_flux".into(),
            config: [("path", "a.yaml"), ("mode", "commit"), ("branch", ""), ("other", "x")]
                .map(|(k, v)| (k.to_owned(), v.to_owned()))
                .into(),
            ..Default::default()
        };
        assert_eq!(
            settings(&environment),
            [("File", "a.yaml".to_owned()), ("How", "Commit".to_owned())]
        );
    }
}
