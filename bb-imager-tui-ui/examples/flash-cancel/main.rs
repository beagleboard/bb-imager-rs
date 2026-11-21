use bb_imager_tui_ui::{Message, flash_cancel};
use ratatui::crossterm::event;

fn main() -> std::io::Result<()> {
    let state = flash_cancel::State {
        has_customization: true,
    };

    ratatui::run(|t| {
        loop {
            t.draw(|f| state.view(f.area(), f.buffer_mut()))?;

            // ↵ restart: no first page in the preview.
            if let Some(Message::Exit) = state.handle_input(event::read()?) {
                break;
            }
        }

        Ok(())
    })
}
