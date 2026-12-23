//! Every sync that was not a dry run, newest first, and the way back to one of them.

use std::collections::BTreeSet;

use gpui::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window, div,
};
use gpui_component::h_flex;
use sdi_client::models::{Application, HistoryEntry, OperationPhase, Project};
use sdi_ui::parts::{Col, Frame, Off as _, Person, Table, TableRow, Tag, cell, empty, ghost, note, region_of, tip};
use sdi_ui::theme::{self, palette};
use sdi_ui::{Query, Route, icons, words};

use super::{ApplicationView, rollback};
use crate::{fetch, labels, source};

pub struct HistoryView {
    page: WeakEntity<ApplicationView>,
    application: Entity<Query<Application>>,
    projects: Entity<Query<Vec<Project>>>,
    history: Entity<Query<Vec<HistoryEntry>>>,
    _subscriptions: Vec<Subscription>,
}

/// The sync whose state the cluster has: the newest that worked, if it is the one the application
/// says it runs.
fn current<'a>(history: &'a [HistoryEntry], synced: Option<&str>) -> Option<&'a str> {
    let newest = history.iter().find(|e| e.phase == OperationPhase::Succeeded)?;
    (!newest.revision.is_empty() && Some(newest.revision.as_str()) == synced).then_some(newest.id.as_str())
}

/// Whether an entry can be gone back to at all: only a state that was reached.
fn is_a_way_back(entry: &HistoryEntry) -> bool {
    entry.phase == OperationPhase::Succeeded && !entry.revision.is_empty()
}

impl HistoryView {
    pub fn new(
        page: WeakEntity<ApplicationView>,
        application: Entity<Query<Application>>,
        projects: Entity<Query<Vec<Project>>>,
        id: &str,
        cx: &mut Context<Self>,
    ) -> Self {
        let history = Query::new(fetch::history(id), cx);
        let subscriptions = vec![
            cx.observe(&history, |_, _, cx| cx.notify()),
            cx.observe(&application, |_, _, cx| cx.notify()),
            cx.observe(&projects, |_, _, cx| cx.notify()),
        ];
        Self {
            page,
            application,
            projects,
            history,
            _subscriptions: subscriptions,
        }
    }

    fn row(
        &self,
        application: &Application,
        entry: &HistoryEntry,
        is_current: bool,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> TableRow {
        let p = palette(cx);
        let projects = self.projects.read(cx).value().cloned().unwrap_or_default();
        let project = projects.iter().find(|project| project.id == application.project_id);
        let repository = source::repository_url(&entry.source, project, &source::github_host(cx));
        let result = h_flex()
            .min_w_0()
            .gap(theme::SM)
            .child(labels::phase(entry.phase))
            .children((entry.kind == "rollback").then(|| Tag::new("Rollback")));
        let with: AnyElement = match source::overrides(&entry.source) {
            Some((short, whole)) => div()
                .id(SharedString::from(format!("with-{}", entry.id)))
                .min_w_0()
                .child(cell::mono(short, cx))
                .tooltip(tip(whole))
                .into_any_element(),
            None => div().into_any_element(),
        };
        let by = if entry.automated || entry.initiated_by == "system" {
            cell::dim("Its sync policy", cx)
        } else {
            Person::new(entry.initiated_by.clone()).into_any_element()
        };
        let back = if is_current {
            cell::dim("Runs now", cx)
        } else if is_a_way_back(entry) {
            let (page, application_now, entry_now) = (self.page.clone(), application.clone(), entry.clone());
            ghost(SharedString::from(format!("back-{}", entry.id)), "Roll back…")
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    rollback::open(page.clone(), &application_now, entry_now.clone(), window, cx);
                })
                .off(labels::rollback_off(application, cx))
        } else {
            div().into_any_element()
        };
        let failed = matches!(entry.phase, OperationPhase::Failed | OperationPhase::Error);
        let why = entry
            .message
            .clone()
            .filter(|m| failed && !m.trim().is_empty())
            .map(|message| {
                div()
                    .w_full()
                    .min_w_0()
                    .px(theme::SM)
                    .pb(theme::SM)
                    .text_size(theme::CAPTION)
                    .text_color(p.dim)
                    .child(message)
                    .into_any_element()
            });
        let took = (!narrow).then(|| cell::dim(words::took(entry.started_at, Some(entry.finished_at)), cx));
        let cells = [
            cell::ago(entry.finished_at, cx),
            source::revision(Some(&entry.revision), repository.as_deref(), words::NONE, cx),
            result.into_any_element(),
            with,
            by,
        ];
        let row = TableRow::new(cells.into_iter().chain(took).chain([back])).below(why);
        match &entry.execution_id {
            Some(execution) => row.to(Route::execution(execution.clone())),
            None => row,
        }
    }
}

impl Render for HistoryView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        const WIDE: [Col; 7] = [
            Col::fixed("When", 96.),
            Col::fixed("Commit", 72.),
            Col::fixed("Result", 168.),
            Col::flex("With", 1.),
            Col::flex("By", 0.7),
            Col::fixed("Took", 64.),
            Col::fixed("", 96.).right(),
        ];
        const NARROW: [Col; 6] = [WIDE[0], WIDE[1], WIDE[2], WIDE[3], WIDE[4], WIDE[6]];
        let narrow = theme::room(window, cx) < 820.;
        let cols: &[Col] = if narrow { &NARROW } else { &WIDE };
        let Some(application) = self.application.read(cx).value().cloned() else {
            return div();
        };
        let none = |cx: &mut Context<Self>| {
            let text = "Each sync is kept here with its commit, so you can go back to it. Previews are not.";
            empty(icons::history(), "Never synced", text, None, cx)
        };
        let list = region_of(&self.history, 4, none, cx, |all, cx| {
            let now = current(all, application.synced_revision.as_deref());
            let rows: Vec<TableRow> = all
                .iter()
                .map(|entry| self.row(&application, entry, now == Some(entry.id.as_str()), narrow, cx))
                .collect();
            Table::new("history", cols.iter().copied())
                .rows(rows)
                .into_any_element()
        });
        let entries = self.history.read(cx).value().cloned().unwrap_or_default();
        let ways: BTreeSet<&str> = entries
            .iter()
            .filter(|e| is_a_way_back(e))
            .map(|e| e.id.as_str())
            .collect();
        let mut frame = Frame::new("Syncs").flush();
        if !entries.is_empty() {
            frame = frame.count(entries.len() as i64);
        }
        if entries.len() >= fetch::KEPT {
            frame = frame.hint(format!("The last {} are kept", fetch::KEPT));
        }
        // Said once over the list, not only in the tooltip of every button.
        let why = (ways.len() > 1 && application.sync_policy.automated)
            .then(|| labels::rollback_off(&application, cx))
            .flatten()
            .map(|why| note(sdi_ui::parts::Tone::Quiet, why, None, cx));
        gpui_component::v_flex()
            .w_full()
            .gap(theme::MD)
            .children(why)
            .child(frame.child(list))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, phase: OperationPhase, revision: &str) -> HistoryEntry {
        HistoryEntry {
            id: id.into(),
            phase,
            revision: revision.into(),
            ..Default::default()
        }
    }

    #[test]
    fn what_runs_now_is_the_newest_sync_that_worked() {
        let history = [
            entry("h3", OperationPhase::Failed, "c"),
            entry("h2", OperationPhase::Succeeded, "b"),
            entry("h1", OperationPhase::Succeeded, "a"),
        ];
        assert_eq!(current(&history, Some("b")), Some("h2"));
        // It was synced to something the history does not have any more.
        assert_eq!(current(&history, Some("a")), None);
        assert_eq!(current(&history, None), None);
        assert!(!is_a_way_back(&history[0]) && is_a_way_back(&history[2]));
        assert!(!is_a_way_back(&entry("h0", OperationPhase::Succeeded, "")));
    }
}
