//! Server-Sent Events: the workspace's changes, one execution's events, one scan's progress.
//!
//! [`watch`] blocks its thread for as long as the stream is wanted: it reconnects with growing
//! pauses, and tells when it is connected and when not.

use std::io::BufReader;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;

use crate::http::{ApiError, Client, Query, Result, STREAM_LIFE, decode, seg};
use crate::models::{ExecutionEvent, PlatformEvent, Scan};

const FIRST_PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(30);

/// What a stream tells its reader.
#[derive(Debug, Clone, PartialEq)]
pub enum Signal<T> {
    /// Connected. `again` when it was before, so something may have been missed in between.
    Open {
        again: bool,
    },
    Item(T),
    /// The connection is gone; it is tried again by itself.
    Lost(ApiError),
    /// Nothing will come any more: what was watched is over, or the server refuses for good.
    End(Option<ApiError>),
}

/// Stops a stream when it is dropped. The thread ends at the next line, 15 s later at most.
#[derive(Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Client {
    /// Every change in the workspace, until `stop`.
    pub fn watch_workspace(&self, stop: &Stop, tell: impl FnMut(Signal<PlatformEvent>)) {
        let query = |_: Option<&str>| {
            let workspace = self.workspace().unwrap_or_default();
            if workspace.is_empty() {
                Query::none()
            } else {
                Query::none().text("workspace", &workspace)
            }
        };
        watch(self, "/events/stream", query, stop, tell);
    }

    /// The events of an execution after `seq`, until it is over.
    pub fn watch_execution(&self, id: &str, seq: i64, stop: &Stop, tell: impl FnMut(Signal<ExecutionEvent>)) {
        let query = |last: Option<&str>| Query::none().text("afterSeq", last.unwrap_or(&seq.to_string()));
        watch(
            self,
            &format!("/executions/{}/events/stream", seg(id)),
            query,
            stop,
            tell,
        );
    }

    /// The scan after each of its changes, until it is over.
    pub fn watch_scan(&self, id: &str, stop: &Stop, tell: impl FnMut(Signal<Scan>)) {
        watch(
            self,
            &format!("/scans/{}/stream", seg(id)),
            |_| Query::none(),
            stop,
            tell,
        );
    }
}

impl Stop {
    fn is_set(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    /// The same flag, for the thread that reads.
    pub fn share(&self) -> Self {
        Self(self.0.clone())
    }

    /// Stops now.
    pub fn now(&self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn watch<T: DeserializeOwned>(
    client: &Client,
    path: &str,
    query: impl Fn(Option<&str>) -> Query,
    stop: &Stop,
    mut tell: impl FnMut(Signal<T>),
) {
    if client.is_samples() {
        return tell(Signal::Open { again: false });
    }
    let mut pause = FIRST_PAUSE;
    let mut opened = false;
    let mut last_id: Option<String> = None;
    while !stop.is_set() {
        let since = Instant::now();
        let end = client.open_stream(path, &query(last_id.as_deref())).and_then(|body| {
            tell(Signal::Open { again: opened });
            opened = true;
            pause = FIRST_PAUSE;
            read(BufReader::new(body.into_reader()), stop, |event| {
                match event.name.as_str() {
                    "end" => Ok(true),
                    "error" => Err(ApiError::Unreachable("The stream broke off upstream.".into())),
                    _ => {
                        last_id = event.id.or(last_id.take());
                        // An event this version cannot read is not a reason to stop listening.
                        if let Ok(item) = decode(event.data.as_bytes()) {
                            tell(Signal::Item(item));
                        }
                        Ok(false)
                    }
                }
            })
        });
        if stop.is_set() {
            return;
        }
        match end {
            Ok(true) => return tell(Signal::End(None)),
            // The planned end of a connection's life: open the next one at once.
            _ if since.elapsed() >= STREAM_LIFE => continue,
            Ok(false) => tell(Signal::Lost(ApiError::Unreachable("The stream ended.".into()))),
            Err(
                error @ ApiError::Status {
                    status: 400..=428 | 430..=499,
                    ..
                },
            ) => {
                return tell(Signal::End(Some(error)));
            }
            Err(error) => tell(Signal::Lost(error)),
        }
        // Small steps, so that a stop is noticed.
        let until = Instant::now() + pause;
        while Instant::now() < until && !stop.is_set() {
            std::thread::sleep(Duration::from_millis(100));
        }
        pause = (pause * 2).min(LONGEST_PAUSE);
    }
}

/// One event of a stream.
#[derive(Debug, Default, PartialEq)]
struct Event {
    name: String,
    id: Option<String>,
    data: String,
}

/// Reads events until the body ends, `stop`, or `take` says it was the last (`true`).
fn read(reader: impl std::io::BufRead, stop: &Stop, mut take: impl FnMut(Event) -> Result<bool>) -> Result<bool> {
    let mut event = Event::default();
    for line in reader.lines() {
        if stop.is_set() {
            return Ok(false);
        }
        let line = line.map_err(|e| ApiError::Unreachable(format!("The stream broke off: {e}")))?;
        let (field, value) = line.split_once(':').unwrap_or((&line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "" if line.is_empty() => {
                let event = std::mem::take(&mut event);
                if (!event.data.is_empty() || !event.name.is_empty()) && take(event)? {
                    return Ok(true);
                }
            }
            "event" => event.name = value.into(),
            "id" => event.id = Some(value.into()),
            "data" => {
                if !event.data.is_empty() {
                    event.data.push('\n');
                }
                event.data.push_str(value);
            }
            _ => {}
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(text: &str) -> (Vec<Event>, bool) {
        let mut seen = Vec::new();
        let ended = read(text.as_bytes(), &Stop::default(), |event| {
            let last = event.name == "end";
            seen.push(event);
            Ok(last)
        });
        (seen, ended.unwrap())
    }

    #[test]
    fn comments_are_skipped_and_data_lines_joined() {
        let (seen, ended) = events(
            ": open\n\nid: 7\ndata: {\"a\":\ndata: 1}\n\n: keep-alive\n\nevent: end\ndata: {}\n\ndata: late\n\n",
        );
        assert!(ended);
        assert_eq!(seen.len(), 2);
        assert_eq!(
            (seen[0].id.as_deref(), seen[0].data.as_str()),
            (Some("7"), "{\"a\":\n1}")
        );
        assert_eq!(seen[1].name, "end");
    }

    #[test]
    fn a_body_that_just_stops_is_not_the_end_of_what_is_watched() {
        assert!(!events("data: 1\n\n").1);
    }

    #[test]
    fn a_stop_is_seen_at_the_next_line() {
        let stop = Stop::default();
        stop.now();
        let mut taken = 0;
        read("data: 1\n\ndata: 2\n\n".as_bytes(), &stop, |_| {
            taken += 1;
            Ok(false)
        })
        .unwrap();
        assert_eq!(taken, 0);
    }
}
