use bb_imager_tui_ui::configuration::{self, Customization};
use ratatui::crossterm::event;

fn main() -> std::io::Result<()> {
    let mut state = configuration::State::new(
        Customization::CloudInit(Default::default()),
        "myuser",
        Some("Asia/Kolkata"),
        "us",
        ["America/New_York", "Asia/Kolkata", "Europe/London", "UTC"].into(),
        ["ua", "us", "uz", "vn", "za"].into(),
    );

    ratatui::run(|t| {
        loop {
            t.draw(|f| state.view(f.area(), f.buffer_mut()))?;

            let event::Event::Key(key) = event::read()? else {
                continue;
            };
            match key.code {
                event::KeyCode::Char('c') if key.modifiers == event::KeyModifiers::CONTROL => break,
                event::KeyCode::Char('r') if key.modifiers == event::KeyModifiers::CONTROL => {
                    state.customization = Customization::CloudInit(Default::default());
                    state.picker = None;
                }
                event::KeyCode::Up => match &mut state.picker {
                    Some(p) => p.state.select_previous(),
                    None => state.state.select_previous(),
                },
                event::KeyCode::Down => match &mut state.picker {
                    Some(p) => p.state.select_next(),
                    None => state.state.select_next(),
                },
                event::KeyCode::Enter if state.picker.is_some() => state.pick(),
                event::KeyCode::Esc => state.picker = None,
                event::KeyCode::Backspace if let Some(p) = &mut state.picker => {
                    p.search.pop();
                    p.state.select_first();
                }
                event::KeyCode::Char(c) if let Some(p) = &mut state.picker => {
                    p.search.push(c);
                    p.state.select_first();
                }
                event::KeyCode::Backspace if let Some(s) = state.text_mut() => {
                    s.pop();
                }
                event::KeyCode::Char(c) if let Some(s) = state.text_mut() => s.push(c),
                event::KeyCode::Char(' ') => state.activate(),
                // ↵ continue / ⌫ back: no next or previous page in the preview.
                _ => {}
            }
        }

        Ok(())
    })
}
