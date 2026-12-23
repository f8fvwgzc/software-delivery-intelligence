# SDI.app

The user interface of Software Delivery Intelligence: a native desktop app in Rust with
[GPUI](https://www.gpui.rs). It talks to an SDI server over REST and one live event stream, and to
nothing else.

```sh
make dev                 # from the repository's root: a server on this machine, and the app
make app                 # only the app; it asks for the server once
make app-bundle          # desktop/dist/SDI.app, for /Applications
```

macOS 12 or newer. The Rust version is pinned in `rust-toolchain.toml`; rustup fetches it.

## Keys

| Key | Does |
|---|---|
| ⌘K | Find a page, a project or an action |
| ⌘1 – ⌘7 | Home, Approvals, Proposals, Executions, Reviews, Knowledge, Projects |
| ⌘[ ⌘] | Back, forward |
| ⌘B | Hide or show the sidebar |
| ⌘= ⌘− ⌘0 | Larger, smaller, normal size |
| ⌘R | Read the page again |
| ⌘, | Settings |

## Where things are

`DESIGN.md` is the brief: how the app looks, what a screen is made of, and how to check one. The
crates are listed in it.

```sh
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -q -p sdi-delivery --example delivery-picture -- /approvals      # draws a page into snapshots/
```

Pictures and `SDI_SAMPLES=fixtures cargo run -p sdi-desktop` show the sample data in `fixtures/`,
without a server.

| Variable | For development |
|---|---|
| `SDI_SERVER` | the server to use instead of the remembered one |
| `SDI_HOME` | the folder for preferences and the development session |
| `SDI_SAMPLES` | a folder of sample answers instead of a server |

`client/src/{api,models}.rs` are generated from `contracts/openapi.json`: change the gateway, then run
`scripts/api-contract.sh`.

The session is kept in the keychain (a development build uses a file only you can read, because its
signature changes with every build).
