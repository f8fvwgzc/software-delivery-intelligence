//! The events of an execution: what happened before is asked for once, what happens from now on is
//! streamed. The log and the steps read them from here.

use std::cmp::Ordering;
use std::future::poll_fn;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Poll, Waker};

use gpui::{Context, Entity, EventEmitter, SharedString, Subscription, Task};
use sdi_client::events::{Signal, Stop};
use sdi_client::models::{EventType, ExecutionEvent};
use sdi_client::{Client, ListEventsQuery, Result};
use sdi_ui::{Family, Fetch, Query, api, touch};

use crate::states;

/// Events of one answer.
const PAGE: i64 = 500;

/// Where a thread puts what it hears and the window's side waits for it.
struct Mailbox<T>(Arc<Mutex<(Vec<T>, Option<Waker>)>>);

impl<T> Clone for Mailbox<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Mailbox<T> {
    fn new() -> Self {
        Self(Arc::new(Mutex::new((Vec::new(), None))))
    }

    fn put(&self, item: T) {
        let waker = {
            let mut inside = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            inside.0.push(item);
            inside.1.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    /// Everything that has arrived since the last time, at least one.
    async fn take(&self) -> Vec<T> {
        poll_fn(|cx| {
            let mut inside = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if inside.0.is_empty() {
                inside.1 = Some(cx.waker().clone());
                Poll::Pending
            } else {
                Poll::Ready(std::mem::take(&mut inside.0))
            }
        })
        .await
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Live {
    /// Nothing is streamed: it is over, or not read yet.
    Off,
    On,
    Lost,
}

/// How the list of events changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grown {
    /// New ones at the end.
    AtEnd,
    /// Something was added in between.
    Within,
}

pub struct Events {
    id: SharedString,
    pub before: Entity<Query<Vec<ExecutionEvent>>>,
    pub list: Vec<ExecutionEvent>,
    pub live: Live,
    stream: Option<(Stop, Task<()>)>,
    _subscription: Subscription,
}

impl EventEmitter<Grown> for Events {}

/// All events there are, page by page.
fn all(api: &Client, id: &str) -> Result<Vec<ExecutionEvent>> {
    let mut list: Vec<ExecutionEvent> = Vec::new();
    loop {
        let query = ListEventsQuery {
            after_seq: list.last().map(|event| event.seq),
            limit: Some(PAGE),
        };
        let page = api.list_events(id, &query)?;
        let full = page.len() as i64 >= PAGE;
        let further = merge(&mut list, page).is_some();
        if !(full && further) {
            return Ok(list);
        }
    }
}

/// Adds events by their number, each once: an answer and the stream can both bring the same.
fn merge(list: &mut Vec<ExecutionEvent>, more: Vec<ExecutionEvent>) -> Option<Grown> {
    let mut grown = None;
    for event in more {
        match list.last().map_or(Ordering::Less, |last| last.seq.cmp(&event.seq)) {
            Ordering::Less => {
                list.push(event);
                grown.get_or_insert(Grown::AtEnd);
            }
            Ordering::Equal => {}
            Ordering::Greater => {
                if let Err(at) = list.binary_search_by_key(&event.seq, |e| e.seq) {
                    list.insert(at, event);
                    grown = Some(Grown::Within);
                }
            }
        }
    }
    grown
}

impl Events {
    pub fn new(id: SharedString, cx: &mut Context<Self>) -> Self {
        let of = id.to_string();
        let before = Query::new(
            Fetch::new(format!("execution/{id}/events"), move |api| all(api, &of)),
            cx,
        );
        let subscription = cx.observe(&before, |this, _, cx| this.read(cx));
        let mut this = Self {
            id,
            before,
            list: Vec::new(),
            live: Live::Off,
            stream: None,
            _subscription: subscription,
        };
        // The answer can be there already, from the last time the page was open.
        this.read(cx);
        this
    }

    fn read(&mut self, cx: &mut Context<Self>) {
        let Some(events) = self.before.read(cx).value().cloned() else {
            cx.notify();
            return;
        };
        self.add(events.to_vec(), cx);
        if self.stream.is_none() {
            self.follow(cx);
        }
        cx.notify();
    }

    fn add(&mut self, events: Vec<ExecutionEvent>, cx: &mut Context<Self>) {
        // A log line changes nothing but the log; everything else moves the steps.
        let last = self.list.last().map_or(0, |event| event.seq);
        let moved = self.stream.is_some() && events.iter().any(|e| e.seq > last && e.r#type != EventType::Log);
        if moved {
            touch([Family::Executions, Family::Approvals], cx);
        }
        if let Some(grown) = merge(&mut self.list, events) {
            cx.emit(grown);
            cx.notify();
        }
    }

    /// Listens to what comes after the last event, until the execution is over.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let client = api(cx);
        let over = self.list.last().is_some_and(|event| states::is_over(event.status));
        if over || client.is_samples() {
            return;
        }
        let (stop, mailbox) = (Stop::default(), Mailbox::new());
        let (shared, post, id) = (stop.share(), mailbox.clone(), self.id.clone());
        let seq = self.list.last().map_or(0, |event| event.seq);
        // It blocks for as long as the page is open, so it has a thread of its own.
        std::thread::spawn(move || client.watch_execution(&id, seq, &shared, |signal| post.put(signal)));
        let task = cx.spawn(async move |this, cx| {
            loop {
                let signals = mailbox.take().await;
                let over = this.update(cx, |this, cx| this.heard(signals, cx));
                if over.unwrap_or(true) {
                    return;
                }
            }
        });
        self.live = Live::On;
        self.stream = Some((stop, task));
    }

    /// Whether the stream is over.
    fn heard(&mut self, signals: Vec<Signal<ExecutionEvent>>, cx: &mut Context<Self>) -> bool {
        let mut events = Vec::new();
        let mut live = self.live;
        let mut over = false;
        for signal in signals {
            match signal {
                Signal::Item(event) => events.push(event),
                Signal::Open { .. } => live = Live::On,
                Signal::Lost(_) => live = Live::Lost,
                Signal::End(error) => {
                    live = if error.is_some() { Live::Lost } else { Live::Off };
                    over = true;
                }
            }
        }
        self.add(events, cx);
        if live != self.live {
            self.live = live;
            cx.notify();
        }
        if over {
            touch([Family::Executions, Family::Approvals], cx);
        }
        over
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events(seqs: &[i64]) -> Vec<ExecutionEvent> {
        let event = |seq: &i64| ExecutionEvent {
            seq: *seq,
            ..Default::default()
        };
        seqs.iter().map(event).collect()
    }

    #[test]
    fn events_are_kept_once_and_in_order() {
        let mut list = Vec::new();
        let mut add = |seqs: &[i64]| {
            let grown = merge(&mut list, events(seqs));
            let seqs: Vec<i64> = list.iter().map(|e| e.seq).collect();
            (grown, seqs)
        };
        assert_eq!(add(&[1, 2, 5]), (Some(Grown::AtEnd), vec![1, 2, 5]));
        assert_eq!(add(&[2, 5]), (None, vec![1, 2, 5]));
        assert_eq!(add(&[5, 6]), (Some(Grown::AtEnd), vec![1, 2, 5, 6]));
        assert_eq!(add(&[4, 7]), (Some(Grown::Within), vec![1, 2, 4, 5, 6, 7]));
    }

    #[test]
    fn what_a_thread_posts_arrives_together_and_in_order() {
        let mailbox = Mailbox::new();
        let mut waiting = Box::pin(mailbox.take());
        let mut cx = std::task::Context::from_waker(Waker::noop());
        assert!(waiting.as_mut().poll(&mut cx).is_pending());
        let post = mailbox.clone();
        let thread = std::thread::spawn(move || (0..3).for_each(|n| post.put(n)));
        assert!(thread.join().is_ok());
        assert_eq!(waiting.as_mut().poll(&mut cx), Poll::Ready(vec![0, 1, 2]));
    }
}
