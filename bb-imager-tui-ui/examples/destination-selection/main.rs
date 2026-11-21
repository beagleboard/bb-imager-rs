use bb_helper::fmt::pretty_bytes;
use bb_imager_tui_ui::Message;
use bb_imager_tui_ui::destination_selection::{self, DestinationItem};
use ratatui::crossterm::event;

/// Stands in for the hardware enumeration the real app re-runs every second.
const DEVICES: [(&str, &str, u64); 4] = [
    ("/dev/sdb", "Generic MassStorageClass", 31_914_983_424),
    ("/dev/sdc", "SanDisk Ultra", 63_864_569_856),
    ("/dev/sdd", "Kingston DataTraveler", 15_931_539_456),
    (
        "/dev/nvme0n1",
        "Internal NVMe (hidden unless unfiltered)",
        1_024_209_543_168,
    ),
];

fn devices(filter: bool, search: Option<&str>) -> Box<[DestinationItem]> {
    let search = search.unwrap_or_default().to_lowercase();

    DEVICES
        .iter()
        .enumerate()
        // Pretend the last entry is an internal disk that the filter hides.
        .filter(|(i, _)| !filter || *i < DEVICES.len() - 1)
        .map(|(_, (ident, label, size))| DestinationItem {
            id: (*ident).into(),
            label: (*label).into(),
            subtitle: Some(pretty_bytes(*size)),
        })
        .filter(|x| x.label.to_lowercase().contains(&search))
        .collect()
}

/// The host re-queries on every filter/search change.
fn refresh(state: &mut destination_selection::State) {
    state.destinations = devices(state.filter_destination, state.search.as_deref());
    state.state.select_first();
}

fn main() -> std::io::Result<()> {
    let mut state = destination_selection::State::new(
        devices(true, None),
        // `Some`, so the page renders its own "Save To File" row.
        Some("beagley-ai-debian-13.img".into()),
        Some(
            "1. Connect the board to your computer via USB.\n\
             2. Hold the USER button while powering it on.\n\
             3. The board should then appear in this list."
                .into(),
        ),
    );

    ratatui::run(|t| {
        loop {
            t.draw(|f| state.view(f.area(), f.buffer_mut()))?;

            match state.handle_input(event::read()?) {
                Some(Message::Exit) => break,
                Some(Message::SearchUpdated) => refresh(&mut state),
                // Enter leads to the next page and Back to the previous one;
                // this example has neither.
                _ => {}
            }
        }

        Ok(())
    })
}
