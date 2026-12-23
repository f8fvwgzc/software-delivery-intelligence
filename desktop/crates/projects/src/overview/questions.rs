//! What the scan could not find out. A person answers once; the answer is kept for every scan after.

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, relative,
};
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{Disableable as _, Selectable as _, h_flex, v_flex};
use sdi_client::models::{AnswerQuestionRequest, Question, Role};
use sdi_ui::parts::{Frame, Off as _, Tone, button, note, primary, text_input};
use sdi_ui::theme::{self, dp, palette};
use sdi_ui::{Family, Work, Working, needs, toast, touch};

use super::OverviewView;

pub(super) fn is_open(question: &Question) -> bool {
    question.answered_at.is_none() && question.answered_by.as_deref().unwrap_or_default().is_empty()
}

impl OverviewView {
    /// A form for every open question. One that is half filled in stays as it is.
    pub(super) fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let questions = self.questions.read(cx).value().cloned().unwrap_or_default();
        let open: Vec<&Question> = questions.iter().filter(|q| is_open(q)).collect();
        let before = self.forms.len();
        self.forms.retain(|id, _| open.iter().any(|q| q.id == *id));
        if self.forms.len() < before {
            // An answer is a fact as well.
            self.facts.refetch(cx);
        }
        for question in open {
            if !self.forms.contains_key(&question.id) {
                let form = cx.new(|cx| QuestionForm::new(question.clone(), window, cx));
                self.forms.insert(question.id.clone(), form);
            }
        }
        cx.notify();
    }

    /// The open questions under each other, one of them ready to be answered.
    pub(super) fn questions_frame(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let read = self.questions.read(cx);
        let Some(questions) = read.value().cloned() else {
            // They matter, so it is said when they are missing.
            let words = format!("The questions could not be read. {}", read.error()?);
            return Some(note(Tone::Warn, words, None, cx));
        };
        let open: Vec<&Question> = questions.iter().filter(|q| is_open(q)).collect();
        let first = open.first()?;
        let asked = self
            .asked
            .as_ref()
            .filter(|id| open.iter().any(|q| q.id == **id))
            .unwrap_or(&first.id);
        let p = palette(cx);
        let rows = open.iter().map(|question| {
            let (id, on) = (question.id.clone(), question.id == *asked);
            let name = div()
                .id(SharedString::from(format!("question-{id}")))
                .w_full()
                .px(theme::SM)
                .py(theme::SM)
                .text_color(if on { p.ink } else { p.dim })
                .when(on, |s| s.font_weight(FontWeight::MEDIUM))
                .when(!on, |s| {
                    s.cursor_pointer()
                        .hover(move |s| s.bg(p.hover).text_color(p.ink))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.asked = Some(id.clone());
                            cx.notify();
                        }))
                })
                .child(question.prompt.clone());
            v_flex()
                .w_full()
                .border_t_1()
                .border_color(p.hairline)
                .child(name)
                .children(self.forms.get(&question.id).filter(|_| on).cloned())
        });
        let frame = Frame::new("Questions for you")
            .count(open.len() as i64)
            .hint("The scan could not find these out")
            .flush()
            .children(rows.map(IntoElement::into_any_element).collect::<Vec<_>>());
        Some(frame.into_any_element())
    }
}

/// The answer to one question: one of the offered ones, or own words where the server takes them.
pub(super) struct QuestionForm {
    question: Question,
    choice: Option<SharedString>,
    words: Entity<InputState>,
    error: Option<SharedString>,
    work: Work,
    _subscription: Subscription,
}

impl Working for QuestionForm {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

impl QuestionForm {
    fn new(question: Question, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hint = if question.options.is_empty() {
            "Your answer"
        } else {
            "Or in your own words"
        };
        let words = cx.new(|cx| InputState::new(window, cx).placeholder(hint));
        let subscription = cx.subscribe_in(&words, window, |this: &mut Self, _, event: &InputEvent, window, cx| {
            match event {
                InputEvent::Change => {
                    // One answer is sent, never two.
                    if !this.words.read(cx).value().trim().is_empty() {
                        this.choice = None;
                    }
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => this.send(window, cx),
                _ => {}
            }
        });
        Self {
            question,
            choice: None,
            words,
            error: None,
            work: Work::default(),
            _subscription: subscription,
        }
    }

    fn answer(&self, cx: &gpui::App) -> Option<String> {
        let typed = self.words.read(cx).value().trim().to_owned();
        if typed.is_empty() {
            self.choice.as_ref().map(ToString::to_string)
        } else {
            Some(typed)
        }
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(answer) = self.answer(cx).filter(|_| needs(Role::Member, cx).is_none()) else {
            return;
        };
        self.error = None;
        let (id, body) = (self.question.id.clone(), AnswerQuestionRequest { answer });
        self.act_or(
            "answer",
            move |api| api.answer_question(&id, &body),
            |_, _, window, cx| {
                toast::ok("The answer is kept", window, cx);
                // The list of questions and the count beside the project are both of this family.
                touch([Family::Projects], cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl Render for QuestionForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        let off = needs(Role::Member, cx);
        let options = self.question.options.iter().enumerate().map(|(ix, option)| {
            let option = SharedString::from(option.clone());
            let pick = option.clone();
            button(("option", ix), option.clone())
                .selected(self.choice.as_ref() == Some(&option))
                .disabled(off.is_some())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choice = Some(pick.clone());
                    this.words.update(cx, |words, cx| words.set_value("", window, cx));
                    cx.notify();
                }))
        });
        let own_words = self.question.allow_free_text || self.question.options.is_empty();
        let nothing = self
            .answer(cx)
            .is_none()
            .then(|| "Choose or type an answer first".into());
        let send = primary("answer", "Answer")
            .loading(self.work.is("answer"))
            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
            .off(off.clone().or(nothing));
        v_flex()
            .w_full()
            .px(theme::SM)
            .pb(theme::LG)
            .gap(theme::MD)
            .child(
                div()
                    .text_size(theme::CAPTION)
                    .line_height(relative(1.5))
                    .text_color(p.dim)
                    .child(self.question.reason.clone()),
            )
            .when(!self.question.options.is_empty(), |s| {
                s.child(h_flex().w_full().flex_wrap().gap(dp(6.)).children(options))
            })
            .child(
                h_flex()
                    .w_full()
                    .gap(theme::SM)
                    .when(own_words, |s| {
                        s.child(
                            div()
                                .flex_1()
                                .max_w(dp(420.))
                                .child(text_input(&self.words).h(dp(26.)).disabled(off.is_some())),
                        )
                    })
                    .child(send),
            )
            .children(
                self.error
                    .clone()
                    .map(|error| div().text_size(theme::CAPTION).text_color(p.bad).child(error)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_the_config_answered_is_not_asked() {
        let mut question = Question::default();
        assert!(is_open(&question));
        question.answered_by = Some("config".into());
        assert!(!is_open(&question));
        question.answered_by = None;
        question.answered_at = Some(Default::default());
        assert!(!is_open(&question));
    }
}
