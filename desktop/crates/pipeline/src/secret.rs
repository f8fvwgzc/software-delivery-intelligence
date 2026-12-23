//! Naming a workspace secret in a form. A value is typed once, into the dialog that stores it, and
//! never comes back: forms hold names only.

use std::rc::Rc;

use gpui::{AnyElement, App, Context, SharedString, Window};
use sdi_client::models::Role;
use sdi_ui::needs;
use sdi_ui::parts::{Pick, choice};
use sdi_ui::secret::{self, Secrets};

type OnStored = Rc<dyn Fn(SharedString, &mut Window, &mut App)>;

/// The control of a field that names a secret: those there are, and a way to store a new one.
pub fn secret_choice<V: 'static>(
    id: &'static str,
    chosen: &str,
    optional: bool,
    secrets: &Secrets,
    on_pick: impl Fn(&mut V, SharedString, &mut Context<V>) + 'static,
    cx: &Context<V>,
) -> AnyElement {
    let view = cx.entity();
    let set: OnStored = Rc::new(move |name, _, cx| view.update(cx, |view, cx| on_pick(view, name, cx)));
    let names: Vec<SharedString> = secrets
        .read(cx)
        .value()
        .into_iter()
        .flat_map(|all| all.iter().map(|s| s.name.clone().into()))
        .collect();
    let mut picks = Vec::new();
    if optional {
        let set = set.clone();
        picks.push(Pick::new("None", move |window, cx| set("".into(), window, cx)).chosen(chosen.is_empty()));
    }
    // A name that is not stored, or that may not be read, stays what it is.
    if !chosen.is_empty() && !names.iter().any(|name| name == chosen) {
        picks.push(Pick::new(chosen.to_owned(), |_, _| ()).chosen(true));
    }
    picks.extend(names.iter().map(|name| {
        let (set, picked) = (set.clone(), name.clone());
        Pick::new(name.clone(), move |window, cx| set(picked.clone(), window, cx)).chosen(name == chosen)
    }));
    let secrets = secrets.clone();
    let store = Pick::new("Store a new secret…", move |window, cx| {
        let (secrets, set) = (secrets.clone(), set.clone());
        secret::store(
            &secrets,
            None,
            move |name, window, cx| set(name, window, cx),
            window,
            cx,
        );
    });
    picks.push(store.off(needs(Role::Admin, cx)));
    let words = if chosen.is_empty() {
        "Choose a secret".to_owned()
    } else {
        chosen.to_owned()
    };
    choice(id, words, picks, false)
}
