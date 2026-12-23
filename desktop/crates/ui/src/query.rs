//! One answer of the server, kept fresh: what a page reads.
//!
//! ```ignore
//! let projects = Query::new(Fetch::new("projects", |api| api.list_projects()).on([Family::Projects]), cx);
//! cx.observe(&projects, |_, _, cx| cx.notify()).detach();       // in the view's `new`
//! region(&self.projects, Shape::Rows(6), cx, |projects, cx| …)  // in its `render`
//! ```
//!
//! - It asks when it is made, again whenever its families change in the workspace, and by the clock
//!   while the stream of changes is down.
//! - The last answer to each key is kept for the session, so a page that is opened again shows at
//!   once what it knew and then what is new. An equal answer notifies nobody.
//! - A failed refresh keeps the last answer and says so ([`Query::error`]).

use std::any::Any;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, AppContext as _, Context, Entity, Global, SharedString, Subscription, Task};
use sdi_client::{ApiError, Client, Result};

use crate::live::Family;
use crate::state::{Changed, Live, Phase, Refresh, app};

/// An answer this young is not asked for again when its page is opened.
const FRESH: Duration = Duration::from_secs(2);
/// How often pages ask while the stream of changes is down.
const WITHOUT_STREAM: Duration = Duration::from_secs(15);

/// The last answers, by key. Cleared with the workspace.
#[derive(Default)]
pub struct Cache(HashMap<SharedString, (Arc<dyn Any + Send + Sync>, Instant)>);

impl Global for Cache {}

impl Cache {
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// How an answer is asked for.
pub struct Fetch<T> {
    key: SharedString,
    call: Arc<dyn Fn(&Client) -> Result<T> + Send + Sync>,
    families: Vec<Family>,
    scope: Option<SharedString>,
    every: Option<Arc<dyn Fn(&T) -> Option<Duration>>>,
}

impl<T> Clone for Fetch<T> {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            call: self.call.clone(),
            families: self.families.clone(),
            scope: self.scope.clone(),
            every: self.every.clone(),
        }
    }
}

impl<T> Fetch<T> {
    /// `key` names the answer in the whole app: everything the call depends on is in it.
    pub fn new(key: impl Into<SharedString>, call: impl Fn(&Client) -> Result<T> + Send + Sync + 'static) -> Self {
        Self {
            key: key.into(),
            call: Arc::new(call),
            families: Vec::new(),
            scope: None,
            every: None,
        }
    }

    /// Asked again when one of these changes.
    pub fn on(mut self, families: impl IntoIterator<Item = Family>) -> Self {
        self.families.extend(families);
        self
    }

    /// The project or application it is about: a gated family's change elsewhere leaves it alone.
    pub fn about(mut self, scope: impl Into<SharedString>) -> Self {
        self.scope = Some(scope.into());
        self
    }

    /// Asked again after a pause that depends on the answer; `None` when it does not change by itself.
    pub fn every(mut self, pause: impl Fn(&T) -> Option<Duration> + 'static) -> Self {
        self.every = Some(Arc::new(pause));
        self
    }
}

/// See the module's words.
pub struct Query<T> {
    fetch: Fetch<T>,
    value: Option<Arc<T>>,
    error: Option<ApiError>,
    loading: bool,
    /// It changed while the answer was under way.
    again: bool,
    _call: Option<Task<()>>,
    _clock: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl<T: PartialEq + Send + Sync + 'static> Query<T> {
    pub fn new(fetch: Fetch<T>, cx: &mut App) -> Entity<Self> {
        let state = app(cx);
        cx.new(|cx| {
            let subscriptions = vec![
                cx.subscribe(&state, |this: &mut Self, _, changed: &Changed, cx| {
                    let touched = |family: &Family| {
                        changed
                            .0
                            .iter()
                            .any(|stale| stale.touches(*family, this.fetch.scope.as_ref()))
                    };
                    if this.fetch.families.iter().any(touched) {
                        this.refetch(cx);
                    }
                }),
                cx.subscribe(&state, |this: &mut Self, _, _: &Refresh, cx| this.refetch(cx)),
            ];
            let mut this = Self {
                fetch,
                value: None,
                error: None,
                loading: false,
                again: false,
                _call: None,
                _clock: None,
                _subscriptions: subscriptions,
            };
            this.start(cx);
            this
        })
    }

    /// Shows the last answer to the key, and asks unless that is still fresh.
    fn start(&mut self, cx: &mut Context<Self>) {
        let kept = cx.global::<Cache>().0.get(&self.fetch.key).cloned();
        let mut fresh = false;
        if let Some((value, at)) = kept
            && let Ok(value) = value.downcast::<T>()
        {
            self.value = Some(value);
            fresh = at.elapsed() < FRESH;
        }
        if fresh { self.wind(cx) } else { self.refetch(cx) }
    }

    /// Asks for something else from now on: another filter, more rows. What is shown stays until the
    /// new answer is there, unless that is known already.
    pub fn ask(&mut self, fetch: Fetch<T>, cx: &mut Context<Self>) {
        if fetch.key == self.fetch.key {
            return;
        }
        self.fetch = fetch;
        self.error = None;
        // An answer under way is one to the question before.
        self._call = None;
        self.loading = false;
        self.again = false;
        self.start(cx);
        cx.notify();
    }

    /// Asks again now.
    pub fn refetch(&mut self, cx: &mut Context<Self>) {
        if self.loading {
            self.again = true;
            return;
        }
        self.loading = true;
        self.again = false;
        let (client, call) = (app(cx).read(cx).client(), self.fetch.call.clone());
        self._call = Some(cx.spawn(async move |this, cx| {
            let answer = cx.background_spawn(async move { call(&client) }).await;
            this.update(cx, |this, cx| this.answered(answer, cx)).ok();
        }));
        cx.notify();
    }

    fn answered(&mut self, answer: Result<T>, cx: &mut Context<Self>) {
        self.loading = false;
        match answer {
            Ok(value) => {
                self.error = None;
                if self.value.as_deref() != Some(&value) {
                    self.value = Some(Arc::new(value));
                }
                if let Some(value) = &self.value {
                    cx.global_mut::<Cache>()
                        .0
                        .insert(self.fetch.key.clone(), (value.clone(), Instant::now()));
                }
            }
            Err(error) => {
                if error.is_signed_out() {
                    app(cx).update(cx, |state, cx| state.signed_out(cx));
                }
                self.error = Some(error);
            }
        }
        cx.notify();
        if self.again {
            self.refetch(cx);
        } else {
            self.wind(cx);
        }
    }

    /// Sets the clock for the next time.
    fn wind(&mut self, cx: &mut Context<Self>) {
        let own = self.value.as_ref().and_then(|value| self.fetch.every.as_ref()?(value));
        let live = !self.fetch.families.is_empty();
        if own.is_none() && !live {
            self._clock = None;
            return;
        }
        self._clock = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(own.unwrap_or(WITHOUT_STREAM)).await;
                let asked = this.update(cx, |this, cx| {
                    let state = app(cx).read(cx);
                    let ask = own.is_some() || (state.live == Live::Lost && state.phase == Phase::Ready);
                    if ask {
                        this.refetch(cx);
                    }
                    ask
                });
                if asked.unwrap_or(true) {
                    return;
                }
            }
        }));
    }

    /// Puts an answer in: one that a change gave back.
    pub fn put(&mut self, value: T, cx: &mut Context<Self>) {
        self._call = None;
        self.loading = false;
        self.answered(Ok(value), cx);
    }
}

impl<T> Query<T> {
    /// The last answer.
    pub fn value(&self) -> Option<&Arc<T>> {
        self.value.as_ref()
    }

    /// Why the last try failed.
    pub fn error(&self) -> Option<&ApiError> {
        self.error.as_ref()
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }
}

/// Changes: calls that do something, one at a time per key.
///
/// ```ignore
/// self.act("approve", move |api| api.decide_approval(&id, &body), |this, approval, window, cx| {
///     toast::ok("Approved", window, cx);
/// }, window, cx);
/// Button::new("approve").loading(self.work.is("approve"))
/// ```
#[derive(Default)]
pub struct Work(HashMap<SharedString, Task<()>>);

impl Work {
    /// Whether the call with this key is under way.
    pub fn is(&self, key: &str) -> bool {
        self.0.contains_key(key)
    }

    /// Whether any call is under way.
    pub fn any(&self) -> bool {
        !self.0.is_empty()
    }
}

/// A view that changes things on the server.
pub trait Working: Sized + 'static {
    fn work(&mut self) -> &mut Work;

    /// Calls the server; a failure is shown as a message.
    fn act<R: Send + 'static>(
        &mut self,
        key: impl Into<SharedString>,
        call: impl FnOnce(&Client) -> Result<R> + Send + 'static,
        done: impl FnOnce(&mut Self, R, &mut gpui::Window, &mut Context<Self>) + 'static,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.act_or(
            key,
            call,
            done,
            |_, error, window, cx| crate::toast::failed(&error, window, cx),
            window,
            cx,
        );
    }

    /// Calls the server; `failed` decides what a failure does, in a form for instance.
    fn act_or<R: Send + 'static>(
        &mut self,
        key: impl Into<SharedString>,
        call: impl FnOnce(&Client) -> Result<R> + Send + 'static,
        done: impl FnOnce(&mut Self, R, &mut gpui::Window, &mut Context<Self>) + 'static,
        failed: impl FnOnce(&mut Self, ApiError, &mut gpui::Window, &mut Context<Self>) + 'static,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let key = key.into();
        if self.work().is(&key) {
            return;
        }
        let client = app(cx).read(cx).client();
        let task = cx.spawn_in(window, {
            let key = key.clone();
            async move |this, cx| {
                let answer = cx.background_spawn(async move { call(&client) }).await;
                this.update_in(cx, |this, window, cx| {
                    let task = this.work().0.remove(&key);
                    match answer {
                        Ok(value) => done(this, value, window, cx),
                        Err(error) => {
                            if error.is_signed_out() {
                                app(cx).update(cx, |state, cx| state.signed_out(cx));
                            }
                            failed(this, error, window, cx);
                        }
                    }
                    cx.notify();
                    // This task: it ends by itself.
                    if let Some(task) = task {
                        task.detach();
                    }
                })
                .ok();
            }
        });
        self.work().0.insert(key, task);
        cx.notify();
    }
}
