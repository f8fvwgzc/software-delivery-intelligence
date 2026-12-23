//! Audit: who did what, the newest first. One line each; everything about an entry is a click away.

mod phrases;

use std::time::Duration;

use chrono::{DateTime, Utc};
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::ListAuditQuery;
use sdi_client::models::{AuditEntry, Project, Role};
use sdi_ui::parts::{
    Col, Facts, Page, Person, Pick, Table, TableRow, button, cell, close_dialog, dropdown, empty, mono, more_rows,
    open_dialog, placeholder, region_of, section, stack,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Fetch, Query, Route, Work, Working, app, can, go, icons, words};

use self::phrases::{FAMILIES, about, did, place, refused};
use crate::rows::{day_name, minute};
use crate::{projects, workspace};

/// The trail comes in pages of this many.
const PAGE: i64 = 50;

fn page(family: &str, before: Option<DateTime<Utc>>) -> ListAuditQuery {
    ListAuditQuery {
        action_prefix: Some(family.to_owned()).filter(|family| !family.is_empty()),
        before,
        limit: Some(PAGE),
    }
}

/// The fresh ones, and behind them what was read before and is not among them.
fn joined(fresh: &[AuditEntry], older: &[AuditEntry]) -> Vec<AuditEntry> {
    let mut all = fresh.to_vec();
    all.extend(older.iter().filter(|o| !fresh.iter().any(|f| f.id == o.id)).cloned());
    all.sort_by_key(|entry| std::cmp::Reverse(entry.at));
    all
}

/// The gateway writes down every request, and most services what came of it: one act, two entries. The
/// one that says nothing more is left out.
fn once(entries: Vec<AuditEntry>) -> Vec<AuditEntry> {
    const TOGETHER: chrono::TimeDelta = chrono::TimeDelta::seconds(5);
    let says_more = |bare: &AuditEntry| {
        entries.iter().any(|entry| {
            !entry.detail.is_empty()
                && refused(&entry.detail).is_none()
                && (&entry.action, &entry.entity_id, &entry.user_id) == (&bare.action, &bare.entity_id, &bare.user_id)
                && (entry.at - bare.at).abs() <= TOGETHER
        })
    };
    entries
        .iter()
        .filter(|entry| !(entry.detail.is_empty() && says_more(entry)))
        .cloned()
        .collect()
}

/// The entries of each day, both the newest first.
fn by_day(entries: &[AuditEntry], now: DateTime<Utc>) -> Vec<(String, Vec<&AuditEntry>)> {
    let mut days: Vec<(String, Vec<&AuditEntry>)> = Vec::new();
    for entry in entries {
        let name = day_name(entry.at, now);
        match days.last_mut() {
            Some((day, of_day)) if *day == name => of_day.push(entry),
            _ => days.push((name, vec![entry])),
        }
    }
    days
}

pub struct AuditView {
    /// The start of the actions that are shown; empty for all.
    family: &'static str,
    /// Only asked for by an admin.
    fresh: Option<Entity<Query<Vec<AuditEntry>>>>,
    /// What was there when an earlier page was asked for, and that page.
    older: Vec<AuditEntry>,
    /// Nothing is older than what is shown.
    all: bool,
    projects: Entity<Query<Vec<Project>>>,
    work: Work,
}

impl Working for AuditView {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl AuditView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let projects = Query::new(projects(), cx);
        cx.observe(&projects, |_, _, cx| cx.notify()).detach();
        cx.observe(&app(cx), |this, _, cx| {
            this.ask(cx);
            cx.notify();
        })
        .detach();
        let mut this = Self {
            family: "",
            fresh: None,
            older: Vec::new(),
            all: false,
            projects,
            work: Work::default(),
        };
        this.ask(cx);
        this
    }

    fn fetch(&self, cx: &App) -> Fetch<Vec<AuditEntry>> {
        let (id, family) = (workspace(cx), self.family);
        // No event tells of an entry, so it looks again by itself.
        Fetch::new(format!("audit/{family}"), move |api| {
            api.list_audit(&id, &page(family, None))
        })
        .every(|_| Some(Duration::from_secs(60)))
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        if self.fresh.is_some() || !can(Role::Admin, cx) {
            return;
        }
        let fresh = Query::new(self.fetch(cx), cx);
        cx.observe(&fresh, |_, _, cx| cx.notify()).detach();
        self.fresh = Some(fresh);
    }

    fn narrow(&mut self, family: &'static str, cx: &mut Context<Self>) {
        if self.family == family {
            return;
        }
        self.family = family;
        self.older.clear();
        self.all = false;
        let fetch = self.fetch(cx);
        if let Some(fresh) = &self.fresh {
            fresh.update(cx, |query, cx| query.ask(fetch, cx));
        }
        cx.notify();
    }

    fn entries(&self, cx: &App) -> Vec<AuditEntry> {
        let fresh = self.fresh.as_ref().and_then(|fresh| fresh.read(cx).value());
        joined(fresh.map_or(&[], |fresh| fresh.as_slice()), &self.older)
    }

    fn earlier(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let seen = self.entries(cx);
        let Some(last) = seen.last().map(|entry| entry.at) else {
            return;
        };
        let (id, family) = (workspace(cx), self.family);
        self.act(
            "earlier",
            move |api| api.list_audit(&id, &page(family, Some(last))),
            move |this, page, _, _| {
                // Another part of the trail is open by now.
                if this.family != family {
                    return;
                }
                this.all = (page.len() as i64) < PAGE;
                this.older = joined(&page, &seen);
            },
            window,
            cx,
        );
    }

    fn project(&self, id: &str, cx: &App) -> Option<String> {
        let projects = self.projects.read(cx).value()?;
        projects.iter().find(|p| p.id == id).map(|p| p.name.clone())
    }

    fn row(&self, entry: &AuditEntry, cx: &mut Context<Self>) -> TableRow {
        let p = palette(cx);
        let thing = about(entry, |id| self.project(id, cx));
        let detail = match refused(&entry.detail) {
            Some(why) => div().truncate().text_color(p.bad).child(why).into_any_element(),
            None => cell::dim(entry.detail.clone(), cx),
        };
        let whole = Whole {
            entry: entry.clone(),
            thing: thing.clone(),
            place: place(entry, |id| self.project(id, cx).is_some()),
        };
        TableRow::new([
            cell::dim(minute(entry.at), cx),
            Person::new(actor(entry)).into_any_element(),
            cell::text(did(&entry.action)),
            cell::text(thing),
            detail,
        ])
        .on_click(move |_, window, cx| {
            let whole = whole.clone();
            let title = did(&whole.entry.action);
            let view = cx.new(|_| whole);
            open_dialog(title, dp(480.), view, window, cx);
        })
    }

    fn list(&self, cx: &mut Context<Self>) -> AnyElement {
        const COLS: [Col; 5] = [
            Col::fixed("", 40.),
            Col::fixed("", 130.),
            Col::flex("", 1.),
            Col::flex("", 0.8),
            Col::flex("", 1.),
        ];
        let entries = self.entries(cx);
        let full = !self.older.is_empty() || entries.len() as i64 >= PAGE;
        let entries = once(entries);
        let mut parts: Vec<AnyElement> = by_day(&entries, Utc::now())
            .into_iter()
            .enumerate()
            .map(|(ix, (day, entries))| {
                let rows: Vec<TableRow> = entries.into_iter().map(|entry| self.row(entry, cx)).collect();
                v_flex()
                    .child(section(day, None, cx))
                    .child(Table::new(("audit", ix), COLS).rows(rows))
                    .into_any_element()
            })
            .collect();
        if full && !self.all {
            let words = if self.work.is("earlier") {
                "Loading…"
            } else {
                "Show earlier ones"
            };
            let earlier = cx.listener(|this, _, window, cx| this.earlier(window, cx));
            parts.push(more_rows("earlier", words, earlier, cx));
        }
        stack(parts).into_any_element()
    }
}

/// Who it was: the login of that time, else who the id is now.
fn actor(entry: &AuditEntry) -> SharedString {
    if entry.user_login.is_empty() {
        entry.user_id.clone().into()
    } else {
        entry.user_login.clone().into()
    }
}

impl Render for AuditView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = Page::new("Audit");
        let Some(fresh) = self.fresh.clone() else {
            return page.child(placeholder(empty(
                icons::audit(),
                "Only for admins",
                "The audit trail is only shown to the admins of this workspace.",
                None,
                cx,
            )));
        };
        let view = cx.entity();
        let picks = FAMILIES
            .iter()
            .map(|(family, label)| {
                let view = view.clone();
                Pick::new(*label, move |_, cx| view.update(cx, |this, cx| this.narrow(family, cx)))
                    .chosen(self.family == *family)
            })
            .collect();
        let label = FAMILIES
            .iter()
            .find(|(family, _)| *family == self.family)
            .map_or("Everything", |(_, label)| *label);
        let list = region_of(
            &fresh,
            12,
            |cx| {
                empty(
                    icons::audit(),
                    "Nothing here",
                    "Nobody did anything of this kind within the time the trail is kept.",
                    None,
                    cx,
                )
            },
            cx,
            |_, cx| self.list(cx),
        );
        page.action(dropdown("family", label, picks)).child(list)
    }
}

/// Everything about one entry.
#[derive(Clone)]
struct Whole {
    entry: AuditEntry,
    thing: String,
    place: Option<Route>,
}

impl Render for Whole {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entry = &self.entry;
        let text = |text: &str| (!text.is_empty()).then(|| div().child(SharedString::from(text.to_owned())));
        let id =
            (!entry.entity_id.is_empty() && entry.entity_id != self.thing).then(|| mono(entry.entity_id.clone(), cx));
        let result = refused(&entry.detail).map(|why| format!("{why} ({})", entry.detail));
        let facts = Facts::new()
            .label_width(dp(88.))
            .fact("Who", Person::new(actor(entry)))
            .text("When", words::when(entry.at))
            .maybe("What", text(&self.thing))
            .maybe("Its id", id)
            .maybe("Result", text(result.as_deref().unwrap_or(&entry.detail)))
            .maybe("From", (!entry.ip.is_empty()).then(|| mono(entry.ip.clone(), cx)))
            .fact("Action", mono(entry.action.clone(), cx))
            .maybe(
                "Request",
                (!entry.request_id.is_empty()).then(|| mono(entry.request_id.clone(), cx)),
            );
        let open = self.place.clone().map(|route| {
            let words = match &route {
                Route::Project { .. } => "Open the project".to_owned(),
                Route::Proposal { .. } | Route::Execution { .. } | Route::Review { .. } => {
                    format!("Open the {}", route.title().to_lowercase())
                }
                Route::Settings => "Open the settings".to_owned(),
                _ => format!("Open {}", route.title()),
            };
            h_flex()
                .justify_end()
                .child(button("open-entry", words).on_click(move |_, window, cx| {
                    close_dialog(window, cx);
                    go(route.clone(), cx);
                }))
        });
        v_flex().pt(theme::SM).gap(theme::LG).child(facts).children(open)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, at: &str) -> AuditEntry {
        AuditEntry {
            id: id.into(),
            at: at.parse().unwrap(),
            ..Default::default()
        }
    }

    #[test]
    fn a_fresh_page_goes_over_the_earlier_ones() {
        let fresh = [entry("c", "2026-12-23T08:00:00Z"), entry("b", "2026-12-22T08:00:00Z")];
        let older = [entry("b", "2026-12-22T08:00:00Z"), entry("a", "2026-12-20T08:00:00Z")];
        let ids: Vec<_> = joined(&fresh, &older).into_iter().map(|e| e.id).collect();
        assert_eq!(ids, ["c", "b", "a"]);
    }

    #[test]
    fn an_act_that_was_written_down_twice_stands_once() {
        let of = |id: &str, at: &str, what: &str, detail: &str| AuditEntry {
            entity_id: what.into(),
            detail: detail.into(),
            ..entry(id, at)
        };
        let kept = |entries: Vec<AuditEntry>| once(entries).into_iter().map(|e| e.id).collect::<Vec<_>>();
        let (first, later) = ("2026-12-23T09:16:01Z", "2026-12-23T09:16:03Z");
        assert_eq!(
            kept(vec![
                of("bare", later, "a1", ""),
                of("told", first, "a1", "approved it")
            ]),
            ["told"]
        );
        // Another thing, a refusal, and the same thing an hour later are acts of their own.
        assert_eq!(
            kept(vec![
                of("again", "2026-12-23T10:16:01Z", "a1", ""),
                of("other", later, "a2", ""),
                of("bare", first, "a1", ""),
                of("no", first, "a1", "http 412"),
            ]),
            ["again", "other", "bare", "no"]
        );
    }

    #[test]
    fn entries_stand_under_their_day() {
        let now = "2026-12-23T12:00:00Z".parse().unwrap();
        let all = [
            entry("d", "2026-12-23T11:00:00Z"),
            entry("c", "2026-12-23T10:30:00Z"),
            entry("b", "2026-12-20T12:00:00Z"),
        ];
        let days: Vec<_> = by_day(&all, now).into_iter().map(|(day, of)| (day, of.len())).collect();
        assert_eq!(days.len(), 2);
        assert_eq!(days[0], ("Today".into(), 2));
        assert_eq!(days[1].1, 1);
    }
}
