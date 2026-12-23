//! The gateway's REST API and event streams, for the desktop app. No UI in here, so it is also what
//! CI runs against a real stack (`tests/live.rs`).
//!
//! - [`Client`] is blocking and cheap to share behind an `Arc`: call it off the main thread.
//! - `models.rs` and `api.rs` are written from `contracts/openapi.json` by `sdi-client-codegen`.
//! - [`events`] reads the Server-Sent Events, [`session`] signs in.
//! - [`Client::samples`] answers from JSON files instead of a gateway, for pictures and tests.

mod api;
pub mod events;
mod http;
#[macro_use]
mod macros;
pub mod models;
mod samples;
pub mod session;

pub use api::*;
pub use http::{ApiError, Client, Result, normalize_server, seg};
