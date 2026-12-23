# SDI.app: design and how a screen is written

The native desktop app of Software Delivery Intelligence, in Rust with [GPUI](https://www.gpui.rs) and
gpui-component. It is a client of the gateway's REST API and event streams and nothing else.

## 1. Decisions

| Topic | Decision |
|---|---|
| Stack | `gpui =0.3.0`, `gpui_platform =0.3.0` (`font-kit`, `runtime_shaders`), `gpui-component =1.0.0`, pinned exactly; Rust 1.100.1 in `rust-toolchain.toml`. |
| Workspace | `desktop/` is its own Cargo workspace; the services never build GPUI. |
| Crates | `client` (HTTP, streams, sign-in, no UI), `ui` (theme, parts, state, queries, routes), `shell` (window, sidebar, search, sign-in, the picture tool), one crate per group of screens with an `open(route, window, cx)`, `app` (puts them together). A screen crate depends on `ui` and never on another screen crate. |
| API types | `client/src/{models,api}.rs` are written from `contracts/openapi.json` by `scripts/api-contract.sh`. Never edit them, never write a model by hand. |
| Threads | Every call blocks and runs on the background executor through `Query` or `Working::act`. Nothing blocks a frame. |
| Freshness | Pages show the last answer at once and refresh when the workspace's event stream says that it changed (`ui/src/live.rs`). |

## 2. Layout

```
┌──────────────┬────────────────────────────────────────────────┐
│ ● ● ●      ▯ │ ‹ ›  Approvals   Approving resumes the exe…  ▢ │ 42, the page's bar
│              ├────────────────────────────────────────────────┤
│ ■ acme    ⌄  │                                                │
│ ⌂ Home       │  Waiting for a decision  2                     │
│ ⎍ Approvals 2│  ────────────────────────────────────────────  │
│ …            │  Deploy to staging            Reject  Approve  │
│ Projects   + │  ────────────────────────────────────────────  │
│ ▪ web        │                                                │
├──────────────┤                                                │
│ ● octocat  ⚙ │                                                │
└──────────────┴────────────────────────────────────────────────┘
   220 (⌘B)       the rest, at least 760 wide (window 980×640 at least)
```

- **One sidebar.** Six parts of the app, the projects, the user and the settings. A project and the settings have a
  menu of their own that takes its place, with the way back over it. Never a second sidebar, never an icon rail.
- **Few entries.** Pages that belong together are one entry, and the page's bar switches between them
  (`Route::views`): Home is Overview, Activity and System; Pipeline is Pipeline and Metrics.
- **The bar** is the top of the window: back and forward, where one is, a few quiet words, the actions. `Page` draws
  it and finds the parent and the views by the route. There is no search field: ⌘K opens it over any page.
- **Zoom**: ⌘+, ⌘− and ⌘0 make everything larger or smaller, 80 % to 175 %.

## 3. Design system

Calm and light: white, near-black, a few greys, thin light lines, small type. Everything visible comes from
`ui/src/theme.rs` and `ui/src/parts/`. A screen never writes a colour, a font size, a radius or a distance that is not
there. What two screens could want becomes a part.

- **Lengths** are `theme::dp(…)` and the constants made with it, never `px(…)`: they grow with the zoom. `gpui::px` is
  for one-pixel lines and inside canvases, where `theme::to_px(dp(…), cx)` turns a length into pixels.
- **Colour** means something or is not there. Text is `ink` or `dim`. The one blue (`accent`) is for links and for what
  is running. Green, amber and red are dots beside a word (`Status`, `Tag`), or the text of an error; never grounds,
  icons or frames. The main button is black. Charts and maps use `series`: blues and greys.
- **Type** is Inter: `TITLE` 17, `HEADING` 14, `BODY` 12.5, `CAPTION` 11.5, `LABEL` 10.5; regular, medium for names,
  semibold for the heading only. Mono for ids, paths, commits, code. Numbers that change in place are tabular.
  Sentence case everywhere, no capitals, no exclamation marks.
- **Lines, not boxes.** A page is frames under each other: a name, then rows with a thin line over each. No cards, no
  borders around things, no shadows, no grey bands. What needs a ground (code, a note) uses `muted` or `fill`.
- **Space**: 4 px grid (`XS` 4, `SM` 8, `MD` 12, `LG` 16, `XL` 20, `XXL` 24). `Page` and `Frame` place everything; 6
  between an icon and its text.
- **Controls** are 26 high, 30 in forms. One `primary` per page or row at most. Destructive verbs ask first (`confirm`).
- **Icons**: `icons.rs` only; one idea has one icon in the whole app. `theme::ICON` in rows and buttons,
  `theme::ICON_INLINE` within text. An icon that is the same in every row says nothing: leave it out.
- **Frames**: `Frame::new("Title")` around every region. Lists, tables and `switch_row`s are `flush`; text and forms
  are not.
- **Things with a name** (a proposal, a review, an execution) have a short title in the bar ("#42") and their whole name
  as `Page::heading`, with `lead` for the state and `facts` under it.
- **States**: every region loads with a skeleton in its final shape, is empty with one sentence and the action that
  fills it, and fails with what failed and "Try again": `region` and `region_of` do all three.
- **Words**: plain, short, active. A button is a verb ("Promote", "Try again"). An error says what happened and what to
  do. A disabled control says why (`Off::off`, `needs(Role::Approver, cx)`). Never print an id of a person: `Person`.
- **Text that is cut** ends in "…" and is whole in a tooltip (`tip`; `cell::text` and `ListRow::detail` do it). Give
  every flex child that holds text `min_w_0()`.
- **Narrow windows**: every page works at 980×640 without a horizontal scroll bar. `columns(main, aside, window, cx)`
  puts an aside under the main column when there is no room; `theme::room(window, cx)` is the room there is.

## 4. A screen

```rust
pub struct ApprovalsView { approvals: Entity<Query<Vec<Approval>>>, work: Work, _subscriptions: Vec<Subscription> }

impl ApprovalsView {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let approvals = Query::new(Fetch::new("approvals", |api| api.list_approvals(&Default::default()))
            .on([Family::Approvals]), cx);
        let subscriptions = vec![cx.observe(&approvals, |_, _, cx| cx.notify())];
        Self { approvals, work: Work::default(), _subscriptions: subscriptions }
    }
}
impl Working for ApprovalsView { fn work(&mut self) -> &mut Work { &mut self.work } }

impl Render for ApprovalsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = region_of(&self.approvals, 6, |cx| empty(…), cx, |approvals, cx| …);
        Page::new("Approvals").child(Frame::new("Waiting for a decision").flush().child(list))
    }
}
```

- `Fetch::new(key, …)`: the key names the answer in the whole app and contains everything the call depends on. The same
  key means the same answer: `"projects"`, `"project/{id}"`, `"approvals/pending"`.
- Changes: `self.act("key", move |api| api.…, |this, answer, window, cx| …, window, cx)` in a `cx.listener`. The button
  shows `loading(self.work.is("key"))`. The server's events refresh what changed; where it sends none, call
  `touch([Family::…], cx)` or `query.refetch(cx)`.
- Forms are views of their own in `open_dialog`, end with `dialog_body`, and show the server's refusal under the field it
  is about or in a `note(Tone::Bad, …)`.
- Helpers that take `cx` and return elements return `AnyElement`, never `impl IntoElement` (edition 2024 captures the
  borrow). Copy the palette first: `let p = palette(cx);`. Ids inside loops must differ.
- Files stay under 500 lines: a page is a folder with one file per frame when it grows.
- Pure logic (sorting, mapping an enum to a tone, layout) is a function with a unit test. Rendering is checked by
  pictures, not by tests.

## 5. Looking at a screen

```sh
cargo run -q -p sdi-reviews --example reviews-picture -- /reviews /reviews/r1      # one crate, fixtures/ answers
cargo run -q -p sdi-reviews --example reviews-picture -- --dark --size 980x640 --click 1300,90 /reviews/r1
cargo run -q -p sdi-desktop -- picture --server http://localhost:8080 /projects    # everything, a real server
```

Pictures go to `snapshots/` (not committed). Sample answers are `fixtures/<path with / as _>.json`; `{_}` stands for any
id (`projects_{_}_graph.json`); a query is part of the name when there is a file for it
(`approvals_status_pending.json`). Times in them are as if it were always 2026-12-23T08:30:00Z. Every screen has samples for its full state. Look at each screen light, dark, at
1360×860 and at 980×640, with its dialogs open.

## 6. Checks

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`,
`cargo run -p sdi-client-codegen -- --check`.
