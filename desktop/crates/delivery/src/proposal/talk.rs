//! The conversation about a proposal. Every message can change what is agreed and how much each part
//! of the score counts, and with that the order of the options.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, relative,
};
use gpui_component::{h_flex, v_flex};
use sdi_client::models::{Constraint, Message, MessageRole, NegotiateRequest, Proposal, Role};
use sdi_ui::parts::{
    Frame, Off as _, Shape, Status, Tag, Tone, button, cell, markdown, more_rows, note, region, text_area, tip,
};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Working as _, needs, toast};

use super::ProposalView;
use crate::proposals::generate_again;
use crate::states;

/// The last question and its answer: with them the place to write stays in sight.
const LAST: usize = 2;
/// Sources under an answer.
const SOURCES: usize = 3;

impl ProposalView {
    pub(super) fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.draft.read(cx).value().trim().to_owned();
        if content.is_empty() || self.sending.is_some() || needs(Role::Member, cx).is_some() {
            return;
        }
        let id = self.id.to_string();
        self.sending = Some(content.clone().into());
        self.refused = None;
        self.draft.update(cx, |draft, cx| draft.set_value("", window, cx));
        let body = NegotiateRequest {
            content: content.clone(),
        };
        self.act_or(
            "talk",
            move |api| api.negotiate(&id, &body),
            |this, answer, window, cx| {
                this.sending = None;
                if let Some(proposal) = answer.proposal {
                    this.proposal.update(cx, |query, cx| query.put(proposal, cx));
                }
                this.messages.update(cx, |query, cx| query.refetch(cx));
                if let Some(decision) = answer.recorded_decision {
                    toast::ok(format!("Recorded as a decision: {}", decision.title), window, cx);
                }
            },
            move |this, error, window, cx| {
                // The words are not lost: they go back to where they were written.
                this.sending = None;
                this.refused = Some(error.to_string().into());
                this.draft.update(cx, |draft, cx| draft.set_value(content, window, cx));
            },
            window,
            cx,
        );
    }

    pub(super) fn talk(&self, proposal: &Proposal, cx: &mut Context<Self>) -> AnyElement {
        let messages = region(&self.messages, Shape::Text(5), cx, |messages, cx| {
            self.thread(messages, states::is_open(proposal.status), cx)
        });
        let count = self.messages.read(cx).value().map_or(0, |m| m.len());
        let mut frame = Frame::new("Conversation").child(messages);
        if count > 0 {
            frame = frame.count(count);
        }
        frame.child(self.composer(proposal, cx)).into_any_element()
    }

    fn thread(&self, messages: &[Message], open: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        if messages.is_empty() && self.sending.is_none() {
            if !open {
                return div().into_any_element();
            }
            return div()
                .text_size(theme::CAPTION)
                .line_height(relative(1.5))
                .text_color(p.dim)
                .child("Ask for something cheaper, more private or more specific. The options are ranked again with every answer.")
                .into_any_element();
        }
        let hidden = if self.all_messages {
            0
        } else {
            messages.len().saturating_sub(LAST)
        };
        let earlier = (hidden > 0).then(|| {
            more_rows(
                "earlier",
                format!("{hidden} earlier"),
                cx.listener(|this, _, _, cx| {
                    this.all_messages = true;
                    cx.notify();
                }),
                cx,
            )
        });
        v_flex()
            .w_full()
            .gap(dp(14.))
            .children(earlier)
            .children(messages.iter().skip(hidden).map(|m| message(m, cx)))
            .children(self.sending.clone().map(|words| {
                v_flex()
                    .gap(theme::SM)
                    .child(said(words, cx))
                    .child(Status::new("Ranking the options again", Tone::Accent).busy(true))
            }))
            .into_any_element()
    }

    fn composer(&self, proposal: &Proposal, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        if !states::is_open(proposal.status) {
            return v_flex()
                .items_start()
                .gap(theme::SM)
                .text_size(theme::CAPTION)
                .text_color(p.dim)
                .child("This proposal is closed.")
                .child(generate_again(proposal.project_id.clone(), cx))
                .into_any_element();
        }
        let empty = self.draft.read(cx).value().trim().is_empty();
        let send = button("send", "Send")
            .loading(self.sending.is_some())
            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
            .off(needs(Role::Member, cx).or_else(|| empty.then(|| "Write a message first".into())));
        v_flex()
            .w_full()
            .gap(theme::SM)
            .children(self.refused.clone().map(|why| note(Tone::Bad, why, None, cx)))
            .child(text_area(&self.draft))
            .child(
                h_flex()
                    .w_full()
                    .gap(theme::SM)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(theme::LABEL)
                            .text_color(p.dim)
                            .child("⏎ sends, ⇧⏎ starts a new line"),
                    )
                    .child(send),
            )
            .into_any_element()
    }
}

/// What the user wrote.
fn said(words: impl Into<SharedString>, cx: &App) -> AnyElement {
    let p = palette(cx);
    h_flex()
        .w_full()
        .justify_end()
        .child(
            div()
                .min_w_0()
                .max_w(relative(0.9))
                .px(dp(10.))
                .py(dp(6.))
                .rounded(theme::RADIUS_ROW)
                .bg(p.fill)
                .text_size(theme::BODY)
                .line_height(relative(1.45))
                .child(words.into()),
        )
        .into_any_element()
}

fn message(message: &Message, cx: &App) -> AnyElement {
    let p = palette(cx);
    match message.role {
        MessageRole::User => said(message.content.clone(), cx),
        MessageRole::Assistant => {
            let more = message.references.len().saturating_sub(SOURCES);
            let sources = message
                .references
                .iter()
                .take(SOURCES)
                .map(|source| {
                    Tag::new(source.label.clone())
                        .tip(source.detail.clone())
                        .into_any_element()
                })
                .chain((more > 0).then(|| {
                    let rest: Vec<&str> = message.references[SOURCES..].iter().map(|r| r.label.as_str()).collect();
                    Tag::new(format!("{more} more")).tip(rest.join(", ")).into_any_element()
                }));
            v_flex()
                .w_full()
                .gap(dp(6.))
                .when(message.changed_recommendation, |s| {
                    s.child(Status::new("Recommends another option now", Tone::Accent))
                })
                .child(markdown(
                    SharedString::from(format!("message-{}", message.id)),
                    message.content.clone(),
                    cx,
                ))
                .when(!message.references.is_empty(), |s| {
                    s.child(h_flex().w_full().flex_wrap().gap(theme::XS).children(sources))
                })
                .child(div().text_size(theme::LABEL).child(cell::ago(message.created_at, cx)))
                .into_any_element()
        }
        _ => div()
            .w_full()
            .text_size(theme::CAPTION)
            .line_height(relative(1.45))
            .text_color(p.dim)
            .child(message.content.clone())
            .into_any_element(),
    }
}

/// Where a constraint comes from: the request, or a message of the conversation.
fn origin(constraint: &Constraint, messages: &[Message]) -> SharedString {
    match messages.iter().find(|m| m.id == constraint.source_message_id) {
        Some(message) => format!("From “{}”", message.content.trim()).into(),
        None => "From the request or the project's settings".into(),
    }
}

/// What the options have to respect.
pub fn agreed(constraints: &[Constraint], messages: &[Message], cx: &App) -> AnyElement {
    use gpui::{InteractiveElement as _, StatefulInteractiveElement as _};
    let p = palette(cx);
    let rows = constraints.iter().enumerate().map(|(ix, constraint)| {
        div()
            .id(("agreed", ix))
            .w_full()
            .px(theme::SM)
            .py(theme::SM)
            .border_t_1()
            .border_color(p.hairline)
            .text_size(theme::BODY)
            .line_height(relative(1.45))
            .child(constraint.description.clone())
            .tooltip(tip(origin(constraint, messages)))
    });
    Frame::new("Agreed")
        .count(constraints.len())
        .flush()
        .child(v_flex().w_full().children(rows))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_constraint_says_where_it_comes_from() {
        let messages = [Message {
            id: "m1".into(),
            content: "Private networking only ".into(),
            ..Default::default()
        }];
        let from = |id: &str| {
            let constraint = Constraint {
                source_message_id: id.into(),
                ..Default::default()
            };
            origin(&constraint, &messages)
        };
        assert_eq!(from("m1"), "From “Private networking only”");
        assert_eq!(from(""), "From the request or the project's settings");
    }
}
