//! Draws this crate's screens into `snapshots/`: see DESIGN.md, "Looking at a screen".

fn main() -> anyhow::Result<()> {
    sdi_shell::pictures::draw(std::env::args().skip(1), sdi_governance::open)
}
