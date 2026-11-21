use std::path::Path;
use std::sync::Arc;

use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Line, Rect, Span, Stylize};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::widgets::Widget;
use ratatui::{layout, widgets};

use crate::helpers::{HeaderEntry, page_type1};

const HINTS: [&str; 6] = [
    "↵ continue",
    "space select",
    "a all drives",
    "/ search",
    "⌫ back",
    "C-c exit",
];

const SAVE_TO_FILE: &str = "Save To File";

/// Identifies a selected destination.
///
/// Devices are keyed by their stable hardware identifier rather than by
/// position: the host re-enumerates every second, so an index could resolve to
/// a different device than the one that was picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DestId {
    Device(Box<str>),
    /// The image is written to a file rather than a device.
    SaveToFile(Box<Path>),
}

/// One row of the device list.
///
/// The "Save To File" row is not one of these: it is derived from
/// [`State::image_file_name`], so the two cannot disagree.
#[derive(Debug, Clone)]
pub struct DestinationItem {
    /// The device's stable hardware identifier.
    pub id: Box<str>,
    pub label: Box<str>,
    /// Shown dimmed after the label: the device size, where there is one.
    pub subtitle: Option<Box<str>>,
}

pub struct State {
    /// Enumerated devices only; the "Save To File" row follows them.
    pub destinations: Box<[DestinationItem]>,
    pub selected: Vec<DestId>,
    pub filter_destination: bool,
    /// Only here so the border can show what was typed; the host does the
    /// filtering and hands back a new [`State::destinations`].
    pub search: Option<String>,
    /// Suggested file name, already normalized by the host. `Some` exactly when
    /// the image has something to write out, which is what offers the
    /// "Save To File" row.
    pub image_file_name: Option<Arc<str>>,
    /// The image's note, else the board's.
    pub instruction: Option<Box<str>>,
    pub state: widgets::ListState,
}

impl State {
    pub fn new(
        destinations: Box<[DestinationItem]>,
        image_file_name: Option<Arc<str>>,
        instruction: Option<Box<str>>,
    ) -> Self {
        Self {
            destinations,
            selected: Vec::new(),
            // Destinations start filtered, as in the GUI.
            filter_destination: true,
            search: None,
            image_file_name,
            instruction,
            state: widgets::ListState::default().with_selected(Some(0)),
        }
    }

    /// The destination under the cursor, in the form [`State::selected`] holds.
    ///
    /// The "Save To File" row yields the bare file name, i.e. a path relative
    /// to the working directory.
    pub fn highlighted(&self) -> Option<DestId> {
        let i = self.state.selected()?;
        match self.destinations.get(i) {
            Some(d) => Some(DestId::Device(d.id.clone())),
            None if i == self.destinations.len() => self
                .image_file_name
                .as_ref()
                .map(|n| DestId::SaveToFile(Path::new(n.as_ref()).into())),
            None => None,
        }
    }

    pub fn view(&mut self, area: Rect, buf: &mut Buffer) {
        let body = page_type1(area, buf, HINTS, HeaderEntry::Storage);

        let list_area = match self.instruction.as_deref() {
            Some(instr) => {
                let lines = [Line::from("Special instructions").bold()]
                    .into_iter()
                    .chain(instr.lines().map(Line::from))
                    .collect::<Vec<_>>();
                // Text plus top and bottom border.
                let height = u16::try_from(lines.len())
                    .unwrap_or(u16::MAX)
                    .saturating_add(2);

                let [list, instr_area] = layout::Layout::vertical([
                    layout::Constraint::Fill(1),
                    layout::Constraint::Length(height),
                ])
                .spacing(layout::Spacing::Overlap(1))
                .areas(body);

                widgets::Paragraph::new(lines)
                    .block(widgets::Block::bordered().merge_borders(MergeStrategy::Exact))
                    .render(instr_area, buf);
                list
            }
            None => body,
        };

        let width = self
            .destinations
            .iter()
            .map(|d| d.label.chars().count())
            .chain(self.image_file_name.as_ref().map(|_| SAVE_TO_FILE.len()))
            .max()
            .unwrap_or(0);

        let selected = &self.selected;
        let items = self
            .destinations
            .iter()
            .map(|d| {
                let checked = selected
                    .iter()
                    .any(|x| matches!(x, DestId::Device(id) if *id == d.id));
                row(checked, &d.label, width, d.subtitle.as_deref())
            })
            .chain(self.image_file_name.as_deref().map(|n| {
                let checked = selected.iter().any(|x| matches!(x, DestId::SaveToFile(_)));
                row(checked, SAVE_TO_FILE, width, Some(n))
            }))
            .collect::<Vec<_>>();

        let info = match (selected.len(), self.filter_destination) {
            (0, true) => None,
            (n, true) => Some(format!("{n} selected")),
            (0, false) => Some("all drives".to_owned()),
            (n, false) => Some(format!("{n} selected · all drives")),
        };

        crate::helpers::list_with_search(
            items,
            self.search.as_deref(),
            info,
            list_area,
            buf,
            &mut self.state,
        );
    }

    pub fn handle_input(&mut self, evt: event::Event) -> Option<crate::Message> {
        match evt {
            // Any two "Save To File" entries count as the same row.
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Char(' '),
                modifiers: event::KeyModifiers::NONE,
                kind: event::KeyEventKind::Press,
                ..
            }) if self.search.is_none()
                && let Some(id) = self.highlighted() =>
            {
                let same = |x: &DestId| {
                    matches!((x, &id), (DestId::SaveToFile(_), DestId::SaveToFile(_))) || *x == id
                };
                match self.selected.iter().position(same) {
                    Some(i) => {
                        self.selected.remove(i);
                    }
                    None => self.selected.push(id),
                }
                None
            }
            event::Event::Key(event::KeyEvent {
                code: event::KeyCode::Char('a'),
                modifiers: event::KeyModifiers::NONE,
                kind: event::KeyEventKind::Press,
                ..
            }) if self.search.is_none() => {
                self.filter_destination = !self.filter_destination;
                Some(crate::Message::SearchUpdated)
            }
            _ => crate::helpers::list_with_search_input(&mut self.search, &mut self.state, evt),
        }
    }
}

/// `[x] label  subtitle`, with the label padded to `width` so subtitles line up.
fn row<'a>(
    checked: bool,
    label: &'a str,
    width: usize,
    subtitle: Option<&'a str>,
) -> widgets::ListItem<'a> {
    let check = if checked {
        Span::from("[x] ").green()
    } else {
        Span::from("[ ] ")
    };
    let mut line = Line::from(vec![check, Span::from(format!("{label:<width$}"))]);
    if let Some(s) = subtitle {
        line.push_span(Span::from(format!("  {s}")).dim());
    }
    widgets::ListItem::new(line)
}
