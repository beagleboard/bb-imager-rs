use std::borrow::Cow;

use bb_config::config;
use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Rect};
use ratatui::widgets;

use crate::helpers::{HeaderEntry, page_type1};

const HINTS: [&str; 5] = ["↵ continue", "⌫ back", "↑/↓ move", "/ search", "C-c exit"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageId {
    /// The flasher rides along so the host can pick a file filter without a
    /// second lookup; the page never reads it.
    Local(config::Flasher),
    OsImage(i64),
    OsSublist((i64, config::Flasher)),
}

impl ImageId {
    const fn is_sublist(&self) -> bool {
        matches!(self, Self::OsSublist(_))
    }
}

/// One row of the image list.
#[derive(Debug, Clone)]
pub struct ImageItem {
    pub id: ImageId,
    pub label: Cow<'static, str>,
}

impl<'a> From<&'a ImageItem> for widgets::ListItem<'a> {
    fn from(value: &'a ImageItem) -> Self {
        if value.id.is_sublist() {
            Self::new(format!("{} >", value.label.as_ref()))
        } else {
            Self::new(value.label.as_ref())
        }
    }
}

pub struct State {
    pub images: Box<[ImageItem]>,
    pub state: widgets::ListState,
    pub search: Option<String>,
}

impl State {
    pub fn new(images: Box<[ImageItem]>) -> Self {
        Self {
            images,
            state: widgets::ListState::default().with_selected(Some(0)),
            search: None,
        }
    }

    pub fn view(&mut self, area: Rect, buf: &mut Buffer) {
        let body = page_type1(area, buf, HINTS, HeaderEntry::Software);
        crate::helpers::list_with_search(
            &self.images,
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
