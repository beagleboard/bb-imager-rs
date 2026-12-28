use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Line, Rect, Span, Stylize};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::widgets::Widget;
use ratatui::{layout, widgets};

use crate::helpers::{HeaderEntry, page_type1};

const HINTS: [&str; 4] = ["↵ retry", "n flash new", "↑/↓ scroll logs", "C-c exit"];

pub struct State {
    /// Each failed device's label paired with why it failed.
    pub failures: Box<[(Box<str>, Box<str>)]>,
    pub logs: Box<str>,
    /// How many lines up from the end the log view sits; 0 follows the tail.
    /// Clamped to the scrollable range while rendering.
    pub logs_scroll: u16,
    /// Whether this run has a Modify step.
    pub has_customization: bool,
}

impl State {
    pub fn view(&mut self, area: Rect, buf: &mut Buffer) {
        let body = page_type1(area, buf, HINTS, HeaderEntry::Write);

        // Split at the sentence: the GUI's one line is wider than 80 columns.
        let mut lines = vec![
            Line::from("Writing to the device failed.").red(),
            Line::from("The device might be in an unusable state at present.").red(),
        ];
        if !self.failures.is_empty() {
            let width = self
                .failures
                .iter()
                .map(|(d, _)| d.chars().count())
                .max()
                .unwrap_or(0);
            lines.push(Line::default());
            lines.extend(self.failures.iter().map(|(dest, reason)| {
                Line::from(vec![
                    Span::from(format!("{dest:<width$}  ")).bold(),
                    Span::from(reason.as_ref()).red(),
                ])
            }));
        }
        // Text plus top and bottom border.
        let info_height = u16::try_from(lines.len())
            .unwrap_or(u16::MAX)
            .saturating_add(2);

        let [info_area, logs_area] = layout::Layout::vertical([
            layout::Constraint::Length(info_height),
            layout::Constraint::Fill(1),
        ])
        .spacing(layout::Spacing::Overlap(1))
        .areas(body);

        widgets::Paragraph::new(lines)
            .block(
                widgets::Block::bordered()
                    .merge_borders(MergeStrategy::Exact)
                    .title(Line::from(" Write Failed ").bold())
                    .padding(widgets::Padding::horizontal(1)),
            )
            .render(info_area, buf);

        // Unwrapped, so every log line is exactly one row.
        let total = u16::try_from(self.logs.lines().count()).unwrap_or(u16::MAX);
        let visible = logs_area.height.saturating_sub(2);
        let max_scroll = total.saturating_sub(visible);
        self.logs_scroll = self.logs_scroll.min(max_scroll);
        let top = max_scroll - self.logs_scroll;

        let block = widgets::Block::bordered()
            .merge_borders(MergeStrategy::Exact)
            .title(Line::from(" Logs ").bold())
            .padding(widgets::Padding::horizontal(1));
        let block = if total == 0 {
            block
        } else {
            block.title_top(
                Line::from(format!(
                    " {}–{} of {total} ",
                    top + 1,
                    top.saturating_add(visible).min(total)
                ))
                .right_aligned(),
            )
        };
        widgets::Paragraph::new(self.logs.as_ref())
            .scroll((top, 0))
            .block(block)
            .render(logs_area, buf);
    }

    pub fn handle_input(&mut self, evt: event::Event) -> Option<crate::Message> {
        let event::Event::Key(event::KeyEvent {
            code,
            modifiers: event::KeyModifiers::NONE,
            kind: event::KeyEventKind::Press,
            ..
        }) = evt
        else {
            return crate::helpers::common_input(evt);
        };
        match code {
            event::KeyCode::Up => self.logs_scroll = self.logs_scroll.saturating_add(1),
            event::KeyCode::Down => self.logs_scroll = self.logs_scroll.saturating_sub(1),
            event::KeyCode::PageUp => self.logs_scroll = self.logs_scroll.saturating_add(10),
            event::KeyCode::PageDown => self.logs_scroll = self.logs_scroll.saturating_sub(10),
            event::KeyCode::Char('n') => return Some(crate::Message::Restart),
            _ => return crate::helpers::common_input(evt),
        }
        None
    }
}
