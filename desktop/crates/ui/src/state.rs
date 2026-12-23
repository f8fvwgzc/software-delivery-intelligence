//! `AppState`: the one entity of the app. Who is signed in to which server, which workspace is
//! open, where in the app the user is, and the stream of changes that keeps every page fresh.
//!
//! Screens reach it through the functions at the end: [`app`], [`api`], [`go`], [`can`], [`say`].
//! Answers of the server do not live here but in [`crate::Query`]s, which listen to [`Changed`].

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{App, AppContext as _, Context, Entity, EventEmitter, Global, SharedString, Task};
use sdi_client::events::{Signal, Stop};
use sdi_client::models::{Me, PlatformEvent, Role, Workspace};
use sdi_client::session::{Cancel, SignIn};
use sdi_client::{ApiError, Client};

use crate::live::{Family, Stale, stale_after};
use crate::prefs::Prefs;
use crate::query::Cache;
use crate::route::Route;
use crate::theme;

/// Places kept for going back.
const HISTORY: usize = 60;
/// Stale answers are refreshed at most this often; those the server has to fetch, less.
const FAST_LANE: Duration = Duration::from_millis(250);
const GATED_LANE: Duration = Duration::from_millis(1_000);
/// How long the window stands still before its frame is saved.
const FRAME_REST: Duration = Duration::from_millis(600);

/// Keeps sessions out of the preferences: in the keychain, or in a file only the user can read.
pub trait SessionStore: Send + Sync {
    fn load(&self, server: &str) -> Option<String>;
    fn save(&self, server: &str, token: &str);
    fn forget(&self, server: &str);
}

/// Forgets everything at the end: pictures and tests.
pub struct NoStore;

impl SessionStore for NoStore {
    fn load(&self, _: &str) -> Option<String> {
        None
    }
    fn save(&self, _: &str, _: &str) {}
    fn forget(&self, _: &str) {}
}

/// How far the app has come with its server.
#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// No server was ever chosen.
    NoServer,
    /// Asking who is signed in.
    Connecting,
    /// Somebody has to sign in; with why the last try failed.
    SignedOut(Option<ApiError>),
    /// The browser has the word.
    SigningIn,
    /// The server does not answer.
    Unreachable(ApiError),
    Ready,
}

/// The stream of changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Live {
    Connecting,
    Open,
    /// Pages are asked for anew by the clock until it is back.
    Lost,
}

/// Answers of these kinds are stale: whoever shows one asks again.
#[derive(Debug, Clone)]
pub struct Changed(pub HashSet<Stale>);

/// One event of the workspace as it came, for a page that shows events themselves.
#[derive(Debug, Clone)]
pub struct Happened(pub PlatformEvent);

pub struct AppState {
    client: Arc<Client>,
    sessions: Arc<dyn SessionStore>,
    pub phase: Phase,
    pub me: Option<Arc<Me>>,
    pub live: Live,
    pub route: Route,
    back: Vec<Route>,
    forward: Vec<Route>,
    pub prefs: Prefs,
    prefs_path: Option<PathBuf>,
    /// Raised by ⌘R: every query asks again.
    pub refreshes: u32,
    stale: HashSet<Stale>,
    gated: HashSet<Stale>,
    cancel_sign_in: Option<Cancel>,
    _connect: Option<Task<()>>,
    _stream: Option<(Stop, Task<()>)>,
    _fast_flush: Option<Task<()>>,
    _gated_flush: Option<Task<()>>,
    _prefs_save: Option<Task<()>>,
}

impl EventEmitter<Changed> for AppState {}
impl EventEmitter<Happened> for AppState {}

/// The app's state as a global.
struct TheApp(Entity<AppState>);

impl Global for TheApp {}

impl AppState {
    /// Installs the state. `prefs_path` is where preferences are kept, `None` keeps none.
    pub fn install(prefs_path: Option<PathBuf>, sessions: Arc<dyn SessionStore>, cx: &mut App) -> Entity<Self> {
        let prefs = prefs_path.as_deref().map(Prefs::load).unwrap_or_default();
        let wanted = std::env::var("SDI_SERVER").ok().or_else(|| prefs.server.clone());
        let client = wanted.as_deref().and_then(|server| Client::new(server).ok());
        let route = prefs.place.as_deref().and_then(Route::parse).unwrap_or_default();
        let phase = if client.is_some() {
            Phase::Connecting
        } else {
            Phase::NoServer
        };
        let client = client.unwrap_or_else(|| Client::new("http://127.0.0.1:8080").expect("a good address"));
        Self::put(Self::with(client, phase, route, prefs, prefs_path, sessions), cx)
    }

    /// Installs a state that is signed in to sample data.
    pub fn install_samples(folder: PathBuf, route: Route, cx: &mut App) -> Entity<Self> {
        let client = Client::samples(folder);
        Self::put(
            Self::with(
                client,
                Phase::Connecting,
                route,
                Prefs::default(),
                None,
                Arc::new(NoStore),
            ),
            cx,
        )
    }

    fn put(state: Self, cx: &mut App) -> Entity<Self> {
        cx.set_global(Cache::default());
        let state = cx.new(|_| state);
        cx.set_global(TheApp(state.clone()));
        if state.read(cx).phase == Phase::Connecting {
            state.update(cx, |s, cx| s.connect(cx));
        }
        state
    }

    fn with(
        client: Client,
        phase: Phase,
        route: Route,
        prefs: Prefs,
        prefs_path: Option<PathBuf>,
        sessions: Arc<dyn SessionStore>,
    ) -> Self {
        Self {
            client: Arc::new(client),
            sessions,
            phase,
            me: None,
            live: Live::Connecting,
            route,
            back: Vec::new(),
            forward: Vec::new(),
            prefs,
            prefs_path,
            refreshes: 0,
            stale: HashSet::new(),
            gated: HashSet::new(),
            cancel_sign_in: None,
            _connect: None,
            _stream: None,
            _fast_flush: None,
            _gated_flush: None,
            _prefs_save: None,
        }
    }

    // ------------------------------------------------------------------------------ the server

    pub fn client(&self) -> Arc<Client> {
        self.client.clone()
    }

    /// Chooses a server. What was open of another one is gone.
    pub fn use_server(&mut self, client: Client, cx: &mut Context<Self>) {
        self.prefs.use_server(client.server());
        self.client = Arc::new(client);
        self.leave(cx);
        self.save_prefs(cx);
        self.connect(cx);
    }

    /// Asks who is signed in, with the session that was kept.
    pub fn connect(&mut self, cx: &mut Context<Self>) {
        if self.client.session().is_none() {
            self.client.set_session(self.sessions.load(self.client.server()));
        }
        if self.client.session().is_none() && !self.client.is_samples() {
            // Ask first whether anything is there at all, so that "sign in" is not offered in vain.
            let client = self.client.clone();
            self.phase = Phase::Connecting;
            self._connect = Some(cx.spawn(async move |this, cx| {
                let health = cx.background_spawn(async move { client.health() }).await;
                this.update(cx, |this, cx| {
                    this.phase = match health {
                        Ok(_) => Phase::SignedOut(None),
                        Err(error) => Phase::Unreachable(error),
                    };
                    cx.notify();
                })
                .ok();
            }));
            return cx.notify();
        }
        let client = self.client.clone();
        client.set_workspace(None);
        self.phase = Phase::Connecting;
        self._connect = Some(cx.spawn(async move |this, cx| {
            let me = cx.background_spawn(async move { client.me() }).await;
            this.update(cx, |this, cx| match me {
                Ok(me) => this.signed_in(me, cx),
                Err(error) if error.is_signed_out() => this.signed_out(cx),
                Err(error) => {
                    this.phase = Phase::Unreachable(error);
                    cx.notify();
                }
            })
            .ok();
        }));
        cx.notify();
    }

    /// Signs in: at once on a development server, else in the browser.
    pub fn sign_in(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        self.phase = Phase::SigningIn;
        self._connect = Some(cx.spawn(async move |this, cx| {
            let started = {
                let client = client.clone();
                cx.background_spawn(async move { client.sign_in() }).await
            };
            let session = match started {
                Ok(SignIn::Done(token)) => Ok(Some(token)),
                Ok(SignIn::Browser(browser)) => {
                    let (url, cancel) = (browser.url.clone(), browser.cancel());
                    this.update(cx, |this, cx| {
                        this.cancel_sign_in = Some(cancel);
                        cx.open_url(&url);
                    })
                    .ok();
                    let client = client.clone();
                    // A thread of its own: it waits for minutes.
                    let (tell, told) = futures::channel::oneshot::channel();
                    std::thread::spawn(move || tell.send(browser.wait(&client)));
                    told.await.unwrap_or(Ok(None))
                }
                Err(error) => Err(error),
            };
            this.update(cx, |this, cx| {
                this.cancel_sign_in = None;
                match session {
                    Ok(Some(token)) => {
                        this.sessions.save(client.server(), &token);
                        client.set_session(Some(token));
                        this.connect(cx);
                        cx.activate(true);
                    }
                    Ok(None) => {
                        this.phase = Phase::SignedOut(None);
                        cx.notify();
                    }
                    Err(error) => {
                        this.phase = Phase::SignedOut(Some(error));
                        cx.notify();
                    }
                }
            })
            .ok();
        }));
        cx.notify();
    }

    /// Gives up a sign-in that waits for the browser.
    pub fn cancel_sign_in(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.cancel_sign_in.take() {
            cancel.now();
        }
        self.phase = Phase::SignedOut(None);
        cx.notify();
    }

    /// Ends the session on the server and here.
    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        cx.background_spawn(async move {
            let _ = client.logout();
            client.set_session(None);
        })
        .detach();
        self.sessions.forget(self.client.server());
        self.leave(cx);
        self.phase = Phase::SignedOut(None);
        cx.notify();
    }

    /// The server does not know the session any more.
    pub(crate) fn signed_out(&mut self, cx: &mut Context<Self>) {
        if matches!(self.phase, Phase::Connecting | Phase::Ready) {
            self.client.set_session(None);
            self.sessions.forget(self.client.server());
            self.leave(cx);
            self.phase = Phase::SignedOut(None);
            cx.notify();
        }
    }

    fn signed_in(&mut self, me: Me, cx: &mut Context<Self>) {
        let kept = self.prefs.workspace.get(self.client.server());
        let known = |id: &String| me.workspaces.iter().any(|w| &w.id == id);
        let workspace = kept
            .filter(|id| known(id))
            .cloned()
            .unwrap_or_else(|| me.current_workspace_id.clone());
        self.client.set_workspace(Some(workspace));
        self.me = Some(Arc::new(me));
        self.phase = Phase::Ready;
        self.open_stream(cx);
        cx.notify();
    }

    /// Reads the user and the workspaces again: a role or a count changed.
    pub fn reload_me(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            if let Ok(me) = cx.background_spawn(async move { client.me() }).await {
                this.update(cx, |this, cx| {
                    this.me = Some(Arc::new(me));
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Drops everything that belongs to a session or a workspace.
    fn leave(&mut self, cx: &mut Context<Self>) {
        self._stream = None;
        self.live = Live::Connecting;
        self.me = None;
        self.stale.clear();
        self.gated.clear();
        self.back.clear();
        self.forward.clear();
        cx.global_mut::<Cache>().clear();
    }

    // --------------------------------------------------------------------------- the workspace

    /// The workspace every request is about.
    pub fn workspace(&self) -> Option<&Workspace> {
        let id = self.client.workspace()?;
        self.me.as_ref()?.workspaces.iter().find(|w| w.id == id)
    }

    /// The user's role in it.
    pub fn role(&self) -> Role {
        self.workspace().map(|w| w.my_role).unwrap_or_default()
    }

    /// Whether the user's role is at least `role`.
    pub fn can(&self, role: Role) -> bool {
        let mine = self.role();
        mine != Role::Unrecognized && mine >= role
    }

    /// Opens another workspace, on its overview.
    pub fn open_workspace(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.client.workspace().as_deref() == Some(id) {
            return;
        }
        let me = self.me.clone();
        self.leave(cx);
        self.me = me;
        self.client.set_workspace(Some(id.to_owned()));
        self.prefs
            .workspace
            .insert(self.client.server().to_owned(), id.to_owned());
        self.route = Route::Overview;
        self.open_stream(cx);
        self.save_prefs(cx);
        cx.notify();
    }

    // -------------------------------------------------------------------------------- changes

    fn open_stream(&mut self, cx: &mut Context<Self>) {
        let (stop, client) = (Stop::default(), self.client.clone());
        let (tell, mut told) = mpsc::unbounded();
        let shared = stop.share();
        self.live = Live::Connecting;
        if client.is_samples() {
            self.live = Live::Open;
            return;
        }
        // It blocks for as long as the workspace is open, so it has a thread of its own.
        std::thread::spawn(move || {
            client.watch_workspace(&shared, |signal| {
                let _ = tell.unbounded_send(signal);
            });
        });
        let task = cx.spawn(async move |this, cx| {
            while let Some(signal) = told.next().await {
                if this.update(cx, |this, cx| this.heard(signal, cx)).is_err() {
                    return;
                }
            }
        });
        self._stream = Some((stop, task));
    }

    fn heard(&mut self, signal: Signal<PlatformEvent>, cx: &mut Context<Self>) {
        match signal {
            Signal::Item(event) => {
                self.touch(stale_after(&event), cx);
                cx.emit(Happened(event));
            }
            Signal::Open { again } => {
                self.live = Live::Open;
                if again {
                    // Whatever happened in between was missed.
                    let all = Family::FAST.into_iter().chain(Family::GATED).map(Stale::all);
                    self.touch(all.collect(), cx);
                }
                cx.notify();
            }
            Signal::Lost(_) => {
                self.live = Live::Lost;
                cx.notify();
            }
            Signal::End(error) => {
                if error.is_some_and(|e| e.is_signed_out()) {
                    self.signed_out(cx);
                } else {
                    self.live = Live::Lost;
                    cx.notify();
                }
            }
        }
    }

    /// Marks answers as stale; they are refreshed in the pace of their lane.
    pub fn touch(&mut self, stale: Vec<Stale>, cx: &mut Context<Self>) {
        for one in stale {
            if one.family.is_gated() {
                self.gated.insert(one)
            } else {
                self.stale.insert(one)
            };
        }
        if !self.stale.is_empty() && self._fast_flush.is_none() {
            // The first of a burst goes at once, the rest together after the pause.
            cx.emit(Changed(std::mem::take(&mut self.stale)));
            self._fast_flush = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FAST_LANE).await;
                this.update(cx, |this, cx| {
                    this._fast_flush = None;
                    this.touch(Vec::new(), cx);
                })
                .ok();
            }));
        }
        if !self.gated.is_empty() && self._gated_flush.is_none() {
            self._gated_flush = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(GATED_LANE).await;
                this.update(cx, |this, cx| {
                    this._gated_flush = None;
                    cx.emit(Changed(std::mem::take(&mut this.gated)));
                })
                .ok();
            }));
        }
    }

    /// ⌘R: everything on the page is asked for anew.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refreshes += 1;
        if matches!(self.phase, Phase::Unreachable(_)) {
            return self.connect(cx);
        }
        let all = Family::FAST.into_iter().chain(Family::GATED).map(Stale::all);
        cx.emit(Changed(all.collect()));
        cx.notify();
    }

    // --------------------------------------------------------------------------------- places

    /// Goes to a place and remembers the one left behind.
    pub fn go(&mut self, route: Route, cx: &mut Context<Self>) {
        if route == self.route {
            return;
        }
        self.back.push(std::mem::replace(&mut self.route, route));
        if self.back.len() > HISTORY {
            self.back.remove(0);
        }
        self.forward.clear();
        self.arrived(cx);
    }

    /// Goes to a place that takes the place of this one: what was here is gone or was a step.
    pub fn go_instead(&mut self, route: Route, cx: &mut Context<Self>) {
        if route != self.route {
            self.route = route;
            self.arrived(cx);
        }
    }

    /// Where [`AppState::go_back`] leads.
    pub fn back_to(&self) -> Option<&Route> {
        self.back.last()
    }

    /// Where [`AppState::go_forward`] leads.
    pub fn forward_to(&self) -> Option<&Route> {
        self.forward.last()
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(route) = self.back.pop() {
            self.forward.push(std::mem::replace(&mut self.route, route));
            self.arrived(cx);
        }
    }

    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(route) = self.forward.pop() {
            self.back.push(std::mem::replace(&mut self.route, route));
            self.arrived(cx);
        }
    }

    fn arrived(&mut self, cx: &mut Context<Self>) {
        self.prefs.place = Some(self.route.path());
        self.save_prefs(cx);
        cx.notify();
    }

    // ---------------------------------------------------------------------------- preferences

    pub fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        self.prefs.menu_hidden = !self.prefs.menu_hidden;
        self.save_prefs(cx);
        cx.notify();
    }

    pub fn set_appearance(&mut self, appearance: theme::Appearance, cx: &mut Context<Self>) {
        self.prefs.appearance = appearance;
        self.save_prefs(cx);
        cx.defer(move |cx| theme::set_appearance(appearance, cx));
        cx.notify();
    }

    /// Everything one step larger or smaller, or as usual with `None`.
    pub fn zoom(&mut self, larger: Option<bool>, cx: &mut Context<Self>) {
        let zoom = larger.map_or(1., |up| theme::next_zoom(theme::zoom(cx), up));
        self.prefs.zoom = Some(zoom);
        self.save_prefs(cx);
        cx.defer(move |cx| theme::set_zoom(zoom, cx));
        cx.notify();
    }

    pub fn set_frame(&mut self, frame: [f32; 4], cx: &mut Context<Self>) {
        if self.prefs.frame != Some(frame) {
            self.prefs.frame = Some(frame);
            self.save_prefs(cx);
        }
    }

    /// Saves once the changes pause.
    fn save_prefs(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.prefs_path.clone() else { return };
        self._prefs_save = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FRAME_REST).await;
            if let Ok(prefs) = this.update(cx, |this, _| this.prefs.clone()) {
                cx.background_spawn(async move {
                    if let Err(error) = prefs.save(&path) {
                        eprintln!("sdi: preferences were not saved to {}: {error}", path.display());
                    }
                })
                .await;
            }
        }));
    }
}

// ------------------------------------------------------------------------------- for screens

/// The app's state.
pub fn app(cx: &App) -> Entity<AppState> {
    cx.global::<TheApp>().0.clone()
}

/// The server, for calls on the background executor. Screens use [`crate::Query`] and
/// [`crate::Work`] instead.
pub fn api(cx: &App) -> Arc<Client> {
    app(cx).read(cx).client()
}

/// Goes to a place.
pub fn go(route: Route, cx: &mut App) {
    app(cx).update(cx, |state, cx| state.go(route, cx));
}

/// Goes to a place that takes the place of this one.
pub fn go_instead(route: Route, cx: &mut App) {
    app(cx).update(cx, |state, cx| state.go_instead(route, cx));
}

/// Whether the user's role in the workspace is at least `role`.
pub fn can(role: Role, cx: &App) -> bool {
    app(cx).read(cx).can(role)
}

/// Answers of these kinds changed because of something done here.
pub fn touch(families: impl IntoIterator<Item = Family>, cx: &mut App) {
    let stale = families.into_iter().map(Stale::all).collect();
    app(cx).update(cx, |state, cx| state.touch(stale, cx));
}

/// Why a button is off for this user, or nothing when their role is enough.
pub fn needs(role: Role, cx: &App) -> Option<SharedString> {
    (!can(role, cx)).then(|| format!("You need the {role} role in this workspace").into())
}
