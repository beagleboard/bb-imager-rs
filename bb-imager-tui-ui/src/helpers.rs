use ratatui::crossterm::event;
use ratatui::prelude::{Buffer, Line, Rect, Style};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::{layout, widgets};

/// The sidebar entry a page belongs to, highlighted while it is shown.
///
/// Declared in flow order, so earlier steps compare less.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum HeaderEntry {
    Hardware,
    Software,
    Storage,
    Modify,
    Review,
    Write,
}

impl HeaderEntry {
    /// Text shown for this entry in the sidebar.
    const fn label(self) -> &'static str {
        match self {
            Self::Hardware => "Hardware",
            Self::Software => "Software",
            Self::Storage => "Storage",
            Self::Modify => "Modify",
            Self::Review => "Review",
            Self::Write => "Write",
        }
    }

    const fn id(self) -> usize {
        match self {
            Self::Hardware => 0,
            Self::Software => 1,
            Self::Storage => 2,
            Self::Modify => 3,
            Self::Review => 4,
            Self::Write => 5,
        }
    }
}

impl From<HeaderEntry> for Line<'static> {
    fn from(value: HeaderEntry) -> Self {
        Self::from(value.label())
    }
}

/// Key handling shared by [`list_with_search`] pages: moving the cursor,
/// enter, back, exit, and editing the search query.
pub(crate) fn list_with_search_input(
    search: &mut Option<String>,
    state: &mut widgets::ListState,
    evt: event::Event,
) -> Option<crate::Message> {
    match evt {
        event::Event::Key(event::KeyEvent {
            code: event::KeyCode::Up,
            modifiers: event::KeyModifiers::NONE,
            kind: event::KeyEventKind::Press,
            ..
        }) => {
            state.select_previous();
            None
        }
        event::Event::Key(event::KeyEvent {
            code: event::KeyCode::Down,
            modifiers: event::KeyModifiers::NONE,
            kind: event::KeyEventKind::Press,
            ..
        }) => {
            state.select_next();
            None
        }
        event::Event::Key(event::KeyEvent {
            code: event::KeyCode::Char('/'),
            modifiers: event::KeyModifiers::NONE,
            kind: event::KeyEventKind::Press,
            ..
        }) => {
            *search = Some(String::new());
            Some(crate::Message::SearchUpdated)
        }
        event::Event::Key(event::KeyEvent {
            code: event::KeyCode::Esc,
            modifiers: event::KeyModifiers::NONE,
            kind: event::KeyEventKind::Press,
            ..
        }) => {
            let _ = search.take();
            state.select_first();
            Some(crate::Message::SearchUpdated)
        }
        event::Event::Key(event::KeyEvent {
            code: event::KeyCode::Backspace,
            modifiers: event::KeyModifiers::NONE,
            kind: event::KeyEventKind::Press,
            ..
        }) if let Some(s) = search => {
            let _ = s.pop();
            state.select_first();
            Some(crate::Message::SearchUpdated)
        }
        event::Event::Key(event::KeyEvent {
            code: event::KeyCode::Char(c),
            modifiers: event::KeyModifiers::NONE | event::KeyModifiers::SHIFT,
            kind: event::KeyEventKind::Press,
            ..
        }) if let Some(s) = search => {
            s.push(c);
            state.select_first();
            Some(crate::Message::SearchUpdated)
        }
        // After the search arm, so Backspace edits a query before it goes back.
        _ => common_input(evt),
    }
}

pub(crate) fn common_input(evt: event::Event) -> Option<crate::Message> {
    match evt {
        event::Event::Key(event::KeyEvent {
            code: event::KeyCode::Char('c'),
            modifiers: event::KeyModifiers::CONTROL,
            kind: event::KeyEventKind::Press,
            ..
        }) => Some(crate::Message::Exit),
        event::Event::Key(event::KeyEvent {
            code: event::KeyCode::Enter,
            modifiers: event::KeyModifiers::NONE,
            kind: event::KeyEventKind::Press,
            ..
        }) => Some(crate::Message::Enter),
        event::Event::Key(event::KeyEvent {
            code: event::KeyCode::Backspace,
            modifiers: event::KeyModifiers::NONE,
            kind: event::KeyEventKind::Press,
            ..
        }) => Some(crate::Message::Back),
        _ => None,
    }
}

pub(crate) fn list_with_search<'a, T>(
    items: T,
    search_str: Option<&str>,
    // Shown at the top-right of the border, e.g. a selection count.
    info: Option<String>,
    area: Rect,
    buf: &mut Buffer,
    state: &mut widgets::ListState,
) where
    T: IntoIterator,
    <T as IntoIterator>::Item: Into<widgets::ListItem<'a>>,
{
    let list_block = widgets::Block::bordered().merge_borders(MergeStrategy::Exact);
    let list_block = if let Some(s) = search_str {
        list_block.title(format!(" / {} ", s))
    } else {
        list_block
    };
    let list_block = match info {
        Some(x) => list_block.title_top(Line::from(format!(" {x} ")).right_aligned()),
        None => list_block,
    };

    let list = widgets::List::new(items)
        .highlight_symbol("> ")
        .highlight_style(Style::new().green().bold())
        .block(list_block);

    widgets::StatefulWidget::render(list, area, buf, state);
}

pub(crate) fn page_type1<const C: usize>(
    area: Rect,
    buf: &mut Buffer,
    hints: [&'static str; C],
    current_page: HeaderEntry,
) -> Rect {
    let layout = layout::Layout::vertical([
        layout::Constraint::Length(3),
        layout::Constraint::Fill(1),
        layout::Constraint::Length(3),
    ])
    .spacing(layout::Spacing::Overlap(1));

    let [header, body, footer] = layout.areas(area);

    crate::helpers::header(current_page, header, buf);
    crate::helpers::footer(hints, footer, buf);

    body
}

fn header(current: HeaderEntry, area: Rect, buf: &mut Buffer) {
    let tabs = widgets::Tabs::new([
        HeaderEntry::Hardware,
        HeaderEntry::Software,
        HeaderEntry::Storage,
        HeaderEntry::Modify,
        HeaderEntry::Review,
        HeaderEntry::Write,
    ])
    .select(Some(current.id()))
    .block(widgets::Block::bordered().title("BeagleBoard Imager"));

    widgets::Widget::render(tabs, area, buf);
}

fn footer<const C: usize>(hints: [&'static str; C], area: Rect, buf: &mut Buffer) {
    let hints = widgets::Tabs::new(hints)
        .block(widgets::Block::bordered().merge_borders(MergeStrategy::Exact))
        .select(None);
    widgets::Widget::render(hints, area, buf);
}
