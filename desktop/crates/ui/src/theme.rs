//! Palette, type scale, spacing, zoom and light/dark handling (DESIGN.md, "Design system").
//!
//! White, near-black, a few greys and thin light lines. One blue for links and for what is running,
//! and a green, an amber and a red that only ever say how something is. The gpui-component theme is
//! overwritten with the same palette so its buttons, inputs, menus and dialogs match.
//!
//! Every length is made with [`dp`] and grows with the zoom (⌘+ and ⌘−); lines stay one pixel.
//! Screens read colours with [`palette`] and copy them into locals before building listeners. They
//! never write a colour, a font size or a distance that is not in here.

use std::borrow::Cow;
use std::sync::Arc;

use gpui::{
    App, AssetSource, FontFeatures, Global, Hsla, Pixels, Rems, SharedString, Window, WindowAppearance, px, rgba,
};
use gpui_component::scroll::ScrollbarMode;
use gpui_component::{Theme, ThemeMode};
use serde::{Deserialize, Serialize};

/// Inter, in the three weights that are used. It comes with the app.
pub const FONT: &str = "Inter";
/// Used when SF Mono is not installed as a named family.
pub const FALLBACK_MONO: &str = "Menlo";

/// Design pixels in one rem. gpui-component sizes its texts and controls in rems: with 14 its small
/// text is [`BODY`] and its extra small one [`LABEL`].
const REM: f32 = 14.;

/// A length in design pixels: a pixel at 100 %, and more or less with the zoom.
pub const fn dp(units: f32) -> Rems {
    Rems(units / REM)
}

/// [`dp`] where GPUI or gpui-component wants pixels: canvases, dialogs, popups.
pub fn to_px(length: Rems, cx: &App) -> Pixels {
    length.to_pixels(px(REM * zoom(cx)))
}

// Type: five steps.

/// The name of the thing a page is about, and big numbers (semibold).
pub const TITLE: Rems = dp(17.);
/// Dialog titles, supporting numbers (semibold).
pub const HEADING: Rems = dp(14.);
/// Rows, text, buttons, inputs, the titles of frames.
pub const BODY: Rems = dp(12.5);
/// Explanations, second lines, table cells, code.
pub const CAPTION: Rems = dp(11.5);
/// Tags, counts, column heads, metadata.
pub const LABEL: Rems = dp(10.5);

// Spacing: a 4 px grid, and the one gap between an icon and its text.

pub const XS: Rems = dp(4.);
pub const SM: Rems = dp(8.);
pub const MD: Rems = dp(12.);
pub const LG: Rems = dp(16.);
pub const XL: Rems = dp(20.);
pub const XXL: Rems = dp(24.);
/// Between an icon and the text after it, everywhere.
pub const ICON_GAP: Rems = dp(6.);

/// Icons in rows, menus and buttons.
pub const ICON: Rems = dp(14.);
/// Icons within a line of text.
pub const ICON_INLINE: Rems = dp(12.);

/// Dialogs and popups.
pub const RADIUS_CARD: Rems = dp(12.);
/// Boxes inside a page, rows of the sidebar.
pub const RADIUS_ROW: Rems = dp(7.);
/// Buttons and inputs.
pub const RADIUS_BUTTON: Rems = dp(7.);
/// Tags.
pub const RADIUS_BADGE: Rems = dp(5.);

/// The top of the window: the traffic lights are in it, so it does not grow with the zoom.
pub const BAR: Pixels = px(42.);
/// Where a button beside the traffic lights begins.
pub const LIGHTS: Pixels = px(88.);
/// The sidebar.
pub const SIDEBAR: Rems = dp(220.);
/// Widest column of a page that is read or filled in.
pub const READING_WIDTH: Rems = dp(720.);
/// Widest page of frames and tables.
pub const PAGE_WIDTH: Rems = dp(1200.);
/// A row of a list or a table.
pub const ROW_HEIGHT: Rems = dp(34.);

/// The steps of the zoom.
pub const ZOOMS: [f32; 7] = [0.8, 0.9, 1., 1.1, 1.25, 1.5, 1.75];

/// The next step from `zoom`, up or down; the same one at the ends.
pub fn next_zoom(zoom: f32, up: bool) -> f32 {
    let near = |z: &&f32| if up { **z > zoom + 0.001 } else { **z < zoom - 0.001 };
    let next = if up {
        ZOOMS.iter().find(near)
    } else {
        ZOOMS.iter().rev().find(near)
    };
    next.copied()
        .unwrap_or(if up { ZOOMS[ZOOMS.len() - 1] } else { ZOOMS[0] })
}

/// Design pixels a page is wide: what is laid out differently when narrow asks this.
pub fn room(window: &Window, cx: &App) -> f32 {
    let menu = if crate::app(cx).read(cx).prefs.menu_hidden {
        0.
    } else {
        SIDEBAR.0 * REM
    };
    f32::from(window.viewport_size().width) / zoom(cx) - menu
}

/// The icons of gpui-component with a thinner line, which suits their size here.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let file = gpui_kit_assets::AllAssets.load(path)?;
        Ok(file.map(|bytes| match std::str::from_utf8(&bytes) {
            Ok(svg) if path.ends_with(".svg") && svg.contains(THICK) => {
                Cow::Owned(svg.replacen(THICK, THIN, 1).into_bytes())
            }
            _ => bytes,
        }))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        gpui_kit_assets::AllAssets.list(path)
    }
}

const THICK: &str = "stroke-width=\"2\"";
const THIN: &str = "stroke-width=\"1.6\"";

/// The user's appearance choice (the account menu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    /// Follow the OS.
    System,
    #[default]
    Light,
    Dark,
}

impl Appearance {
    /// Label for the Settings control.
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Resolved colours for the current mode. `Copy`: take it by value into closures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// Pages and the sidebar.
    pub window: Hsla,
    /// Menus, dialogs, inputs.
    pub surface: Hsla,
    /// 1 px lines.
    pub hairline: Hsla,
    /// Borders of inputs and buttons.
    pub line_strong: Hsla,
    /// Code, notes.
    pub muted: Hsla,
    /// Hovered rows on any surface.
    pub hover: Hsla,
    /// Selected rows, and the open page in the sidebar.
    pub selected: Hsla,
    /// Tags, avatars, empty tracks.
    pub fill: Hsla,
    pub fill_hover: Hsla,
    pub fill_active: Hsla,
    pub ink: Hsla,
    /// Everything that is not the main text.
    pub dim: Hsla,
    /// The one button that matters, a count that waits for somebody.
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub on_primary: Hsla,
    /// Links, focus, what is running.
    pub accent: Hsla,
    pub accent_hover: Hsla,
    pub accent_soft: Hsla,
    pub success: Hsla,
    pub warn: Hsla,
    pub bad: Hsla,
    /// Text on `bad`.
    pub on_bad: Hsla,
    /// Series of charts, kinds in maps: blues and greys.
    pub series: [Hsla; 6],
}

fn hex(rgb: u32, alpha: f32) -> Hsla {
    let a = (alpha.clamp(0., 1.) * 255.).round() as u32;
    rgba((rgb << 8) | a).into()
}

impl Palette {
    pub fn light() -> Self {
        Self {
            dark: false,
            window: hex(0xffffff, 1.),
            surface: hex(0xffffff, 1.),
            hairline: hex(0xededee, 1.),
            line_strong: hex(0xdfdfe1, 1.),
            muted: hex(0xfafafa, 1.),
            hover: hex(0x000000, 0.028),
            selected: hex(0x000000, 0.05),
            fill: hex(0xf3f3f4, 1.),
            fill_hover: hex(0xececed, 1.),
            fill_active: hex(0xe4e4e6, 1.),
            ink: hex(0x1c1c1e, 1.),
            dim: hex(0x6a6a70, 1.),
            primary: hex(0x1c1c1e, 1.),
            primary_hover: hex(0x3a3a3d, 1.),
            on_primary: hex(0xffffff, 1.),
            accent: hex(0x2a6bd4, 1.),
            accent_hover: hex(0x1f57b3, 1.),
            accent_soft: hex(0x2a6bd4, 0.08),
            success: hex(0x23804f, 1.),
            warn: hex(0x966000, 1.),
            bad: hex(0xc4373d, 1.),
            on_bad: hex(0xffffff, 1.),
            series: [0x2a6bd4, 0x8fb4ee, 0x5f6470, 0xb9bcc4, 0x1c4384, 0xd5e3f9].map(|c| hex(c, 1.)),
        }
    }

    pub fn dark() -> Self {
        Self {
            dark: true,
            window: hex(0x181819, 1.),
            surface: hex(0x212122, 1.),
            hairline: hex(0x29292b, 1.),
            line_strong: hex(0x39393c, 1.),
            muted: hex(0x1f1f20, 1.),
            hover: hex(0xffffff, 0.035),
            selected: hex(0xffffff, 0.07),
            fill: hex(0x2a2a2c, 1.),
            fill_hover: hex(0x323234, 1.),
            fill_active: hex(0x3b3b3e, 1.),
            ink: hex(0xececee, 1.),
            dim: hex(0xa0a0a6, 1.),
            primary: hex(0xececee, 1.),
            primary_hover: hex(0xffffff, 1.),
            on_primary: hex(0x18181a, 1.),
            accent: hex(0x7fb0ff, 1.),
            accent_hover: hex(0xa3c6ff, 1.),
            accent_soft: hex(0x7fb0ff, 0.12),
            success: hex(0x63c48f, 1.),
            warn: hex(0xd9aa52, 1.),
            bad: hex(0xff8078, 1.),
            on_bad: hex(0x18181a, 1.),
            series: [0x7fb0ff, 0x4a71b0, 0xa0a0a6, 0x5d5d63, 0xc4dbff, 0x2f486f].map(|c| hex(c, 1.)),
        }
    }

    /// `ink` at another opacity.
    pub fn ink_alpha(&self, alpha: f32) -> Hsla {
        Hsla { a: alpha, ..self.ink }
    }
}

struct ThemeState {
    appearance: Appearance,
    zoom: f32,
    palette: Palette,
    mono: SharedString,
    /// The mode last pushed into the gpui-component theme (`Some(true)` = dark).
    applied: Option<bool>,
}

impl Global for ThemeState {}

/// The current palette (light until [`init`] ran).
pub fn palette(cx: &App) -> Palette {
    cx.try_global::<ThemeState>()
        .map_or_else(Palette::light, |state| state.palette)
}

/// The monospace family in use (SF Mono when installed by name, else Menlo).
pub fn mono(cx: &App) -> SharedString {
    cx.try_global::<ThemeState>()
        .map_or_else(|| FALLBACK_MONO.into(), |state| state.mono.clone())
}

/// How much larger than usual everything is; 1 until it was changed.
pub fn zoom(cx: &App) -> f32 {
    cx.try_global::<ThemeState>().map_or(1., |state| state.zoom)
}

/// The saved appearance choice.
pub fn appearance(cx: &App) -> Appearance {
    cx.try_global::<ThemeState>()
        .map_or(Appearance::default(), |state| state.appearance)
}

/// `tnum`: tabular figures for numbers that update in place.
pub fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

/// Installs the palette. Call after `gpui_component::init` and before opening windows.
pub fn init(appearance: Appearance, zoom: f32, cx: &mut App) {
    let fonts: [&[u8]; 3] = [
        include_bytes!("../../../assets/fonts/Inter-Regular.ttf"),
        include_bytes!("../../../assets/fonts/Inter-Medium.ttf"),
        include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf"),
    ];
    if let Err(error) = cx.text_system().add_fonts(fonts.map(Cow::Borrowed).to_vec()) {
        eprintln!("sdi: the font did not load, the system's is used: {error:#}");
    }
    let mono: SharedString = if cx.text_system().all_font_names().iter().any(|name| name == "SF Mono") {
        "SF Mono".into()
    } else {
        FALLBACK_MONO.into()
    };
    cx.set_global(ThemeState {
        appearance,
        zoom,
        palette: Palette::light(),
        mono,
        applied: None,
    });
    set_native_appearance(appearance);
    sync(cx);
}

/// Changes the appearance choice and repaints every window.
pub fn set_appearance(appearance: Appearance, cx: &mut App) {
    if cx.has_global::<ThemeState>() {
        let state = cx.global_mut::<ThemeState>();
        state.appearance = appearance;
        state.applied = None;
    }
    set_native_appearance(appearance);
    sync(cx);
}

/// Makes everything larger or smaller and repaints every window.
pub fn set_zoom(zoom: f32, cx: &mut App) {
    if cx.has_global::<ThemeState>() {
        let state = cx.global_mut::<ThemeState>();
        state.zoom = zoom;
        state.applied = None;
    }
    sync(cx);
}

/// Re-reads the OS appearance and reapplies the palette if the mode changed. Called from the
/// windows' appearance observers.
pub fn sync(cx: &mut App) {
    let choice = appearance(cx);
    let dark = match choice {
        Appearance::Light => false,
        Appearance::Dark => true,
        Appearance::System => matches!(
            cx.window_appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
    };
    if cx
        .try_global::<ThemeState>()
        .is_some_and(|state| state.applied == Some(dark))
    {
        return;
    }
    let palette = if dark { Palette::dark() } else { Palette::light() };
    let mono = mono(cx);
    if cx.has_global::<ThemeState>() {
        let state = cx.global_mut::<ThemeState>();
        state.palette = palette;
        state.applied = Some(dark);
    }
    // `change` reloads the registered theme for the mode; edit colours in a second update.
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    let zoom = zoom(cx);
    Theme::update(cx, |theme| apply_palette(theme, &palette, mono, zoom));
}

fn apply_palette(theme: &mut Theme, p: &Palette, mono: SharedString, zoom: f32) {
    let clear = Hsla::transparent_black();
    let white = hex(0xffffff, 1.);

    theme.font_family = FONT.into();
    // gpui-component makes this the rem of every window, which is what zooms.
    let rem = px(REM * zoom);
    theme.font_size = rem;
    theme.mono_font_family = mono;
    theme.mono_font_size = CAPTION.to_pixels(rem);
    theme.radius = RADIUS_BUTTON.to_pixels(rem);
    theme.radius_lg = RADIUS_CARD.to_pixels(rem);
    theme.shadow = true;
    // Focus only colours the border: a ring around the box is cut off by every rounded parent.
    theme.focus_ring = false;
    // A scroll bar shows while its content moves, and not at rest.
    theme.scrollbar_mode = ScrollbarMode::Scrolling;
    theme.highlight_theme = crate::code_theme::of(p);

    let c = &mut theme.colors;
    c.background = p.window;
    c.foreground = p.ink;
    c.muted = p.muted;
    c.muted_foreground = p.dim;
    c.border = p.hairline;
    c.input = p.line_strong;
    c.ring = p.dim;
    c.caret = p.ink;
    c.selection = Hsla {
        a: if p.dark { 0.32 } else { 0.22 },
        ..p.accent
    };
    c.accent = p.fill_hover;
    c.accent_foreground = p.ink;
    c.link = p.accent;
    c.link_hover = p.accent_hover;
    c.link_active = p.accent_hover;
    c.overlay = hex(0x000000, if p.dark { 0.4 } else { 0.12 });
    c.window_border = p.hairline;
    c.popover = p.surface;
    c.popover_foreground = p.ink;
    c.group_box = p.surface;
    c.group_box_foreground = p.ink;
    c.description_list_label = p.muted;
    c.description_list_label_foreground = p.dim;
    c.skeleton = p.ink_alpha(0.07);
    c.progress_bar = p.primary;
    c.slider_bar = p.primary;
    c.slider_thumb = white;
    // On is the ink's colour, light in the dark look: there the thumb is what is dark.
    c.switch = p.ink_alpha(if p.dark { 0.32 } else { 0.18 });
    c.switch_thumb = if p.dark { p.window } else { white };
    c.scrollbar = clear;
    c.scrollbar_thumb = hex(if p.dark { 0x3e3e41 } else { 0xd8d8da }, 1.);
    c.scrollbar_thumb_hover = hex(if p.dark { 0x4d4d51 } else { 0xbfbfc2 }, 1.);
    c.drag_border = p.accent;
    c.drop_target = p.accent_soft;

    c.primary = p.primary;
    c.primary_hover = p.primary_hover;
    c.primary_active = p.primary_hover;
    c.primary_foreground = p.on_primary;
    c.secondary = p.fill;
    c.secondary_hover = p.fill_hover;
    c.secondary_active = p.fill_active;
    c.secondary_foreground = p.ink;
    c.success = p.success;
    c.success_hover = p.success;
    c.success_active = p.success;
    c.success_foreground = p.on_bad;
    c.warning = p.warn;
    c.warning_hover = p.warn;
    c.warning_active = p.warn;
    c.warning_foreground = p.on_bad;
    let (bad_hover, bad_active) = if p.dark {
        (0xff8b82, 0xee6a60)
    } else {
        (0xd2474d, 0xad2a30)
    };
    let (bad_hover, bad_active) = (hex(bad_hover, 1.), hex(bad_active, 1.));
    c.danger = p.bad;
    c.danger_hover = bad_hover;
    c.danger_active = bad_active;
    c.danger_foreground = p.on_bad;
    c.info = p.accent;
    c.info_hover = p.accent_hover;
    c.info_active = p.accent_hover;
    c.info_foreground = p.on_bad;

    c.button = p.surface;
    c.button_hover = p.muted;
    c.button_active = p.fill;
    c.button_foreground = p.ink;
    c.button_primary = p.primary;
    c.button_primary_hover = p.primary_hover;
    c.button_primary_active = p.primary_hover;
    c.button_primary_foreground = p.on_primary;
    c.button_secondary = p.surface;
    c.button_secondary_hover = p.muted;
    c.button_secondary_active = p.fill;
    c.button_secondary_foreground = p.ink;
    c.button_success = p.success;
    c.button_success_hover = p.success;
    c.button_success_active = p.success;
    c.button_success_foreground = p.on_bad;
    c.button_warning = p.warn;
    c.button_warning_hover = p.warn;
    c.button_warning_active = p.warn;
    c.button_warning_foreground = p.on_bad;
    c.button_danger = p.bad;
    c.button_danger_hover = bad_hover;
    c.button_danger_active = bad_active;
    c.button_danger_foreground = p.on_bad;
    c.button_info = p.accent;
    c.button_info_hover = p.accent_hover;
    c.button_info_active = p.accent_hover;
    c.button_info_foreground = p.on_bad;

    c.list = p.window;
    c.list_even = p.window;
    c.list_head = p.window;
    c.list_hover = p.hover;
    c.list_active = p.selected;
    c.list_active_border = p.selected;
    c.list_highlight_foreground = p.accent;

    c.table = clear;
    c.table_head = p.surface;
    c.table_head_foreground = p.dim;
    c.table_even = clear;
    c.table_hover = p.hover;
    c.table_active = p.selected;
    c.table_active_border = p.selected;
    // Rows are told apart by the pointer; the lines between columns show while one is dragged.
    c.table_row_border = clear;
    c.table_foot = p.surface;
    c.table_foot_foreground = p.dim;

    c.sidebar = p.window;
    c.sidebar_foreground = p.ink;
    c.sidebar_border = p.hairline;
    c.sidebar_accent = p.selected;
    c.sidebar_accent_foreground = p.ink;
    c.sidebar_primary = p.primary;
    c.sidebar_primary_foreground = p.on_bad;

    c.title_bar = p.window;
    c.title_bar_border = p.window;
    c.status_bar = p.window;
    c.status_bar_border = p.hairline;

    c.tab = clear;
    c.tab_active = p.surface;
    c.tab_active_foreground = p.ink;
    c.tab_foreground = p.dim;
    c.tab_bar = clear;
    c.tab_bar_segmented = p.fill;

    c.chart_1 = p.series[0];
    c.chart_2 = p.series[1];
    c.chart_3 = p.series[2];
    c.chart_4 = p.series[3];
    c.chart_5 = p.series[4];
    c.chart_grid = p.hairline;
    c.chart_bullish = p.accent;
    c.chart_bearish = p.bad;
}

/// Forces `NSApp.appearance` for an explicit choice, or clears it to follow the OS.
#[cfg(target_os = "macos")]
fn set_native_appearance(appearance: Appearance) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication};

    let Some(mtm) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(mtm);
    // SAFETY: the appearance names are AppKit's own constants, read on the main thread.
    let named = unsafe {
        match appearance {
            Appearance::System => None,
            Appearance::Light => NSAppearance::appearanceNamed(NSAppearanceNameAqua),
            Appearance::Dark => NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua),
        }
    };
    app.setAppearance(named.as_deref());
}

#[cfg(not(target_os = "macos"))]
fn set_native_appearance(_appearance: Appearance) {}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG 2 contrast of two opaque colours.
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let light = |c: Hsla| {
            let c = c.to_rgb();
            let linear = |v: f32| {
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_text_colour_is_readable_where_it_is_used() {
        for p in [Palette::light(), Palette::dark()] {
            let selected = p.window.blend(p.selected);
            for (name, ink) in [("ink", p.ink), ("dim", p.dim)] {
                for ground in [p.window, p.surface, p.muted, p.fill, selected] {
                    let c = contrast(ink, ground);
                    assert!(c >= 4.5, "{name} on {ground:?}, dark {}: {c:.2}", p.dark);
                }
            }
            for (name, ink) in [
                ("accent", p.accent),
                ("success", p.success),
                ("warn", p.warn),
                ("bad", p.bad),
            ] {
                // Notes are written on a tint of their colour.
                for ground in [p.window, p.surface, p.muted, p.window.blend(Hsla { a: 0.06, ..ink })] {
                    let c = contrast(ink, ground);
                    assert!(c >= 4.5, "{name} on {ground:?}, dark {}: {c:.2}", p.dark);
                }
            }
            for (text, ground) in [
                (p.on_primary, p.primary),
                (p.on_primary, p.primary_hover),
                (p.on_bad, p.bad),
            ] {
                let c = contrast(text, ground);
                assert!(c >= 4.5, "text on a button, dark {}: {c:.2}", p.dark);
            }
        }
    }

    #[test]
    fn lines_are_light_but_there() {
        for p in [Palette::light(), Palette::dark()] {
            let c = contrast(p.window, p.hairline);
            assert!((1.1..1.4).contains(&c), "{c:.2}");
        }
    }

    #[test]
    fn the_zoom_goes_in_steps_and_stops_at_its_ends() {
        assert_eq!((next_zoom(1., true), next_zoom(1., false)), (1.1, 0.9));
        assert_eq!((next_zoom(1.75, true), next_zoom(0.8, false)), (1.75, 0.8));
        // One that is no step, from a preference written by hand.
        assert_eq!(next_zoom(1.3, true), 1.5);
    }

    #[test]
    fn icons_are_drawn_with_a_thinner_line() {
        let svg = Assets.load("icons/rocket.svg").unwrap().unwrap();
        let svg = std::str::from_utf8(&svg).unwrap();
        assert!(svg.contains(THIN) && !svg.contains(THICK));
    }
}
