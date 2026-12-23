//! States and small facts: a tone is a colour with a meaning, a [`Status`] a dot with a word, a
//! [`Tag`] a word in a grey box.

use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Rems, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    relative,
};
use gpui_component::{Icon, h_flex};

use super::text::tip;
use crate::people;
use crate::theme::{self, Palette, dp, palette};

/// A colour with a meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Tone {
    /// Nothing to say: over, off, unknown.
    #[default]
    Quiet,
    /// The main text.
    Plain,
    /// Under way, or chosen.
    Accent,
    Good,
    /// Somebody should look, or decide.
    Warn,
    Bad,
}

impl Tone {
    pub fn color(self, p: &Palette) -> Hsla {
        match self {
            Self::Quiet => p.dim,
            Self::Plain => p.ink,
            Self::Accent => p.accent,
            Self::Good => p.success,
            Self::Warn => p.warn,
            Self::Bad => p.bad,
        }
    }
}

/// A dot; `busy` breathes.
pub fn dot(id: impl Into<ElementId>, tone: Tone, busy: bool, p: &Palette) -> AnyElement {
    let color = tone.color(p);
    let dot = div().flex_none().size(dp(6.)).rounded_full();
    if busy {
        let pulse = Animation::new(Duration::from_millis(1400))
            .repeat()
            .with_easing(gpui::pulsating_between(0.35, 1.));
        dot.bg(color)
            .with_animation(id, pulse, |dot, t| dot.opacity(t))
            .into_any_element()
    } else if tone == Tone::Quiet {
        dot.border_1().border_color(color).into_any_element()
    } else {
        dot.bg(color).into_any_element()
    }
}

/// A dot and a word: the state of something.
#[derive(IntoElement)]
pub struct Status {
    word: SharedString,
    tone: Tone,
    busy: bool,
    tip: Option<SharedString>,
}

impl Status {
    pub fn new(word: impl Into<SharedString>, tone: Tone) -> Self {
        Self {
            word: word.into(),
            tone,
            busy: false,
            tip: None,
        }
    }

    /// It is under way: the dot breathes.
    pub fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }
}

impl RenderOnce for Status {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        // The word is part of the id: the same state twice in one row is no use to anyone.
        let id = ElementId::from(SharedString::from(format!("status-{}", self.word)));
        let ink = if self.tone == Tone::Quiet { p.dim } else { p.ink };
        h_flex()
            .id(id.clone())
            .flex_none()
            .gap(theme::ICON_GAP)
            .text_size(theme::CAPTION)
            .text_color(ink)
            .whitespace_nowrap()
            .child(dot(id, self.tone, self.busy, &p))
            .child(self.word)
            .when_some(self.tip, |s, text| s.tooltip(tip(text)))
    }
}

/// A word in a grey box, with a dot when it means something good or bad: a kind, a severity, a role. Not for states that change: see [`Status`].
#[derive(IntoElement)]
pub struct Tag {
    text: SharedString,
    tone: Tone,
    icon: Option<Icon>,
    mono: bool,
    tip: Option<SharedString>,
}

impl Tag {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            tone: Tone::Quiet,
            icon: None,
            mono: false,
            tip: None,
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// For ids, versions, branches.
    pub fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub fn tip(mut self, tip: impl Into<SharedString>) -> Self {
        self.tip = Some(tip.into());
        self
    }
}

impl RenderOnce for Tag {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let means = !matches!(self.tone, Tone::Quiet | Tone::Plain);
        let ink = if self.tone == Tone::Quiet { p.dim } else { p.ink };
        h_flex()
            .id(ElementId::from(SharedString::from(format!("tag-{}", self.text))))
            .flex_none()
            .max_w_full()
            .min_w_0()
            .h(dp(18.))
            .px(dp(6.))
            .gap(dp(4.))
            .rounded(theme::RADIUS_BADGE)
            .bg(p.fill)
            .text_size(theme::LABEL)
            .line_height(relative(1.2))
            .text_color(ink)
            .when(self.mono, |s| s.font_family(theme::mono(cx)))
            .when(means, |s| {
                s.child(div().flex_none().size(dp(5.)).rounded_full().bg(self.tone.color(&p)))
            })
            .children(self.icon.map(|icon| icon.size(dp(11.)).text_color(ink)))
            .child(div().min_w_0().truncate().child(self.text))
            .when_some(self.tip, |s, text| s.tooltip(tip(text)))
    }
}

/// The first letters of a name: grey for a person or a project, black for a workspace. No picture is
/// fetched for it.
#[derive(IntoElement)]
pub struct Avatar {
    name: SharedString,
    size: Rems,
    square: bool,
    strong: bool,
}

impl Avatar {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            size: dp(18.),
            square: false,
            strong: false,
        }
    }

    pub fn size(mut self, size: Rems) -> Self {
        self.size = size;
        self
    }

    /// A project instead of a person.
    pub fn square(mut self) -> Self {
        self.square = true;
        self
    }

    /// The workspace.
    pub fn strong(mut self) -> Self {
        (self.square, self.strong) = (true, true);
        self
    }
}

/// One letter for a small avatar, two for a big one: "acme-corp" is A or AC.
fn initials(name: &str, letters: usize) -> String {
    let words = name.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let mut firsts: Vec<char> = words.filter_map(|w| w.chars().next()).collect();
    if firsts.len() < letters {
        firsts = name.chars().filter(|c| c.is_alphanumeric()).collect();
    }
    firsts.into_iter().take(letters).flat_map(char::to_uppercase).collect()
}

impl RenderOnce for Avatar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = palette(cx);
        let letters = if self.size.0 >= dp(26.).0 { 2 } else { 1 };
        let (ground, ink) = if self.strong {
            (p.primary, p.on_primary)
        } else {
            (p.fill_active, p.ink)
        };
        h_flex()
            .flex_none()
            .size(self.size)
            .justify_center()
            .map(|s| {
                if self.square {
                    s.rounded(self.size * 0.28)
                } else {
                    s.rounded_full()
                }
            })
            .bg(ground)
            .text_size(self.size * if letters == 2 { 0.38 } else { 0.5 })
            .line_height(relative(1.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .child(initials(&self.name, letters))
    }
}

/// Who did something, from the id the server keeps: an avatar and a login.
#[derive(IntoElement)]
pub struct Person {
    actor: SharedString,
}

impl Person {
    pub fn new(actor: impl Into<SharedString>) -> Self {
        Self { actor: actor.into() }
    }
}

impl RenderOnce for Person {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let name = people::name(&self.actor, cx);
        h_flex()
            .min_w_0()
            .gap(theme::ICON_GAP)
            .child(Avatar::new(name.clone()).size(dp(16.)))
            .child(div().min_w_0().truncate().child(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_come_from_the_words() {
        assert_eq!(initials("acme-corp", 2), "AC");
        assert_eq!(initials("octocat", 2), "OC");
        assert_eq!(initials("octocat", 1), "O");
        assert_eq!(initials("", 2), "");
    }
}
