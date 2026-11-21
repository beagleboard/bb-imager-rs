use bb_helper::fmt::pretty_bytes;
use bb_imager_tui_ui::destination_selection::{self, DestId, DestinationItem};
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

/// Select or deselect; any two "Save To File" entries count as the same row.
fn toggle(selected: &mut Vec<DestId>, id: DestId) {
    let same =
        |x: &DestId| matches!((x, &id), (DestId::SaveToFile(_), DestId::SaveToFile(_))) || *x == id;
    match selected.iter().position(same) {
        Some(i) => {
            selected.remove(i);
        }
        None => selected.push(id),
    }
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

            match event::read()? {
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char('c'),
                    modifiers: event::KeyModifiers::CONTROL,
                    ..
                }) => break,
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Up,
                    ..
                }) => state.state.select_previous(),
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Down,
                    ..
                }) => state.state.select_next(),
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char(' '),
                    ..
                }) if state.search.is_none()
                    && let Some(id) = state.highlighted() =>
                {
                    toggle(&mut state.selected, id);
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char('a'),
                    ..
                }) if state.search.is_none() => {
                    state.filter_destination = !state.filter_destination;
                    refresh(&mut state);
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char('/'),
                    ..
                }) if state.search.is_none() => {
                    state.search = Some(String::new());
                    refresh(&mut state);
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Esc,
                    ..
                }) if state.search.is_some() => {
                    state.search = None;
                    refresh(&mut state);
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Backspace,
                    ..
                }) if let Some(s) = &mut state.search => {
                    s.pop();
                    refresh(&mut state);
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char(c),
                    ..
                }) if let Some(s) = &mut state.search => {
                    s.push(c);
                    refresh(&mut state);
                }
                _ => {}
            }
        }

        Ok(())
    })
}
