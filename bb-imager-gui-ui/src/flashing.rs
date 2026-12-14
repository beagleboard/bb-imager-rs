use std::time::{Duration, Instant};

use bb_helper::status::{Status, time_remaining};
use iced::{Element, widget};

use crate::helpers::{SidebarEntry, VIEW_COL_PADDING, page_type2};
use crate::{Message, constants};

#[derive(Debug)]
pub struct State {
    /// Each destination's label and how far along its flash is.
    pub destinations: Box<[(Box<str>, Status)]>,
    /// Stamped by the host on the first byte-moving update; the ETA is
    /// extrapolated from how long has elapsed since.
    pub start_timestamp: Option<Instant>,
}

pub fn view<'a>(state: &'a State, scroll_id: widget::Id) -> Element<'a, Message> {
    page_type2(
        SidebarEntry::Write,
        // Every step is locked while flashing, Modify included.
        false,
        true,
        progress_view(state, scroll_id),
        [widget::button("Cancel")
            .style(widget::button::danger)
            .on_press(Message::FlashCancel)],
    )
}

fn progress_view(state: &State, scroll_id: widget::Id) -> Element<'_, Message> {
    let time_remaining = match time_remaining(
        &state.destinations,
        state.start_timestamp.map(|t| t.elapsed()),
    ) {
        Some(x) => widget::span::<'_, (), _>(pretty_duration(x)),
        None => widget::span("Calculating"),
    };

    widget::scrollable(
        widget::column![
            widget::text("Writing Image")
                .font(constants::FONT_BOLD)
                .size(26),
            widget::text("Do not disconnect the storage device!").style(widget::text::danger),
            widget::rule::horizontal(2),
        ]
        .extend(
            state
                .destinations
                .iter()
                .map(|(dest, progress)| progress_row(dest, *progress)),
        )
        .push(widget::rich_text![
            widget::span("Time Remaining: ").font(constants::FONT_BOLD),
            time_remaining
        ])
        .padding(VIEW_COL_PADDING)
        .spacing(16),
    )
    .id(scroll_id)
    .into()
}

/// One destination's label, current phase and progress bar.
fn progress_row(dest: &str, progress: Status) -> Element<'_, Message> {
    let (progress_label, progress_bar) = match progress {
        Status::Preparing => (
            widget::text("Preparing..."),
            widget::progress_bar(0.0..=1.0, 0.0),
        ),
        Status::Writing(f) => (
            widget::text(format!("Writing... ({}%)", (f * 100.0) as u8)),
            widget::progress_bar(0.0..=1.0, f),
        ),
        Status::Verifying => (
            widget::text("Verifying..."),
            widget::progress_bar(0.0..=1.0, 0.99),
        ),
        Status::Customizing => (
            widget::text("Customizing..."),
            widget::progress_bar(0.0..=1.0, 0.99),
        ),
    };

    widget::column![
        widget::text(dest).font(constants::FONT_BOLD),
        progress_label.style(widget::text::secondary),
        progress_bar,
    ]
    .spacing(8)
    .into()
}

fn pretty_duration(d: Duration) -> String {
    let secs = d.as_secs();

    if secs >= 60 {
        format!("{}:{:02}", secs / 60, secs % 60)
    } else {
        format!("{}s", secs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pretty_duration_formats_minutes_and_seconds() {
        assert_eq!(pretty_duration(Duration::from_secs(0)), "0s");
        assert_eq!(pretty_duration(Duration::from_secs(45)), "45s");
        assert_eq!(pretty_duration(Duration::from_secs(60)), "1:00");
        assert_eq!(pretty_duration(Duration::from_secs(125)), "2:05");
    }
}
