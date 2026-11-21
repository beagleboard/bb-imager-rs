use bb_imager_tui_ui::flash_cancel;
use ratatui::crossterm::event;

fn main() -> std::io::Result<()> {
    let state = flash_cancel::State {
        has_customization: true,
    };

    ratatui::run(|t| {
        loop {
            t.draw(|f| state.view(f.area(), f.buffer_mut()))?;

            if let event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Char('c'),
                modifiers: event::KeyModifiers::CONTROL,
                ..
            }) = event::read()?
            {
                break;
            }
        }

        Ok(())
    })
}
