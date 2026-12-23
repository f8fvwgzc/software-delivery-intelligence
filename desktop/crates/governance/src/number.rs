//! Asks for one number. Limits, ceilings and retentions are read far more often than they are
//! changed, so a row shows the value and this dialog changes it.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Subscription, Window,
};
use gpui_component::button::ButtonVariants as _;
use gpui_component::input::InputState;
use gpui_component::v_flex;
use sdi_client::{Client, Result};
use sdi_ui::parts::{Field, button, close_dialog, dialog_body, listen, open_dialog, primary, text_input};
use sdi_ui::theme::{self, dp};
use sdi_ui::{Work, Working, words};

/// What is asked for.
#[derive(Debug, Clone)]
pub struct Number {
    pub title: &'static str,
    /// The unit, or what the number counts.
    pub label: &'static str,
    pub hint: &'static str,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    /// Cents are allowed.
    pub fraction: bool,
}

/// What was typed, or what is wrong with it. Commas and spaces between digits are how people write
/// large numbers.
fn read(typed: &str, ask: &Number) -> std::result::Result<f64, String> {
    let plain: String = typed.chars().filter(|c| !matches!(c, ',' | ' ' | '$' | '_')).collect();
    let limits = || {
        let show = |n: f64| words::number(n as i64);
        if ask.max >= f64::from(u32::MAX) {
            format!("Enter {} or more.", show(ask.min))
        } else {
            format!("Enter a number from {} to {}.", show(ask.min), show(ask.max))
        }
    };
    let number = plain.parse::<f64>().ok().filter(|n| n.is_finite()).ok_or_else(limits)?;
    if number < ask.min || number > ask.max {
        return Err(limits());
    }
    if !ask.fraction && number.fract() != 0. {
        return Err("Enter a whole number.".into());
    }
    Ok(number)
}

/// As it stands in the field: without separators, cents only when there are some.
fn written(n: f64) -> String {
    if n.fract() == 0. {
        format!("{n:.0}")
    } else {
        format!("{n:.2}")
    }
}

type Save<R> = Arc<dyn Fn(&Client, f64) -> Result<R> + Send + Sync>;
type Done<R> = Rc<dyn Fn(R, &mut Window, &mut App)>;

struct NumberForm<R> {
    ask: Number,
    input: Entity<InputState>,
    error: Option<SharedString>,
    save: Save<R>,
    done: Done<R>,
    work: Work,
    _typed: Vec<Subscription>,
}

impl<R: 'static> Working for NumberForm<R> {
    fn work(&mut self) -> &mut Work {
        &mut self.work
    }
}

/// Opens the dialog. `save` calls the server; `done` gets its answer after the dialog has closed.
pub fn ask_number<R: Send + 'static>(
    ask: Number,
    save: impl Fn(&Client, f64) -> Result<R> + Send + Sync + 'static,
    done: impl Fn(R, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let title = ask.title;
    let view = cx.new(|cx| {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(written(ask.value)));
        input.update(cx, |input, cx| input.focus(window, cx));
        let typed = listen(&[&input], |form| &mut form.error, NumberForm::<R>::send, window, cx);
        NumberForm {
            ask,
            input,
            error: None,
            save: Arc::new(save),
            done: Rc::new(done),
            work: Work::default(),
            _typed: typed,
        }
    });
    open_dialog(title, dp(400.), view, window, cx);
}

impl<R: Send + 'static> NumberForm<R> {
    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let number = match read(&self.input.read(cx).value(), &self.ask) {
            Ok(number) => number,
            Err(why) => {
                self.error = Some(why.into());
                return cx.notify();
            }
        };
        let save = self.save.clone();
        self.act_or(
            "save",
            move |api| save(api, number),
            |this, answer, window, cx| {
                close_dialog(window, cx);
                (this.done)(answer, window, cx);
            },
            |this, error, _, _| this.error = Some(error.to_string().into()),
            window,
            cx,
        );
    }
}

impl<R: Send + 'static> Render for NumberForm<R> {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = Field::new(self.ask.label, text_input(&self.input))
            .hint(self.ask.hint)
            .error(self.error.clone());
        dialog_body(
            v_flex().gap(theme::LG).child(field),
            [
                button("number-cancel", "Cancel")
                    .ghost()
                    .on_click(|_, window, cx| close_dialog(window, cx))
                    .into_any_element(),
                primary("number-save", "Save")
                    .loading(self.work.is("save"))
                    .on_click(cx.listener(|this, _, window, cx| this.send(window, cx)))
                    .into_any_element(),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files() -> Number {
        Number {
            title: "Files",
            label: "Files",
            hint: "",
            value: 150.,
            min: 1.,
            max: 2_000.,
            fraction: false,
        }
    }

    #[test]
    fn a_number_is_read_as_people_write_it() {
        assert_eq!(read(" 1,500 ", &files()), Ok(1_500.));
        assert_eq!(read("0", &files()), Err("Enter a number from 1 to 2,000.".into()));
        assert_eq!(read("many", &files()), read("2001", &files()));
        assert_eq!(read("1.5", &files()), Err("Enter a whole number.".into()));
        let money = Number {
            fraction: true,
            max: f64::MAX,
            min: 0.,
            ..files()
        };
        assert_eq!(read("$49.50", &money), Ok(49.5));
        assert_eq!(read("-1", &money), Err("Enter 0 or more.".into()));
    }

    #[test]
    fn a_value_stands_in_the_field_without_separators() {
        assert_eq!(written(200_000.), "200000");
        assert_eq!(written(49.5), "49.50");
    }
}
