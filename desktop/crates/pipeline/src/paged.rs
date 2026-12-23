//! A list the server gives newest first and a page at a time. The first page stays fresh by itself;
//! older pages are added to it when somebody wants to see them.

use chrono::{DateTime, Utc};
use gpui::{AnyElement, App, Context, Entity, SharedString, Window};
use sdi_client::models::{DeploymentRun, Release};
use sdi_client::{Client, Result};
use sdi_ui::parts::more_rows;
use sdi_ui::{Query, Working};

use crate::fetch::PAGE;

/// Rows that are shown at first, and that a click adds.
const FIRST: usize = 8;
const STEP: usize = 20;

pub trait Item: Clone + PartialEq + Send + Sync + 'static {
    fn id(&self) -> &str;
    fn at(&self) -> DateTime<Utc>;
}

impl Item for Release {
    fn id(&self) -> &str {
        &self.id
    }
    fn at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

impl Item for DeploymentRun {
    fn id(&self) -> &str {
        &self.id
    }
    fn at(&self) -> DateTime<Utc> {
        self.created_at
    }
}

pub struct Paged<T> {
    pub first: Entity<Query<Vec<T>>>,
    /// Everything that was there when an older page was asked for, and that page.
    seen: Vec<T>,
    /// Nothing is older than what was seen.
    all: bool,
    shown: usize,
}

/// The fresh ones, and behind them what was seen before and is not among them.
fn joined<T: Item>(first: &[T], seen: &[T]) -> Vec<T> {
    let mut all = first.to_vec();
    all.extend(seen.iter().filter(|s| !first.iter().any(|f| f.id() == s.id())).cloned());
    all.sort_by_key(|item| std::cmp::Reverse(item.at()));
    all
}

/// Whether the server may have more than these.
fn may_have_more(count: usize) -> bool {
    count as i64 >= PAGE
}

impl<T: Item> Paged<T> {
    pub fn new(first: Entity<Query<Vec<T>>>) -> Self {
        Self {
            first,
            seen: Vec::new(),
            all: false,
            shown: FIRST,
        }
    }

    /// What is there, the newest first.
    pub fn items(&self, cx: &App) -> Vec<T> {
        let first = self.first.read(cx).value();
        joined(first.map_or(&[], |first| first.as_slice()), &self.seen)
    }

    /// Those of them that are on the page.
    pub fn visible(&self, cx: &App) -> Vec<T> {
        let mut items = self.items(cx);
        items.truncate(self.shown);
        items
    }

    fn is_all(&self, loaded: usize) -> bool {
        self.all || (self.seen.is_empty() && !may_have_more(loaded))
    }

    /// The line under the rows while there are more; `get` finds this list in the view.
    pub fn more<V: Working>(
        &self,
        id: &'static str,
        get: fn(&mut V) -> &mut Paged<T>,
        ask: impl Fn(&Client, DateTime<Utc>) -> Result<Vec<T>> + Clone + Send + 'static,
        busy: bool,
        cx: &Context<V>,
    ) -> Option<AnyElement> {
        let loaded = self.items(cx).len();
        if loaded <= self.shown && self.is_all(loaded) {
            return None;
        }
        let words: SharedString = match (busy, loaded.saturating_sub(self.shown)) {
            (true, _) => "Loading…".into(),
            (_, 0) => "Load earlier ones".into(),
            (_, rest) if self.is_all(loaded) => format!("Show {} more", rest.min(STEP)).into(),
            _ => "Show more".into(),
        };
        let on_click = cx.listener(move |view: &mut V, _, window, cx| {
            Self::show_more(view, id, get, ask.clone(), window, cx);
        });
        Some(more_rows(id, words, on_click, cx))
    }

    fn show_more<V: Working>(
        view: &mut V,
        id: &'static str,
        get: fn(&mut V) -> &mut Paged<T>,
        ask: impl Fn(&Client, DateTime<Utc>) -> Result<Vec<T>> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let list = get(view);
        let items = list.items(cx);
        list.shown += STEP;
        cx.notify();
        let wanted = list.shown > items.len() && !list.is_all(items.len());
        let Some(oldest) = items.last().map(Item::at).filter(|_| wanted) else {
            return;
        };
        list.seen = items;
        view.act(
            id,
            move |api| ask(api, oldest),
            move |view, older, _, _| {
                let list = get(view);
                list.all = !may_have_more(older.len());
                list.seen = joined(&list.seen, &older);
            },
            window,
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(id: &str, minute: u32) -> Release {
        Release {
            id: id.into(),
            created_at: format!("2026-12-23T08:{minute:02}:00Z").parse().unwrap(),
            ..Default::default()
        }
    }

    #[test]
    fn a_page_that_moved_on_leaves_no_gap() {
        let seen = [release("r3", 3), release("r2", 2), release("r1", 1)];
        let mut newer = release("r3", 3);
        newer.verified = true;
        let joined = joined(&[release("r4", 4), newer], &seen);
        let ids: Vec<&str> = joined.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["r4", "r3", "r2", "r1"]);
        assert!(joined[1].verified, "the fresh one wins");
    }

    #[test]
    fn a_full_page_may_have_more() {
        assert!(may_have_more(50));
        assert!(!may_have_more(49));
    }
}
