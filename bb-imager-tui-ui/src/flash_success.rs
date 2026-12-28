use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Line, Rect, Stylize};

use crate::helpers::{HeaderEntry, page_type1};

const HINTS: [&str; 2] = ["↵ flash another", "C-c exit"];

pub struct State {
    pub board: Box<str>,
    pub image: Box<str>,
    pub destinations: Box<[Box<str>]>,
    pub modifications: Box<[&'static str]>,
    /// Whether this run has a Modify step.
    pub has_customization: bool,
}

impl<'a> From<&'a State> for crate::review_inner::State<'a> {
    fn from(value: &'a State) -> Self {
        Self {
            title: "Write Complete",
            subtitle: "Device is ready to be used with your BeagleBoard hardware!",
            board: &value.board,
            image: &value.image,
            destinations: &value.destinations,
            modifications_title: "Modifications applied",
            modifications: &value.modifications,
            // Shorter than the GUI's sentence so it fits 80 columns.
            footer: Some(
                Line::from("✓ The storage device was ejected; you can now remove it safely.")
                    .green()
                    .bold(),
            ),
        }
    }
}

impl State {
    pub fn view(&self, area: Rect, buf: &mut Buffer) {
        let body = page_type1(area, buf, HINTS, HeaderEntry::Write);

        crate::review_inner::State::from(self).view(body, buf);
    }

    pub fn handle_input(&self, evt: event::Event) -> Option<crate::Message> {
        crate::helpers::common_input(evt)
    }
}
