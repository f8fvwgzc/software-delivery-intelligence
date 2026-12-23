//! One release in a sheet: which image it is, where it runs, and what was read from the image.

mod image;

use std::collections::BTreeSet;
use std::sync::Arc;

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{InspectionReport, Project, Release};
use sdi_ui::Query;
use sdi_ui::parts::{Facts, Person, Shape, Status, cell, markdown, mono, open_sheet, skeleton, tabs, tip};
use sdi_ui::theme::{self, dp, palette};

use crate::fetch;
use crate::labels::{commit_link, inspection, source};

pub fn open(project: &SharedString, release: &Release, window: &mut Window, cx: &mut App) {
    let (project, release) = (project.clone(), release.clone());
    let title = format!("Release {}", release.version);
    let view = cx.new(|cx| ReleaseSheet::new(project, release, cx));
    open_sheet(title, dp(620.), view, window, cx);
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Notes,
    Findings,
    Contents,
}

pub struct ReleaseSheet {
    project: SharedString,
    /// As the list has it, until the whole one is here: the list leaves the report out.
    listed: Release,
    whole: Entity<Query<Release>>,
    projects: Entity<Query<Vec<Project>>>,
    tab: Tab,
    /// The programs whose hardening is open, and whether all components are listed.
    open: BTreeSet<usize>,
    all_components: bool,
    _subscriptions: Vec<Subscription>,
}

/// The parts there is something to say in.
fn tabs_of(release: &Release) -> Vec<Tab> {
    let mut tabs = Vec::new();
    if !release.notes.trim().is_empty() {
        tabs.push(Tab::Notes);
    }
    if release.inspection.is_some() {
        tabs.extend([Tab::Findings, Tab::Contents]);
    }
    tabs
}

impl ReleaseSheet {
    fn new(project: SharedString, release: Release, cx: &mut Context<Self>) -> Self {
        let whole = Query::new(fetch::release(&release.id), cx);
        let projects = Query::new(fetch::projects(), cx);
        let subscriptions = vec![
            cx.observe(&whole, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
        ];
        Self {
            project,
            tab: tabs_of(&release).first().copied().unwrap_or(Tab::Notes),
            listed: release,
            whole,
            projects,
            open: BTreeSet::new(),
            all_components: false,
            _subscriptions: subscriptions,
        }
    }

    fn facts(&self, release: &Release, cx: &mut Context<Self>) -> AnyElement {
        let projects = self.projects.read(cx).value().cloned().unwrap_or_default();
        let repository = projects
            .iter()
            .find(|p| p.id == self.project.as_ref())
            .map(|p| p.repo_url.clone());
        let image = format!("{}:{}", release.image, release.tag);
        let digest = release.digest.clone().filter(|d| !d.is_empty());
        let missing = (!release.verified).then(|| cell::text("The registry has not confirmed this image yet"));
        let found = release.inspection.as_ref().map(|found| {
            let (words, tone) = inspection(found);
            h_flex()
                .gap(theme::MD)
                .child(Status::new(words, tone))
                .child(cell::ago(found.inspected_at, cx))
        });
        Facts::new()
            .fact("Image", mono(image, cx))
            .maybe(
                "Digest",
                digest.map(|digest| mono(digest.clone(), cx).id("digest").truncate().tooltip(tip(digest))),
            )
            .fact("Commit", commit_link(&release.commit_sha, repository.as_deref(), cx))
            .text("Runs in", release.deployed_to.join(", "))
            .maybe("Image check", found)
            .maybe("Not verified", missing)
            .fact("Created", cell::ago(release.created_at, cx))
            .maybe("By", release.created_by.clone().map(Person::new))
            .text("From", source(&release.source))
            .into_any_element()
    }

    fn report(&self, cx: &App) -> Option<Arc<Release>> {
        self.whole.read(cx).value().cloned()
    }

    fn inspected(
        &self,
        cx: &mut Context<Self>,
        show: impl FnOnce(&Self, &InspectionReport, &mut Context<Self>) -> AnyElement,
    ) -> AnyElement {
        let quiet =
            |words: &'static str, cx: &Context<Self>| div().text_color(palette(cx).dim).child(words).into_any_element();
        let Some(whole) = self.report(cx) else {
            let failed = self.whole.read(cx).error().is_some();
            return if failed {
                quiet("The report did not load.", cx)
            } else {
                skeleton(Shape::Text(5))
            };
        };
        match whole.inspection.as_ref().and_then(|i| i.report.as_ref()) {
            Some(report) => show(self, report, cx),
            None => quiet("There is no report of this image.", cx),
        }
    }
}

impl Render for ReleaseSheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let release = self.report(cx).map_or_else(|| self.listed.clone(), |r| (*r).clone());
        let tabs_here = tabs_of(&release);
        let selected = tabs_here.iter().position(|tab| *tab == self.tab).unwrap_or_default();
        let names = tabs_here.iter().map(|tab| match tab {
            Tab::Notes => ("Changes", None),
            Tab::Findings => ("Findings", release.inspection.as_ref().map(|i| i.finding_count)),
            Tab::Contents => ("What ships", None),
        });
        let mut content = v_flex()
            .w_full()
            .pb(theme::XL)
            .gap(theme::XL)
            .text_size(theme::BODY)
            .child(self.facts(&release, cx));
        if let Some(tab) = tabs_here.get(selected).copied() {
            let (view, all) = (cx.entity(), tabs_here.clone());
            let bar = tabs(
                "release-tabs",
                names.collect::<Vec<_>>(),
                selected,
                move |ix, _, cx| {
                    view.update(cx, |this, cx| {
                        this.tab = all[ix];
                        cx.notify();
                    })
                },
                cx,
            );
            let part = match tab {
                Tab::Notes => markdown("release-notes", release.notes.clone(), cx),
                Tab::Findings => self.inspected(cx, |_, report, cx| image::findings(report, cx)),
                Tab::Contents => self.inspected(cx, Self::contents),
            };
            content = content.child(v_flex().w_full().gap(theme::LG).child(bar).child(part));
        } else {
            content = content.child(
                div()
                    .text_color(palette(cx).dim)
                    .child("This release has no notes, and its image was not checked."),
            );
        }
        content
    }
}

#[cfg(test)]
mod tests {
    use sdi_client::models::ReleaseInspection;

    use super::*;

    #[test]
    fn a_part_without_anything_to_say_is_left_out() {
        let mut release = Release::default();
        assert!(tabs_of(&release).is_empty());
        release.notes = "Fixes".into();
        assert_eq!(tabs_of(&release).len(), 1);
        release.inspection = Some(ReleaseInspection::default());
        assert_eq!(tabs_of(&release).len(), 3);
    }
}
