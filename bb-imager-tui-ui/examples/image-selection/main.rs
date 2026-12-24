use bb_config::config;
use bb_imager_tui_ui::image_selection::{self, ImageId, ImageItem};
use ratatui::crossterm::event;

/// Every item tagged with the sublist it lives in; `None` is the root.
///
/// Stands in for the sqlite queries the real app uses to resolve a level.
struct Catalog(Vec<(Option<i64>, ImageItem)>);

impl Catalog {
    /// The items of one level or, with a non-empty `search`, every image on
    /// any level whose label contains it, ignoring case. Mirrors the host's
    /// `os_image_items` / `os_images_by_name`: sublists never match a search.
    fn items(&self, parent: Option<i64>, search: Option<&str>) -> Vec<ImageItem> {
        match search.filter(|s| !s.is_empty()) {
            None => self
                .0
                .iter()
                .filter(|(p, _)| *p == parent)
                .map(|(_, x)| x.clone())
                .collect(),
            Some(s) => {
                let s = s.to_lowercase();
                self.0
                    .iter()
                    .filter(|(_, x)| {
                        matches!(x.id, ImageId::OsImage(_)) && x.label.to_lowercase().contains(&s)
                    })
                    .map(|(_, x)| x.clone())
                    .collect()
            }
        }
    }

    /// The sublist holding `sublist`, i.e. where "back" leads.
    fn parent(&self, sublist: i64) -> Option<i64> {
        self.0
            .iter()
            .find(|(_, x)| matches!(x.id, ImageId::OsSublist((id, _)) if id == sublist))
            .and_then(|(p, _)| *p)
    }
}

fn item(id: ImageId, label: &'static str) -> ImageItem {
    ImageItem {
        id,
        label: label.into(),
    }
}

struct State {
    inner: image_selection::State,
    catalog: Catalog,
    /// Current sublist; `None` is the root. The host owns the tree, the page
    /// is only handed a fresh flat list.
    pos: Option<i64>,
}

impl State {
    fn new() -> Self {
        let catalog = Catalog(vec![
            (None, item(ImageId::OsImage(1), "Debian 13 XFCE")),
            (
                None,
                item(
                    ImageId::OsSublist((10, config::Flasher::SdCard)),
                    "Older Debian Images",
                ),
            ),
            (Some(10), item(ImageId::OsImage(2), "Debian 13 Minimal")),
            (
                Some(10),
                item(
                    ImageId::OsSublist((11, config::Flasher::SdCard)),
                    "Debian 12 (Bookworm)",
                ),
            ),
            (Some(11), item(ImageId::OsImage(3), "Debian 12 XFCE")),
        ]);

        let mut res = Self {
            inner: image_selection::State::new(Box::default()),
            catalog,
            pos: None,
        };
        res.refresh();
        res
    }

    /// Mirrors the host's `update_images`: the local row is appended at every
    /// level, not stored in the catalog, so search never hides it.
    fn refresh(&mut self) {
        let mut imgs = self.catalog.items(self.pos, self.inner.search.as_deref());
        imgs.push(item(
            ImageId::Local(config::Flasher::SdCard),
            "Select Local Image",
        ));

        self.inner.images = imgs.into();
        self.inner.state.select_first();
    }

    /// Enter a sublist (or the root), leaving any search behind.
    fn goto(&mut self, pos: Option<i64>) {
        self.pos = pos;
        self.inner.search = None;
        self.refresh();
    }
}

fn main() -> std::io::Result<()> {
    let mut state = State::new();

    ratatui::run(|t| {
        loop {
            t.draw(|f| state.inner.view(f.area(), f.buffer_mut()))?;

            match event::read()? {
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char('c'),
                    modifiers: event::KeyModifiers::CONTROL,
                    ..
                }) => break,
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Up,
                    ..
                }) => state.inner.state.select_previous(),
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Down,
                    ..
                }) => state.inner.state.select_next(),
                // Images and the local row lead to the next page, which this
                // example does not have.
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Enter,
                    ..
                }) if let Some(ImageId::OsSublist((id, _))) = state
                    .inner
                    .state
                    .selected()
                    .and_then(|i| state.inner.images.get(i))
                    .map(|x| x.id) =>
                {
                    state.goto(Some(id));
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char('/'),
                    ..
                }) if state.inner.search.is_none() => {
                    state.inner.search = Some("".into());
                    state.refresh();
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Esc,
                    ..
                }) if state.inner.search.is_some() => {
                    state.inner.search = None;
                    state.refresh();
                }
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Backspace,
                    ..
                }) if let Some(s) = &mut state.inner.search => {
                    s.pop();
                    state.refresh();
                }
                // After the search arm, so Backspace edits a query before it goes up.
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Backspace,
                    ..
                }) if let Some(pos) = state.pos => state.goto(state.catalog.parent(pos)),
                event::Event::Key(event::KeyEvent {
                    code: event::KeyCode::Char(c),
                    ..
                }) if let Some(s) = &mut state.inner.search => {
                    s.push(c);
                    state.refresh();
                }
                _ => {}
            }
        }

        Ok(())
    })
}
