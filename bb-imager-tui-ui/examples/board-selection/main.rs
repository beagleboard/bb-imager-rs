use bb_imager_tui_ui::board_selection;
use ratatui::crossterm::event;

fn main() -> std::io::Result<()> {
    let mut state = board_selection::State::new(boards(None));

    ratatui::run(|t| {
        loop {
            t.draw(|f| state.view(f.area(), f.buffer_mut()))?;

            match event::read()? {
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Up,
                    ..
                }) => state.state.select_previous(),
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Down,
                    ..
                }) => state.state.select_next(),
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char('c'),
                    modifiers: event::KeyModifiers::CONTROL,
                    ..
                }) => break,
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char('/'),
                    ..
                }) => {
                    state.search = Some("".into());
                    state.boards = boards(state.search.as_deref());
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Esc,
                    ..
                }) => {
                    let _ = state.search.take();
                    state.boards = boards(state.search.as_deref());
                    state.state.select_first();
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Backspace,
                    ..
                }) if let Some(s) = &mut state.search => {
                    let _ = s.pop();
                    state.boards = boards(state.search.as_deref());
                    state.state.select_first();
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char(c),
                    ..
                }) if let Some(s) = &mut state.search => {
                    s.push(c);
                    state.boards = boards(state.search.as_deref());
                    state.state.select_first();
                }
                _ => {}
            }
        }

        Ok(())
    })
}

fn boards(search_str: Option<&str>) -> Box<[board_selection::Board]> {
    static BOARDS: std::sync::LazyLock<Box<[board_selection::Board]>> =
        std::sync::LazyLock::new(|| {
            let cfg = serde_json::from_slice::<bb_config::config::Config>(include_bytes!(
                "../../../config.json"
            ))
            .expect("Failed to parse config");
            cfg.imager
                .devices
                .iter()
                .enumerate()
                .map(|(id, x)| board_selection::Board {
                    id: id as i64,
                    name: x.name.clone(),
                })
                .collect()
        });

    if let Some(s) = search_str {
        let s_lower = s.to_lowercase();
        BOARDS
            .iter()
            .filter(|x| x.name.to_lowercase().contains(&s_lower))
            .cloned()
            .collect()
    } else {
        BOARDS.iter().cloned().collect()
    }
}
