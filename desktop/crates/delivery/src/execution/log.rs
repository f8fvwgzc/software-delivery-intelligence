//! The log: every event of the execution with what its steps wrote, following the end while it runs.

use std::ops::Range;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Context, FollowMode, IntoElement, ListAlignment, ListState, ParentElement as _,
    SharedString, Styled as _, div, list, px, relative,
};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{EventType, Execution, ExecutionEvent};
use sdi_ui::parts::{Pick, Shape, Status, Tone, dropdown, empty, icon_button, region, segmented};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{icons, toast, words};

use super::ExecutionView;
use super::events::{Grown, Live};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Show {
    #[default]
    Everything,
    /// What the execution decided and did.
    Events,
    /// What the tools wrote.
    Output,
}

impl Show {
    const ALL: [Self; 3] = [Self::Everything, Self::Events, Self::Output];

    fn wants(self, event: &ExecutionEvent) -> bool {
        match self {
            Self::Everything => true,
            Self::Events => event.r#type != EventType::Log,
            Self::Output => event.r#type == EventType::Log,
        }
    }
}

/// What of the log is shown, and where it is scrolled to.
pub struct Log {
    pub step: Option<String>,
    pub show: Show,
    /// Places of the shown events in the list of all.
    rows: Vec<usize>,
    state: ListState,
}

/// The places of the events that a filter lets through.
fn matching(events: &[ExecutionEvent], within: Range<usize>, step: Option<&str>, show: Show) -> Vec<usize> {
    let wanted =
        |event: &ExecutionEvent| show.wants(event) && step.is_none_or(|s| event.step_key.as_deref() == Some(s));
    within.filter(|ix| events.get(*ix).is_some_and(wanted)).collect()
}

/// What went wrong stands out; everything else is ink or grey.
pub fn tone(kind: EventType) -> Tone {
    match kind {
        EventType::StepFailed | EventType::PermissionDenied => Tone::Bad,
        EventType::ApprovalRequested => Tone::Warn,
        _ => Tone::Quiet,
    }
}

impl Log {
    pub fn new() -> Self {
        let state = ListState::new(0, ListAlignment::Top, px(400.));
        state.set_follow_mode(FollowMode::Tail);
        Self {
            step: None,
            show: Show::default(),
            rows: Vec::new(),
            state,
        }
    }

    /// New events came: at the end they are added, so that a place somebody scrolled to stays.
    pub fn grow(&mut self, events: &[ExecutionEvent], grown: Grown) {
        if grown == Grown::Within {
            return self.reset(events);
        }
        let from = self.rows.last().map_or(0, |last| last + 1);
        let new = matching(events, from..events.len(), self.step.as_deref(), self.show);
        let end = self.rows.len();
        self.state.splice(end..end, new.len());
        self.rows.extend(new);
    }

    /// Another filter: another list.
    pub fn reset(&mut self, events: &[ExecutionEvent]) {
        self.rows = matching(events, 0..events.len(), self.step.as_deref(), self.show);
        self.state.reset(self.rows.len());
        self.state.scroll_to_end();
    }
}

impl ExecutionView {
    pub(super) fn filter_log(&mut self, step: Option<String>, show: Show, cx: &mut Context<Self>) {
        self.log.step = step;
        self.log.show = show;
        self.log.reset(&self.events.read(cx).list);
        cx.notify();
    }

    fn log_steps(&self, execution: &Execution, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        let of = |step: Option<&str>| {
            let step = step.and_then(|key| execution.steps.iter().find(|s| s.key == key));
            step.map_or("All steps".to_owned(), |step| step.title.clone())
        };
        let picks = std::iter::once(None)
            .chain(execution.steps.iter().map(|step| Some(step.key.clone())))
            .map(|step| {
                let (view, words) = (view.clone(), of(step.as_deref()));
                let chosen = step == self.log.step;
                Pick::new(words, move |_, cx| {
                    let step = step.clone();
                    view.update(cx, |this, cx| this.filter_log(step, this.log.show, cx))
                        .ok();
                })
                .chosen(chosen)
            })
            .collect();
        dropdown("log-step", of(self.log.step.as_deref()), picks)
    }

    fn log_bar(&self, execution: &Execution, cx: &mut Context<Self>) -> AnyElement {
        let at = Show::ALL.iter().position(|show| *show == self.log.show).unwrap_or(0);
        let view = cx.entity().downgrade();
        let pick = move |ix: usize, _: &mut gpui::Window, cx: &mut App| {
            let show = Show::ALL.get(ix).copied().unwrap_or_default();
            view.update(cx, |this, cx| this.filter_log(this.log.step.clone(), show, cx))
                .ok();
        };
        let live = match self.events.read(cx).live {
            Live::Off => None,
            Live::On => Some(Status::new("Live", Tone::Accent).busy(true)),
            Live::Lost => {
                Some(Status::new("Connecting again", Tone::Warn).tip("New lines appear when the connection is back"))
            }
        };
        let copy =
            icon_button("copy", icons::copy(), "Copy what is shown").on_click(cx.listener(|this, _, window, cx| {
                let events = &this.events.read(cx).list;
                let text = this.log.rows.iter().filter_map(|ix| events.get(*ix)).map(line);
                let text = text.collect::<Vec<_>>().join("\n");
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                toast::ok("Copied", window, cx);
            }));
        let end = icon_button("end", icons::down(), "To the end").on_click(cx.listener(|this, _, _, cx| {
            this.log.state.scroll_to_end();
            cx.notify();
        }));
        h_flex()
            .w_full()
            .flex_none()
            .px(theme::SM)
            .pb(theme::SM)
            .gap(theme::SM)
            .child(self.log_steps(execution, cx))
            .child(segmented("log-show", ["Everything", "Events", "Output"], at, pick))
            .child(div().flex_1())
            .children(live)
            .child(h_flex().flex_none().child(copy).child(end))
            .into_any_element()
    }

    pub(super) fn log(&self, execution: &Execution, cx: &mut Context<Self>) -> AnyElement {
        let before = self.events.read(cx).before.clone();
        let lines = region(&before, Shape::Text(8), cx, |_, cx| {
            if self.log.rows.is_empty() {
                let text = "What the steps do and write appears here as it happens.";
                return empty(icons::terminal(), "Nothing to read yet", text, None, cx);
            }
            let events = self.events.clone();
            let rows = self.log.rows.clone();
            let titles: Vec<(String, SharedString)> = (execution.steps.iter())
                .map(|step| (step.key.clone(), step.title.clone().into()))
                .collect();
            let of_one = self.log.step.is_some();
            let render = move |ix: usize, _: &mut gpui::Window, cx: &mut App| {
                let list = &events.read(cx).list;
                let Some(event) = rows.get(ix).and_then(|at| list.get(*at)) else {
                    return div().into_any_element();
                };
                // The step is named where it changes, not on every line.
                let above = ix
                    .checked_sub(1)
                    .and_then(|ix| rows.get(ix))
                    .and_then(|at| list.get(*at));
                let new = !of_one && above.is_none_or(|above| above.step_key != event.step_key);
                let title = event.step_key.as_ref().filter(|_| new);
                let title = title.and_then(|key| titles.iter().find(|(k, _)| k == key));
                row(event, title.map(|(_, title)| title.clone()), !of_one, cx)
            };
            div()
                .relative()
                .size_full()
                .child(list(self.log.state.clone(), render).size_full())
                .vertical_scrollbar(&self.log.state)
                .into_any_element()
        });
        v_flex()
            .w_full()
            .flex_1()
            .min_h_0()
            .child(self.log_bar(execution, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .border_t_1()
                    .border_color(palette(cx).hairline)
                    .child(lines),
            )
            .into_any_element()
    }
}

fn line(event: &ExecutionEvent) -> String {
    let step = event.step_key.as_deref().unwrap_or("-");
    format!("{}  {step}  {}", words::clock(event.at), event.message.trim_end())
}

/// A line of the log: when, in which step, what.
fn row(event: &ExecutionEvent, step: Option<SharedString>, with_step: bool, cx: &App) -> AnyElement {
    let p = palette(cx);
    let output = event.r#type == EventType::Log;
    let color = match tone(event.r#type) {
        Tone::Quiet if output => p.dim,
        Tone::Quiet => p.ink,
        tone => tone.color(&p),
    };
    h_flex()
        .w_full()
        .items_start()
        .px(theme::SM)
        .py(dp(2.))
        .gap(theme::LG)
        .text_size(theme::CAPTION)
        .line_height(relative(1.6))
        .child(
            div()
                .flex_none()
                .w(dp(56.))
                .font_features(theme::tabular())
                .text_color(p.dim)
                .child(words::clock(event.at)),
        )
        .when(with_step, |s| {
            s.child(
                div()
                    .flex_none()
                    .w(dp(150.))
                    .truncate()
                    .text_color(p.dim)
                    .children(step),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(color)
                .when(output, |s| s.font_family(theme::mono(cx)))
                .child(event.message.trim_end().to_owned()),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn events() -> Vec<ExecutionEvent> {
        let event = |step: Option<&str>, kind| ExecutionEvent {
            step_key: step.map(Into::into),
            r#type: kind,
            ..Default::default()
        };
        vec![
            event(None, EventType::StateChanged),
            event(Some("build"), EventType::StepStarted),
            event(Some("build"), EventType::Log),
            event(Some("test"), EventType::Log),
        ]
    }

    #[test]
    fn the_filters_work_together() {
        let events = events();
        let find = |step, show| matching(&events, 0..events.len(), step, show);
        assert_eq!(find(None, Show::Everything), [0, 1, 2, 3]);
        assert_eq!(find(None, Show::Events), [0, 1]);
        assert_eq!(find(Some("build"), Show::Everything), [1, 2]);
        assert_eq!(find(Some("build"), Show::Output), [2]);
        assert_eq!(matching(&events, 3..9, None, Show::Output), [3]);
    }

    #[test]
    fn new_lines_are_added_to_what_is_shown() {
        let mut log = Log::new();
        let mut events = events();
        log.show = Show::Output;
        log.reset(&events[..3]);
        assert_eq!(log.rows, [2]);
        log.grow(&events, Grown::AtEnd);
        assert_eq!(log.rows, [2, 3]);
        assert_eq!(log.state.item_count(), 2);
        events.remove(0);
        log.grow(&events, Grown::Within);
        assert_eq!(log.rows, [1, 2]);
    }
}
