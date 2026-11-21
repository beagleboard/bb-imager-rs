use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Line, Rect, Stylize};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::widgets;
use ratatui::widgets::Widget;

use crate::helpers::{HeaderEntry, page_type1};

const HINTS: [&str; 2] = ["↵ restart", "C-c exit"];

pub struct State {
    /// Whether this run has a Modify step.
    pub has_customization: bool,
}

impl State {
    pub fn view(&self, area: Rect, buf: &mut Buffer) {
        let body = page_type1(area, buf, HINTS, HeaderEntry::Write);

        widgets::Paragraph::new(Line::from("Flashing Cancelled by the user").yellow())
            .block(
                widgets::Block::bordered()
                    .merge_borders(MergeStrategy::Exact)
                    .title(Line::from(" Write Cancelled ").bold())
                    .padding(widgets::Padding::horizontal(1)),
            )
            .render(body, buf);
    }

    pub fn handle_input(&self, evt: event::Event) -> Option<crate::Message> {
        match evt {
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Enter,
                modifiers: event::KeyModifiers::NONE,
                kind: event::KeyEventKind::Press,
                ..
            }) => Some(crate::Message::Restart),
            _ => crate::helpers::common_input(evt),
        }
    }
}
