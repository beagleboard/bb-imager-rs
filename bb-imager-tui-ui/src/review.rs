use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Line, Rect, Stylize};

use crate::helpers::{HeaderEntry, page_type1};

const HINTS: [&str; 3] = ["↵ write", "⌫ back", "C-c exit"];

pub struct State {
    pub board: Box<str>,
    pub image: Box<str>,
    pub destinations: Box<[Box<str>]>,
    pub modifications: Box<[&'static str]>,
    /// Whether this run has a Modify step.
    pub has_customization: bool,
}

impl State {
    pub fn view(&self, area: Rect, buf: &mut Buffer) {
        let body = page_type1(area, buf, HINTS, HeaderEntry::Review);

        crate::review_inner::State::from(self).view(body, buf);
    }

    pub fn handle_input(&self, evt: event::Event) -> Option<crate::Message> {
        crate::helpers::common_input(evt)
    }
}

impl<'a> From<&'a State> for crate::review_inner::State<'a> {
    fn from(value: &'a State) -> Self {
        Self {
            title: "Write Image",
            subtitle: "Review your choices before flashing",
            board: &value.board,
            image: &value.image,
            destinations: &value.destinations,
            modifications_title: "Modifications to apply",
            modifications: &value.modifications,
            footer: Some(
                Line::from("⚠ Existing data on the storage above will be overwritten.")
                    .red()
                    .bold(),
            ),
        }
    }
}
