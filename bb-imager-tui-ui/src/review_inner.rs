use ratatui::prelude::{Buffer, Line, Rect, Span, Stylize};
use ratatui::symbols::merge::MergeStrategy;
use ratatui::widgets::{self, Widget};

/// Summary labels are padded to this, so their values line up.
const LABEL_WIDTH: usize = 18;

/// The summary shared by the Review and Write Complete pages.
pub(crate) struct State<'a> {
    pub(crate) title: &'static str,
    pub(crate) subtitle: &'static str,
    pub(crate) board: &'a str,
    pub(crate) image: &'a str,
    pub(crate) destinations: &'a [Box<str>],
    pub(crate) modifications_title: &'static str,
    pub(crate) modifications: &'a [&'static str],
    /// Closing line, styled by the page.
    pub(crate) footer: Option<Line<'static>>,
}

impl State<'_> {
    pub(crate) fn view(self, area: Rect, buf: &mut Buffer) {
        let dest_label = if self.destinations.len() > 1 {
            "Storage Devices"
        } else {
            "Storage"
        };

        let mut body = vec![
            Line::from(self.subtitle).italic(),
            Line::default(),
            summary_row("Device", self.board),
            summary_row("Operating System", self.image),
        ];
        // Later destinations go under the first, with an empty label.
        body.extend(
            self.destinations
                .iter()
                .enumerate()
                .map(|(i, d)| summary_row(if i == 0 { dest_label } else { "" }, d)),
        );

        if !self.modifications.is_empty() {
            body.push(Line::default());
            body.push(Line::from(self.modifications_title).bold());
            body.extend(
                self.modifications
                    .iter()
                    .map(|m| Line::from(format!("  • {m}"))),
            );
        }

        if let Some(f) = self.footer {
            body.push(Line::default());
            body.push(f);
        }

        widgets::Paragraph::new(body)
            .block(
                widgets::Block::bordered()
                    .merge_borders(MergeStrategy::Exact)
                    .title(Line::from(format!(" {} ", self.title)).bold())
                    .padding(widgets::Padding::horizontal(1)),
            )
            .render(area, buf);
    }
}

/// One aligned `label  value` line of the summary.
fn summary_row<'a>(label: &str, value: &'a str) -> Line<'a> {
    Line::from(vec![
        Span::from(format!("{label:<LABEL_WIDTH$}")).bold(),
        Span::from(value),
    ])
}
