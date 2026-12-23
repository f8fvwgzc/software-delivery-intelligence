//! The colours of code: ink, with a few quiet hues for what the eye looks for. The library's own
//! are the loud ones of an editor, which would be the brightest thing on every page.

use std::sync::Arc;

use gpui::Hsla;
use gpui_component::highlighter::HighlightTheme;
use serde_json::{Value, json};

use crate::theme::Palette;

/// Keywords, strings, values, names of types, comments.
struct Hues {
    keyword: &'static str,
    string: &'static str,
    value: &'static str,
    kind: &'static str,
    comment: &'static str,
}

const LIGHT: Hues = Hues {
    keyword: "#2a559c",
    string: "#2c6e4c",
    value: "#84560f",
    kind: "#565a85",
    comment: "#74747a",
};

const DARK: Hues = Hues {
    keyword: "#93b9f2",
    string: "#8ac4a3",
    value: "#d2b27c",
    kind: "#b3b7de",
    comment: "#8d8d94",
};

/// In the theme file's own words, which are Zed's.
fn syntax(hues: &Hues) -> Value {
    let hue = |color: &str| json!({ "color": color });
    let (keyword, string, value) = (hue(hues.keyword), hue(hues.string), hue(hues.value));
    let (kind, comment) = (hue(hues.kind), hue(hues.comment));
    json!({
        "attribute": kind, "boolean": value, "comment": comment, "comment_doc": comment, "constant": value,
        "constructor": kind, "emphasis": { "font_style": "italic" }, "emphasis.strong": { "font_weight": 600 },
        "enum": kind, "keyword": keyword, "label": kind, "link_text": keyword, "link_uri": comment, "number": value,
        "preproc": keyword, "string": string, "string.escape": value, "string.regex": string,
        "string.special": string, "string.special.symbol": string, "tag": keyword, "tag.doctype": comment,
        "text.code.span": string, "text.literal": string, "title": { "color": hues.keyword, "font_weight": 600 },
        "type": kind, "variable.special": kind, "variant": kind,
    })
}

/// The code theme beside a palette: its ground is the page's.
pub fn of(p: &Palette) -> Arc<HighlightTheme> {
    let (base, hues) = if p.dark {
        (HighlightTheme::default_dark(), &DARK)
    } else {
        (HighlightTheme::default_light(), &LIGHT)
    };
    let mut theme = (*base).clone();
    // A test keeps this from failing; the library's colours are better than none.
    if let Ok(colors) = serde_json::from_value(syntax(hues)) {
        theme.style.syntax = colors;
    }
    let see_through = Hsla { a: 0., ..p.window };
    let style = &mut theme.style;
    style.editor_foreground = Some(p.ink);
    style.editor_background = Some(p.window);
    style.editor_gutter_background = Some(p.window);
    style.editor_active_line = Some(see_through);
    style.editor_line_number = Some(p.ink_alpha(0.38));
    style.editor_active_line_number = Some(p.ink_alpha(0.38));
    Arc::new(theme)
}

#[cfg(test)]
mod tests {
    use gpui_component::highlighter::SyntaxColors;

    use super::*;

    #[test]
    fn every_name_is_one_the_highlighter_knows() {
        for hues in [LIGHT, DARK] {
            let given = syntax(&hues);
            let colors: SyntaxColors = serde_json::from_value(given.clone()).expect("a theme");
            let kept = serde_json::to_value(colors).expect("a value");
            for (name, style) in given.as_object().into_iter().flatten() {
                let kept = kept.get(name);
                assert!(kept.is_some_and(|kept| !kept.is_null()), "{name}: {style}");
            }
        }
    }
}
