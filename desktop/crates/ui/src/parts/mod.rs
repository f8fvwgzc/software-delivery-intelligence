//! The building blocks of every page. A screen composes these and adds nothing of its own that
//! another screen could want: a new need becomes a part here.

mod chart;
mod controls;
mod dialog;
mod form;
mod frame;
mod list;
mod page;
mod states;
mod tag;
mod text;

pub use chart::{Bar, Meter, bars, sparkline};
pub use controls::{
    Off, Pick, button, danger, does, dropdown, ghost, icon_button, link, menu_button, open_url, primary, search_box,
    segmented, tabs,
};
pub use dialog::{Confirm, close_dialog, confirm, dialog_body, open_dialog, open_sheet};
pub use form::{Field, choice, form, listen, start_in, switch_row, text_area, text_input};
pub use frame::{Facts, Frame, Stat, Stats, columns, note, stack};
pub use list::{Col, ListRow, Table, TableRow, cell, more_rows, outdent, section};
pub use page::{Page, Width, moves_window, scroll_memory, window_buttons};
pub use states::{Shape, empty, failure, placeholder, region, region_of, skeleton};
pub use tag::{Avatar, Person, Status, Tag, Tone, dot};
pub use text::{CodeView, PatchView, code_block, language_of, line, markdown, mono, tip};
