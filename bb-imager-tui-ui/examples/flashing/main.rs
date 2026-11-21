use std::time::{Duration, Instant};

use bb_helper::status::Status;
use bb_imager_tui_ui::flashing;
use ratatui::crossterm::event;

fn main() -> std::io::Result<()> {
    // Offset so the two destinations sit in different phases.
    let mut steps = [0.0, 0.5];
    let mut state = flashing::State {
        destinations: [
            ("Test SD Card (32 GB)".into(), Default::default()),
            ("Test USB Drive (64 GB)".into(), Default::default()),
        ]
        .into(),
        start_timestamp: None,
    };

    ratatui::run(|t| {
        loop {
            t.draw(|f| state.view(f.area(), f.buffer_mut()))?;

            if !event::poll(Duration::from_millis(100))? {
                // Walk every phase so the preview exercises all four labels,
                // the bar and the ETA line. Each step runs 0.0 -> 4.0 and wraps.
                for (step, (_, progress)) in steps.iter_mut().zip(&mut state.destinations) {
                    *step = (*step + 0.02) % 4.0;

                    *progress = match *step {
                        s if s < 1.0 => Status::Preparing,
                        s if s < 2.0 => Status::Writing(s - 1.0),
                        s if s < 3.0 => Status::Verifying,
                        _ => Status::Customizing,
                    };
                }

                // The host stamps this on the first byte-moving update; mimic
                // that so the ETA has an elapsed time to extrapolate from.
                let progresses = || state.destinations.iter().map(|(_, p)| p);
                if progresses().any(|p| matches!(p, Status::Writing(_))) {
                    state.start_timestamp.get_or_insert_with(Instant::now);
                } else if progresses().all(|p| matches!(p, Status::Preparing)) {
                    state.start_timestamp = None;
                }
                continue;
            }
            // C-c cancels; the preview has no cancel page, so it just exits.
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
