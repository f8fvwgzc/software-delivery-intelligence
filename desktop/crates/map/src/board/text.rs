//! How wide words are, before anything is on screen. A layout needs it to size boxes, and a box
//! needs it to cut its words with "…" so that they never spill over its line.

use std::sync::Arc;

use gpui::{App, Font, FontWeight, px};
use sdi_ui::theme;

/// Which letters a text of a drawing is set in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Letters {
    Regular,
    Medium,
    Semibold,
    Mono,
}

const LETTERS: [Letters; 4] = [Letters::Regular, Letters::Medium, Letters::Semibold, Letters::Mono];

impl Letters {
    pub fn font(self, cx: &App) -> Font {
        let mut font = gpui::font(match self {
            Self::Mono => theme::mono(cx),
            _ => theme::FONT.into(),
        });
        font.weight = match self {
            Self::Regular | Self::Mono => FontWeight::NORMAL,
            Self::Medium => FontWeight::MEDIUM,
            Self::Semibold => FontWeight::SEMIBOLD,
        };
        font
    }

    pub fn weight(self) -> u32 {
        match self {
            Self::Regular | Self::Mono => 400,
            Self::Medium => 500,
            Self::Semibold => 600,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    pub letters: Letters,
    pub size: f32,
}

pub const fn face(letters: Letters, size: f32) -> Face {
    Face { letters, size }
}

type Advance = dyn Fn(Letters, char) -> f32 + Send + Sync;

/// Measures words. It holds the widths of plain letters, so asking it is a few additions.
#[derive(Clone)]
pub struct Ruler {
    plain: Arc<[[f32; 128]; 4]>,
    /// Width of any other letter, in ems.
    other: Arc<Advance>,
}

/// Letters are pushed together and pulled apart when they are drawn; this much is kept free for it.
const SLACK: f32 = 1.015;

impl Ruler {
    pub fn new(cx: &App) -> Self {
        let system = cx.text_system().clone();
        let fonts = LETTERS.map(|letters| system.resolve_font(&letters.font(cx)));
        Self::with(move |letters, c| {
            let ems = system.advance(fonts[letters as usize], px(100.), c);
            // A letter the font does not have comes from another one, about as wide as it is high.
            ems.map_or(1., |size| f32::from(size.width) / 100.)
        })
    }

    fn with(advance: impl Fn(Letters, char) -> f32 + Send + Sync + 'static) -> Self {
        let plain = LETTERS.map(|letters| std::array::from_fn(|c| advance(letters, c as u8 as char)));
        Self {
            plain: Arc::new(plain),
            other: Arc::new(advance),
        }
    }

    /// Every letter 0.55 em wide: for tests.
    #[cfg(test)]
    pub fn even() -> Self {
        Self::with(|_, _| 0.55)
    }

    fn letter(&self, letters: Letters, c: char) -> f32 {
        match self.plain[letters as usize].get(c as usize) {
            Some(width) => *width,
            None => (self.other)(letters, c),
        }
    }

    pub fn width(&self, text: &str, face: Face) -> f32 {
        text.chars().map(|c| self.letter(face.letters, c)).sum::<f32>() * face.size * SLACK
    }

    /// `text` as it is when it fits into `room`, else its beginning and "…".
    pub fn fit(&self, text: &str, face: Face, room: f32) -> String {
        if self.width(text, face) <= room {
            return text.to_owned();
        }
        let mut left = room - self.width("…", face);
        let mut kept = String::new();
        for c in text.chars() {
            left -= self.letter(face.letters, c) * face.size * SLACK;
            if left < 0. {
                break;
            }
            kept.push(c);
        }
        format!("{}…", kept.trim_end())
    }

    /// At most `lines` lines of `room`: broken between words, the last one cut with "…".
    pub fn wrap(&self, text: &str, face: Face, room: f32, lines: usize) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut words = text.split_whitespace().peekable();
        while let Some(word) = words.next() {
            let mut line = word.to_owned();
            if out.len() + 1 == lines {
                for more in words.by_ref() {
                    line = format!("{line} {more}");
                }
            }
            while let Some(more) = words.next_if(|next| self.width(&format!("{line} {next}"), face) <= room) {
                line = format!("{line} {more}");
            }
            out.push(self.fit(&line, face, room));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: Face = face(Letters::Regular, 10.);

    #[test]
    fn what_does_not_fit_is_cut_and_still_fits() {
        let ruler = Ruler::even();
        assert_eq!(ruler.fit("orders", BODY, 100.), "orders");
        let cut = ruler.fit("ledger-reconciliation-worker", BODY, 60.);
        assert!(cut.ends_with('…'), "{cut}");
        assert!(ruler.width(&cut, BODY) <= 60.);
        assert_eq!(ruler.fit("orders", BODY, 0.), "…");
    }

    #[test]
    fn words_wrap_and_the_last_line_is_cut() {
        let ruler = Ruler::even();
        assert_eq!(ruler.wrap("order events", BODY, 40., 2), vec!["order", "events"]);
        assert_eq!(ruler.wrap("order events", BODY, 100., 2), vec!["order events"]);
        let long = ruler.wrap("one two three four five six", BODY, 50., 2);
        assert_eq!(long.len(), 2);
        assert!(long[1].ends_with('…'));
        assert!(ruler.wrap("", BODY, 50., 2).is_empty());
    }
}
