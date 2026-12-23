//! Names of people. The server stores who did something as a user id (CONTRACT.md §18); the app
//! never prints one. [`name`] answers at once with what is known and asks for the rest in one
//! request for everything a frame wanted to know.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

use gpui::{App, AppContext as _, Context, Entity, Global, SharedString};
use sdi_client::ResolvePeopleQuery;
use sdi_client::models::Person;

use crate::state::{Phase, api, app};

/// The server answers this many at once.
const AT_ONCE: usize = 100;

#[derive(Default)]
pub struct People {
    /// `None` for an id the server does not name.
    known: HashMap<SharedString, Option<Person>>,
    wanted: RefCell<BTreeSet<SharedString>>,
}

struct ThePeople(Entity<People>);

impl Global for ThePeople {}

/// Call once, after the state is installed.
pub fn init(cx: &mut App) -> Entity<People> {
    let people = cx.new(|_| People::default());
    cx.set_global(ThePeople(people.clone()));
    // Another workspace names other people.
    let mut workspace = None;
    let seen = people.clone();
    cx.observe(&app(cx), move |state, cx| {
        let now = state.read(cx).client().workspace();
        if now != workspace {
            workspace = now;
            seen.update(cx, |people, _| people.known.clear());
        }
    })
    .detach();
    people
}

impl People {
    fn ask(&mut self, cx: &mut Context<Self>) {
        let mut wanted = std::mem::take(self.wanted.get_mut());
        wanted.retain(|id| !self.known.contains_key(id));
        if wanted.is_empty() || app(cx).read(cx).phase != Phase::Ready {
            return;
        }
        let ids: Vec<SharedString> = wanted.into_iter().collect();
        for ids in ids.chunks(AT_ONCE) {
            let ids = ids.to_vec();
            // Asked once, whatever comes: a frame must not ask again and again.
            self.known.extend(ids.iter().map(|id| (id.clone(), None)));
            let client = api(cx);
            let query = ResolvePeopleQuery { ids: ids.join(",") };
            cx.spawn(async move |this, cx| {
                let Ok(people) = cx.background_spawn(async move { client.resolve_people(&query) }).await else {
                    return;
                };
                this.update(cx, |this, cx| {
                    this.known
                        .extend(people.into_iter().map(|p| (p.id.clone().into(), Some(p))));
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
    }
}

/// An id is a UUID; everything else is a plain word such as `system` and is its own name.
fn is_id(actor: &str) -> bool {
    actor.len() == 36 && actor.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

/// The person behind an id, if known by now.
pub fn person(actor: &str, cx: &App) -> Option<Person> {
    if !is_id(actor) {
        return None;
    }
    // Yourself is known without asking.
    if let Some(me) = app(cx).read(cx).me.as_ref().filter(|me| me.user.id == actor) {
        return Some(Person {
            id: me.user.id.clone(),
            login: me.user.login.clone(),
            name: me.user.name.clone(),
            avatar_url: me.user.avatar_url.clone(),
            member: true,
        });
    }
    let people = &cx.try_global::<ThePeople>()?.0;
    let read = people.read(cx);
    if let Some(known) = read.known.get(actor) {
        return known.clone();
    }
    let first = read.wanted.borrow().is_empty();
    read.wanted.borrow_mut().insert(actor.to_owned().into());
    if first {
        let people = people.clone();
        cx.spawn(async move |cx| people.update(cx, |people, cx| people.ask(cx)))
            .detach();
    }
    None
}

/// What to call who did something: a login, "SDI" for the system, "Someone" while or where nothing
/// better is known. Never an id.
pub fn name(actor: &str, cx: &App) -> SharedString {
    if let Some(person) = person(actor, cx) {
        return person.login.into();
    }
    match actor {
        "" => "Someone".into(),
        "system" | "sdi" => "SDI".into(),
        _ if is_id(actor) => "Someone".into(),
        word => word.to_owned().into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_uuid_is_asked_for() {
        assert!(is_id("01a17149-d158-70aa-997c-05eda9ffd9c0"));
        for word in ["system", "", "dependabot[bot]", "01a17149-d158-70aa-997c-05eda9ffd9cz"] {
            assert!(!is_id(word), "{word}");
        }
    }
}
