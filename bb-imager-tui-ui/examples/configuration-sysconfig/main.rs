use bb_imager_tui_ui::Message;
use bb_imager_tui_ui::configuration::{self, Customization};
use ratatui::crossterm::event;

fn main() -> std::io::Result<()> {
    let mut state = configuration::State::new(
        Customization::SysConfig(Default::default()),
        "myuser",
        Some("Asia/Kolkata"),
        "us",
        ["America/New_York", "Asia/Kolkata", "Europe/London", "UTC"].into(),
        ["ua", "us", "uz", "vn", "za"].into(),
    );

    ratatui::run(|t| {
        loop {
            t.draw(|f| state.view(f.area(), f.buffer_mut()))?;

            // ↵ continue / ⌫ back: no next or previous page in the preview.
            if let Some(Message::Exit) = state.handle_input(event::read()?) {
                break;
            }
        }

        Ok(())
    })
}
