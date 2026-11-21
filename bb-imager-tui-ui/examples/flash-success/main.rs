use bb_imager_tui_ui::flash_success;
use ratatui::crossterm::event;

fn main() -> std::io::Result<()> {
    let state = flash_success::State {
        board: "BeagleY-AI".into(),
        image: "BeagleY-AI Debian 13 v7.1.x-k3 XFCE".into(),
        destinations: ["Test SD Card".into()].into(),
        modifications: vec![
            "User account configured",
            "Wifi configured",
            "Hostname configured",
            "Keymap configured",
            "Timezone configured",
            "SSH Key configured",
            "USB DHCP enabled",
        ]
        .into(),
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
