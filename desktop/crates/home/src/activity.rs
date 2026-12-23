//! Activity: who did what around reviews, by day.

use chrono::{DateTime, Local, NaiveDate, Utc};
use gpui::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div,
};
use gpui_component::h_flex;
use sdi_client::ListActivityQuery;
use sdi_client::models::ReviewActivity;
use sdi_ui::parts::{Avatar, Frame, ListRow, Page, empty, more_rows, region_of};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Fetch, Query, Route, icons, people, words};

const FIRST: i64 = 50;
/// The most the server gives at once.
const MOST: i64 = 200;

pub struct ActivityView {
    entries: Entity<Query<Vec<ReviewActivity>>>,
    limit: i64,
}

fn fetch(limit: i64) -> Fetch<Vec<ReviewActivity>> {
    let query = ListActivityQuery {
        limit: Some(limit),
        ..Default::default()
    };
    Fetch::new(format!("activity/{limit}"), move |api| api.list_activity(&query)).on([Family::Activity])
}

/// What an entry says after the name of who did it.
fn did(action: &str) -> String {
    match action {
        "review.started" => "started a review",
        "review.proposed" => "finished a review",
        "finding.accepted" => "accepted a finding",
        "finding.dismissed" => "dismissed a finding",
        "review.published" => "published a review",
        "review.failed" => "could not finish a review",
        "fix.drafted" => "drafted a fix",
        "fixes.requested" => "asked for the fixes to be applied",
        "merge.requested" => "asked for the merge",
        // A newer server's word.
        other => return other.replace(['.', '_'], " "),
    }
    .to_owned()
}

/// The day an entry stands under.
fn day_name(day: NaiveDate, today: NaiveDate, at: DateTime<Utc>) -> String {
    match (today - day).num_days() {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => words::day(at),
    }
}

/// Neighbours of the same day together.
fn by_day(entries: &[ReviewActivity], today: NaiveDate) -> Vec<(String, &[ReviewActivity])> {
    let day = |entry: &ReviewActivity| entry.at.with_timezone(&Local).date_naive();
    entries
        .chunk_by(|a, b| day(a) == day(b))
        .map(|chunk| (day_name(day(&chunk[0]), today, chunk[0].at), chunk))
        .collect()
}

impl ActivityView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let entries = Query::new(fetch(FIRST), cx);
        cx.observe(&entries, |_, _, cx| cx.notify()).detach();
        Self { entries, limit: FIRST }
    }

    fn row(entry: &ReviewActivity, cx: &Context<Self>) -> ListRow {
        let p = palette(cx);
        let who = people::name(&entry.actor, cx);
        let title = h_flex()
            .min_w_0()
            .gap(theme::XS)
            .child(div().flex_none().child(who.clone()))
            .child(div().min_w_0().truncate().text_color(p.dim).child(did(&entry.action)));
        let mut row = ListRow::with(SharedString::from(entry.id.clone()), title)
            .lead(Avatar::new(who).size(dp(20.)))
            .meta(format!("{} #{}", entry.project_name, entry.pr_number))
            .trail(entry.at.with_timezone(&Local).format("%H:%M").to_string())
            .to(Route::review(entry.review_id.clone()));
        if !entry.detail.is_empty() {
            row = row.detail(entry.detail.clone());
        }
        row
    }

    fn days(&self, entries: &[ReviewActivity], cx: &mut Context<Self>) -> AnyElement {
        let days: Vec<AnyElement> = by_day(entries, Local::now().date_naive())
            .into_iter()
            .map(|(name, entries)| {
                let rows = entries.iter().map(|entry| Self::row(entry, cx)).collect::<Vec<_>>();
                Frame::new(name).flush().child(ListRow::list(rows)).into_any_element()
            })
            .collect();
        let more = (self.limit < MOST && entries.len() as i64 >= self.limit).then(|| {
            let ask = cx.listener(|this, _, _, cx| {
                this.limit = MOST;
                this.entries.update(cx, |entries, cx| entries.ask(fetch(MOST), cx));
            });
            more_rows("earlier", "Show earlier", ask, cx)
        });
        sdi_ui::parts::stack(days).children(more).into_any_element()
    }
}

impl Render for ActivityView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = region_of(
            &self.entries,
            8,
            |cx| {
                let text = "Starting a review, deciding a finding and publishing all leave a line here.";
                empty(icons::activity(), "Nothing happened yet", text, None, cx)
            },
            cx,
            |entries, cx| self.days(entries, cx),
        );
        Page::new("Activity")
            .subtitle("Reviews, findings and merges")
            .child(entries)
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, TimeZone as _};

    use super::*;

    #[test]
    fn entries_stand_under_their_day() {
        let noon = Local.with_ymd_and_hms(2026, 12, 23, 12, 0, 0).single().expect("a time");
        let entry = |hours: i64| ReviewActivity {
            at: (noon - Duration::hours(hours)).with_timezone(&Utc),
            ..Default::default()
        };
        let entries = [entry(0), entry(3), entry(20), entry(24 * 5)];
        let days: Vec<(String, usize)> = by_day(&entries, noon.date_naive())
            .into_iter()
            .map(|(name, entries)| (name, entries.len()))
            .collect();
        assert_eq!(days[0], ("Today".into(), 2));
        assert_eq!(days[1], ("Yesterday".into(), 1));
        assert_eq!(days[2].1, 1);
        assert_eq!(days.len(), 3);
    }

    #[test]
    fn a_word_of_a_newer_server_is_still_readable() {
        assert_eq!(did("finding.accepted"), "accepted a finding");
        assert_eq!(did("review.re_opened"), "review re opened");
    }
}
