use std::time::Instant;

use bb_helper::fmt::pretty_duration;
use bb_helper::status::{Status, time_remaining};
use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Line, Rect, Span, Style, Stylize};
use ratatui::symbols::{self, merge::MergeStrategy};
use ratatui::widgets::Widget;
use ratatui::{layout, widgets};

use crate::helpers::{HeaderEntry, page_type1};

const HINTS: [&str; 1] = ["C-c cancel"];

/// Phase labels are padded to this, so the bars start in one column.
const PHASE_WIDTH: usize = 14;

pub struct State {
    /// Each destination's label and how far along its flash is.
    pub destinations: Box<[(Box<str>, Status)]>,
    /// Stamped by the host on the first byte-moving update; the ETA is
    /// extrapolated from how long has elapsed since.
    pub start_timestamp: Option<Instant>,
}

impl State {
    pub fn view(&self, area: Rect, buf: &mut Buffer) {
        let body = page_type1(area, buf, HINTS, HeaderEntry::Write);

        let block = widgets::Block::bordered()
            .merge_borders(MergeStrategy::Exact)
            .title(Line::from(" Writing Image ").bold())
            .padding(widgets::Padding::horizontal(1));
        let inner = block.inner(body);
        block.render(body, buf);

        // Warning, blank; 3 lines per destination (label, bar, blank); ETA.
        let rows = layout::Layout::vertical(std::iter::repeat_n(
            layout::Constraint::Length(1),
            3 + 3 * self.destinations.len(),
        ))
        .split(inner);

        Line::from("⚠ Do not disconnect the storage device!")
            .red()
            .bold()
            .render(rows[0], buf);

        for (i, (dest, progress)) in self.destinations.iter().enumerate() {
            let (phase, ratio) = match *progress {
                Status::Preparing => ("Preparing…".to_owned(), 0.0),
                Status::Writing(f) => (format!("Writing… {}%", (f * 100.0) as u8), f),
                Status::Verifying => ("Verifying…".to_owned(), 0.99),
                Status::Customizing => ("Customizing…".to_owned(), 0.99),
            };

            Line::from(dest.as_ref())
                .bold()
                .render(rows[2 + 3 * i], buf);
            widgets::LineGauge::default()
                .label(format!("{phase:<PHASE_WIDTH$}"))
                // `LineGauge::ratio` panics outside 0..=1.
                .ratio(f64::from(ratio.clamp(0.0, 1.0)))
                .filled_symbol(symbols::line::THICK_HORIZONTAL)
                .unfilled_symbol(symbols::line::HORIZONTAL)
                .filled_style(Style::new().green())
                .unfilled_style(Style::new().dim())
                .render(rows[3 + 3 * i], buf);
        }

        let eta = time_remaining(
            &self.destinations,
            self.start_timestamp.map(|t| t.elapsed()),
        )
        .map_or_else(|| "Calculating".to_owned(), pretty_duration);
        Line::from(vec![Span::from("Time remaining ").bold(), Span::from(eta)])
            .render(rows[2 + 3 * self.destinations.len()], buf);
    }

    pub fn handle_input(&self, evt: event::Event) -> Option<crate::Message> {
        match evt {
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Char('c'),
                modifiers: event::KeyModifiers::CONTROL,
                kind: event::KeyEventKind::Press,
                ..
            }) => Some(crate::Message::Cancel),
            _ => None,
        }
    }
}
