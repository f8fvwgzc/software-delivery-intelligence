//! Under the picture: the releases, and every promotion and rollback there was.

use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, Context, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{DeploymentRun, Release};
use sdi_ui::parts::{Col, Person, Status, Table, TableRow, Tag, cell, empty, region_of};
use sdi_ui::theme;
use sdi_ui::{icons, words};

use super::Board;
use crate::fetch::{PAGE, releases_query, runs_query};
use crate::labels::{inspection, is_open, is_rollback, run_status, seconds};
use crate::{release, run};

fn person(who: Option<&String>, cx: &Context<Board>) -> AnyElement {
    match who {
        Some(who) => Person::new(who.clone()).into_any_element(),
        None => cell::dim(words::NONE, cx),
    }
}

impl Board {
    fn release_row(&self, release: &Release, cx: &Context<Self>) -> TableRow {
        let name = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(cell::name(release.version.clone()))
            .when(!release.verified, |s| {
                s.child(Tag::new("not verified").tip("The registry has not confirmed this image yet."))
            });
        let image = match &release.inspection {
            Some(found) => {
                let (words, tone) = inspection(found);
                Status::new(words, tone).into_any_element()
            }
            None => cell::dim(words::NONE, cx),
        };
        let (project, opened) = (self.project.clone(), release.clone());
        TableRow::new([
            name.into_any_element(),
            div()
                .font_family(theme::mono(cx))
                .child(words::sha(&release.commit_sha))
                .into_any_element(),
            cell::text(words::or_none(&release.deployed_to.join(", "))),
            image,
            person(release.created_by.as_ref(), cx),
            cell::ago(release.created_at, cx),
        ])
        .on_click(move |_, window, cx| release::open(&project, &opened, window, cx))
    }

    pub(super) fn release_table(&self, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 6] = [
            Col::flex("Version", 1.3),
            Col::fixed("Commit", 70.),
            Col::flex("Runs in", 1.4),
            Col::fixed("Image", 130.),
            Col::fixed("By", 110.),
            Col::fixed("Created", 90.).right(),
        ];
        let none = |cx: &mut Context<Self>| {
            let text = "A release is one image of one commit. Builds of the default branch make them, or you make one \
                        by hand.";
            empty(icons::release(), "No releases yet", text, None, cx)
        };
        region_of(&self.releases.first, 6, none, cx, |_, cx| {
            let rows = self.releases.visible(cx);
            let project = self.project.clone();
            let more = self.releases.more(
                "more-releases",
                |board: &mut Self| &mut board.releases,
                move |api, before| api.list_releases(&project, &releases_query(Some(before))),
                self.work.is("more-releases"),
                cx,
            );
            v_flex()
                .w_full()
                .child(Table::new("releases", COLS).rows(rows.iter().map(|r| self.release_row(r, cx))))
                .children(more)
                .into_any_element()
        })
    }

    fn run_row(&self, run: &DeploymentRun, cx: &Context<Self>) -> TableRow {
        let version = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(cell::text(run.release_version.clone()))
            .when(is_rollback(run), |s| s.child(Tag::new("rollback")));
        let took = if is_open(run) {
            words::NONE.into()
        } else {
            seconds(run.duration_seconds)
        };
        let opened = run.clone();
        TableRow::new([
            cell::name(run.environment_name.clone()),
            version.into_any_element(),
            run_status(run).into_any_element(),
            person(run.started_by.as_ref(), cx),
            cell::dim(took, cx),
            cell::ago(run.created_at, cx),
        ])
        .on_click(move |_, window, cx| run::open(&opened, window, cx))
    }

    pub(super) fn run_table(&self, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 6] = [
            Col::flex("Environment", 1.),
            Col::flex("Release", 1.2),
            Col::fixed("State", 140.),
            Col::fixed("By", 110.),
            Col::fixed("Took", 80.).right(),
            Col::fixed("Started", 90.).right(),
        ];
        let none = |cx: &mut Context<Self>| {
            let text = "Promotions and rollbacks are listed here, each with its steps, approvals and checks.";
            empty(icons::history(), "Nothing was deployed yet", text, None, cx)
        };
        region_of(&self.runs.first, 6, none, cx, |_, cx| {
            let rows = self.runs.visible(cx);
            let project = self.project.clone();
            let more = self.runs.more(
                "more-runs",
                |board: &mut Self| &mut board.runs,
                move |api, before| api.list_deployment_runs(&project, &runs_query(PAGE, Some(before))),
                self.work.is("more-runs"),
                cx,
            );
            v_flex()
                .w_full()
                .child(Table::new("runs", COLS).rows(rows.iter().map(|r| self.run_row(r, cx))))
                .children(more)
                .into_any_element()
        })
    }
}
