//! General: this app's own preferences, and what the workspace has decided for everyone in it.
//! Every row changes at once, by itself; there is no form that has to be saved.

mod app;
mod model;
mod model_forms;
mod pulls;
mod ranking;

use gpui::{AnyElement, App, Context, Entity, Global, IntoElement, Render, SharedString, Window};
use sdi_client::models::{
    DataControls, IntelligenceSettingsPatch, IntelligenceStats, KnowledgeSettingsPatch, ReasonerTest, Role, Settings,
    UpdateSettingsRequest,
};
use sdi_ui::parts::{Page, Width, stack, tabs};
use sdi_ui::{Family, Fetch, Query, Route, Work, Working, go, needs};

use crate::{data, rows};

/// The parts of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Part {
    #[default]
    App,
    Pulls,
    Model,
    Ranking,
}

impl Part {
    const ALL: [Self; 4] = [Self::App, Self::Pulls, Self::Model, Self::Ranking];

    fn label(self) -> &'static str {
        match self {
            Self::App => "This app",
            Self::Pulls => "Pull requests",
            Self::Model => "Language model",
            Self::Ranking => "Ranking and scans",
        }
    }
}

/// The part that was open last: it is open again when the page is.
struct Last(Part);

impl Global for Last {}

/// Opens the settings at one part.
pub fn show(part: Part, cx: &mut App) {
    cx.set_global(Last(part));
    go(Route::Settings, cx);
}

pub struct SettingsView {
    part: Part,
    settings: Entity<Query<Settings>>,
    controls: Entity<Query<DataControls>>,
    stats: Entity<Query<IntelligenceStats>>,
    /// What the last test of the model said.
    tested: Option<ReasonerTest>,
    work: Work,
}

impl Working for SettingsView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl SettingsView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let settings = Query::new(Fetch::new("settings", |api| api.get_settings()), cx);
        let controls = Query::new(data::controls(cx), cx);
        let stats = Query::new(
            Fetch::new("stats/intelligence", |api| api.intelligence_stats()).on([Family::Proposals]),
            cx,
        );
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        cx.observe(&controls, |_, _, cx| cx.notify()).detach();
        cx.observe(&stats, |_, _, cx| cx.notify()).detach();
        cx.observe(&sdi_ui::app(cx), |_, _, cx| cx.notify()).detach();
        Self {
            part: cx.try_global::<Last>().map_or(Part::default(), |last| last.0),
            settings,
            controls,
            stats,
            tested: None,
            work: Work::default(),
        }
    }

    /// Why a setting cannot be changed now: the role, or its last change is still under way.
    fn why(&self, key: &str, cx: &App) -> Option<SharedString> {
        needs(Role::Admin, cx).or_else(|| self.work.is(key).then(|| "Saving…".into()))
    }

    fn change(&mut self, key: &'static str, body: UpdateSettingsRequest, window: &mut Window, cx: &mut Context<Self>) {
        self.act(
            key,
            move |api| api.update_settings(&body),
            |this, settings, _, cx| this.settings.update(cx, |query, cx| query.put(settings, cx)),
            window,
            cx,
        );
    }

    fn change_automation(
        &mut self,
        key: &'static str,
        patch: IntelligenceSettingsPatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change(key, intelligence(patch), window, cx);
    }

    fn select(&mut self, part: Part, cx: &mut Context<Self>) {
        self.part = part;
        cx.set_global(Last(part));
        cx.notify();
    }
}

fn intelligence(patch: IntelligenceSettingsPatch) -> UpdateSettingsRequest {
    UpdateSettingsRequest {
        intelligence: Some(patch),
        knowledge: None,
    }
}

fn knowledge(patch: KnowledgeSettingsPatch) -> UpdateSettingsRequest {
    UpdateSettingsRequest {
        intelligence: None,
        knowledge: Some(patch),
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let selected = Part::ALL.iter().position(|part| *part == self.part).unwrap_or_default();
        let parts = tabs(
            "settings-parts",
            Part::ALL.map(|part| (part.label(), None)),
            selected,
            move |ix, _, cx| {
                if let Some(part) = Part::ALL.get(ix) {
                    view.update(cx, |this, cx| this.select(*part, cx));
                }
            },
            cx,
        );
        let content: Vec<AnyElement> = match self.part {
            Part::App => self.this_app(cx),
            Part::Pulls => self.pulls(cx),
            Part::Model => self.model(cx),
            Part::Ranking => self.ranking(cx),
        };
        let locked = (self.part != Part::App)
            .then(|| rows::only_for(Role::Admin, "Only admins change these settings.", cx))
            .flatten();
        Page::new("General")
            .width(Width::Reading)
            .tabs(parts)
            .child(stack(locked.into_iter().chain(content)))
    }
}
