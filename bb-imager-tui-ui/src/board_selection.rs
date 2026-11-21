use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Rect};
use ratatui::widgets;

use crate::helpers::{HeaderEntry, page_type1};

const HINTS: [&str; 4] = ["↵ continue", "↑/↓ move", "/ search", "C-c exit"];

/// One row of the board list.
#[derive(Default, Debug, Clone)]
pub struct Board {
    pub id: i64,
    pub name: Box<str>,
}

impl<'a> From<&'a Board> for widgets::ListItem<'a> {
    fn from(value: &'a Board) -> Self {
        Self::new(value.name.as_ref())
    }
}

#[derive(Debug, Clone)]
pub struct State {
    pub boards: Box<[Board]>,
    pub state: widgets::ListState,
    pub search: Option<String>,
}

impl State {
    pub fn new(boards: Box<[Board]>) -> Self {
        Self {
            boards,
            state: widgets::ListState::default().with_selected(Some(0)),
            search: None,
        }
    }

    pub fn view(&mut self, area: Rect, buf: &mut Buffer) {
        let body = page_type1(area, buf, HINTS, HeaderEntry::Hardware);
        crate::helpers::list_with_search(
            &self.boards,
            self.search.as_deref(),
            None,
            body,
            buf,
            &mut self.state,
        );
    }

    pub fn handle_input(&mut self, evt: event::Event) -> Option<crate::Message> {
        crate::helpers::list_with_search_input(&mut self.search, &mut self.state, evt)
    }
}
