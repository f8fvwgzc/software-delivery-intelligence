//! `cargo run -q -p sdi-CRATE --example CRATE-picture -- [options] /path…` for the screens of one crate,
//! `cargo run -q -p sdi-desktop -- picture …` for all: draws pages into PNG files without a window, so that a
//! screen can be looked at while it is built and in review.
//!
//! ```text
//! /projects /projects/p1/pipeline
//!   --out DIR        where the files go (snapshots/)
//!   --samples DIR    answers instead of a server (fixtures/); --server URL asks a real one
//!   --size WxH       of the window (1360x860)
//!   --dark           the dark look; --both draws each page in both
//!   --click X,Y      after the page is there; --type TEXT, --key KEY, --scroll X,Y,DY likewise,
//!                    in the order they are given
//! ```

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use gpui::{
    HeadlessAppContext, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    ScrollDelta, ScrollEvent, Size, WindowHandle, point, px, size,
};
use gpui_component::Root;
use sdi_ui::theme::{self, Appearance};
use sdi_ui::{AppState, Route};

use crate::shell::Shell;
use crate::{Screens, session, window};

enum Step {
    Click(Point<Pixels>),
    Type(String),
    Key(String),
    Scroll(Point<Pixels>, f32),
}

/// Reads the options and draws.
pub fn draw(mut args: impl Iterator<Item = String>, screens: Screens) -> Result<()> {
    let (mut out, mut samples) = (PathBuf::from("snapshots"), PathBuf::from("fixtures"));
    let mut server = None;
    let mut window_size = size(px(1360.), px(860.));
    let (mut looks, mut steps, mut routes) = (vec![Appearance::Light], Vec::new(), Vec::new());
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--out" => out = value()?.into(),
            "--samples" => samples = value()?.into(),
            "--server" => server = Some(value()?),
            "--size" => {
                let given = value()?;
                let (w, h) = given.split_once('x').context("--size is WxH")?;
                window_size = size(px(w.parse()?), px(h.parse()?));
            }
            "--dark" => looks = vec![Appearance::Dark],
            "--both" => looks = vec![Appearance::Light, Appearance::Dark],
            "--click" => steps.push(Step::Click(numbers(&value()?)?.0)),
            "--type" => steps.push(Step::Type(value()?)),
            "--key" => steps.push(Step::Key(value()?)),
            "--scroll" => {
                let (at, by) = numbers(&value()?)?;
                steps.push(Step::Scroll(at, by));
            }
            path if path.starts_with('/') => {
                routes.push(Route::parse(path).with_context(|| format!("{path} is no place"))?);
            }
            other => bail!("unknown option {other}"),
        }
    }
    if routes.is_empty() {
        bail!("which page? For example: picture /projects");
    }
    std::fs::create_dir_all(&out)?;
    for route in &routes {
        for look in &looks {
            let name = route.path().trim_matches('/').replace('/', "_");
            let name = if name.is_empty() { "home".into() } else { name };
            let suffix = if *look == Appearance::Dark { "-dark" } else { "" };
            let file = out.join(format!("{name}{suffix}.png"));
            one(route, screens, *look, window_size, &samples, server.as_deref(), &steps)?.save(&file)?;
            println!("{}", file.display());
        }
    }
    Ok(())
}

/// `X,Y` or `X,Y,DY`.
fn numbers(text: &str) -> Result<(Point<Pixels>, f32)> {
    let n: Vec<f32> = text
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .context("numbers, please")?;
    Ok((
        point(px(*n.first().context("X?")?), px(*n.get(1).context("Y?")?)),
        n.get(2).copied().unwrap_or(0.),
    ))
}

fn one(
    route: &Route,
    screens: Screens,
    look: Appearance,
    window_size: Size<Pixels>,
    samples: &std::path::Path,
    server: Option<&str>,
    steps: &[Step],
) -> Result<image::RgbaImage> {
    let text = Arc::new(gpui_platform_apple::AppleTextSystem::new());
    let assets = Arc::new(theme::Assets);
    let mut cx = HeadlessAppContext::with_platform(text, assets, gpui_platform::current_headless_renderer);
    cx.allow_parking();
    cx.update(|cx| {
        window::install(cx, screens, |cx| match server {
            Some(server) => {
                // SAFETY: nothing else runs yet that reads the environment.
                unsafe { std::env::set_var("SDI_SERVER", server) };
                let state = AppState::install(None, session::store(), cx);
                state.update(cx, |state, _| state.route = route.clone());
            }
            None => {
                AppState::install_samples(samples.to_owned(), route.clone(), cx);
            }
        });
        theme::set_appearance(look, cx);
    });
    let handle: WindowHandle<Root> = cx.open_window(window_size, |window, cx| {
        use gpui::AppContext as _;
        let shell = cx.new(|cx| Shell::new(window, cx));
        cx.new(|cx| Root::new(shell, window, cx))
    })?;
    let any = handle.into();
    settle(&mut cx, any, server.is_some())?;
    for step in steps {
        cx.update_window(any, |_, window, cx| match step {
            Step::Click(at) => {
                let (position, modifiers) = (*at, Modifiers::default());
                window.dispatch_event(
                    gpui::PlatformInput::MouseMove(MouseMoveEvent {
                        position,
                        pressed_button: None,
                        modifiers,
                    }),
                    cx,
                );
                let (button, click_count) = (MouseButton::Left, 1);
                let down = MouseDownEvent {
                    button,
                    position,
                    modifiers,
                    click_count,
                    first_mouse: false,
                };
                window.dispatch_event(gpui::PlatformInput::MouseDown(down), cx);
                let up = MouseUpEvent {
                    button,
                    position,
                    modifiers,
                    click_count,
                };
                window.dispatch_event(gpui::PlatformInput::MouseUp(up), cx);
            }
            Step::Type(text) => {
                for c in text.chars() {
                    // Leaked: this process draws a few pages and ends.
                    let key = if c == ' ' { "space" } else { &*c.to_string().leak() };
                    if let Ok(mut stroke) = Keystroke::parse(key) {
                        stroke.key_char = Some(c.to_string());
                        window.dispatch_keystroke(stroke, cx);
                    }
                }
            }
            Step::Key(key) => {
                if let Ok(stroke) = Keystroke::parse(&*key.clone().leak()) {
                    window.dispatch_keystroke(stroke, cx);
                }
            }
            Step::Scroll(at, by) => {
                let event = ScrollEvent {
                    position: *at,
                    delta: ScrollDelta::Pixels(point(px(0.), px(-*by))),
                    ..Default::default()
                };
                window.dispatch_event(gpui::PlatformInput::Scroll(event), cx);
            }
        })?;
        settle(&mut cx, any, server.is_some())?;
    }
    cx.capture_screenshot(any)
}

/// Lets answers arrive and short animations end.
fn settle(cx: &mut HeadlessAppContext, window: gpui::AnyWindowHandle, real: bool) -> Result<()> {
    for _ in 0..if real { 40 } else { 6 } {
        cx.run_until_parked();
        if real {
            std::thread::sleep(Duration::from_millis(50));
        }
        cx.advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx))?;
    }
    Ok(())
}
