//! Shared type-to-filter popup used by the theme and repository source
//! pickers, styled after cairn's theme popup.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};

use crate::theme;

pub const PICKER_HINT: &str = " ↑↓ move  enter select  esc cancel";

/// One row in a picker: the name that is matched and an optional dim note.
pub struct PickerRow<'a> {
    pub label: &'a str,
    pub note: Option<&'a str>,
}

/// Indices of `labels` containing every whitespace-separated word of
/// `filter` ("night moon" finds "tokyo night moon"), ignoring case.
pub fn filter_indices<'a>(labels: impl IntoIterator<Item = &'a str>, filter: &str) -> Vec<usize> {
    let terms: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
    labels
        .into_iter()
        .enumerate()
        .filter(|(_, label)| {
            let label = label.to_lowercase();
            terms.iter().all(|term| label.contains(term))
        })
        .map(|(index, _)| index)
        .collect()
}

pub struct Picker<'a> {
    pub title: &'a str,
    pub hint: &'a str,
    pub empty_message: &'a str,
    pub filter: &'a str,
    /// Rows matching `filter`.
    pub rows: Vec<PickerRow<'a>>,
    /// Highlighted position in `rows`.
    pub selected: usize,
    /// Rows in the unfiltered list. The popup is sized to these so the box
    /// keeps its size while you type.
    pub total_rows: usize,
    /// Width needed by the widest unfiltered row, including its note.
    pub content_width: usize,
}

impl Picker<'_> {
    pub fn render(&self, f: &mut Frame, area: Rect) {
        let t = theme::current();
        let rows = self.total_rows.max(1) as u16;
        let height = (rows + 4).min(area.height.saturating_sub(2)).max(5);
        let width = ((self.content_width + 3).max(self.hint.chars().count()) as u16 + 3)
            .min(area.width.saturating_sub(4));
        let popup = Rect::new(
            area.x + area.width.saturating_sub(width) / 2,
            area.y + area.height.saturating_sub(height) / 2,
            width,
            height.min(area.height),
        );

        f.render_widget(Clear, popup);

        let block = Block::default()
            .borders(Borders::ALL)
            .style(Style::default().bg(t.popup_bg))
            .border_style(Style::default().fg(t.popup_border))
            .title(format!(" {} ", self.title))
            .title_style(Style::default().fg(t.accent).add_modifier(Modifier::BOLD));
        let inner = block.inner(popup);
        f.render_widget(block, popup);

        let chunks = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(inner);

        let s_text = Style::default().fg(t.fg);
        let s_dim = Style::default().fg(t.dim);

        let filter_line = if self.filter.is_empty() {
            Line::from(Span::styled(" type to filter...", s_dim))
        } else {
            Line::from(vec![
                Span::styled(" > ", Style::default().fg(t.accent)),
                Span::styled(self.filter, s_text),
            ])
        };
        f.render_widget(Paragraph::new(filter_line), chunks[0]);

        let max_visible = usize::from(chunks[1].height).max(1);
        let scroll = self.selected.saturating_sub(max_visible.saturating_sub(1));

        let mut lines: Vec<Line> = self
            .rows
            .iter()
            .enumerate()
            .skip(scroll)
            .take(max_visible)
            .map(|(i, row)| {
                let is_selected = i == self.selected;
                let prefix = if is_selected { " > " } else { "   " };
                let style = if is_selected {
                    Style::default()
                        .fg(t.fg)
                        .bg(t.cursor_bg)
                        .add_modifier(Modifier::BOLD)
                } else {
                    s_text
                };
                let mut spans = vec![Span::styled(format!("{prefix}{}", row.label), style)];
                if let Some(note) = row.note {
                    let note_style = if is_selected {
                        s_dim.bg(t.cursor_bg)
                    } else {
                        s_dim
                    };
                    spans.push(Span::styled(format!("  {note}"), note_style));
                }
                Line::from(spans)
            })
            .collect();
        if lines.is_empty() {
            lines.push(Line::from(Span::styled(
                format!("   {}", self.empty_message),
                s_dim,
            )));
        }
        f.render_widget(Paragraph::new(lines), chunks[1]);

        f.render_widget(
            Paragraph::new(Line::from(Span::styled(self.hint, s_dim))),
            chunks[2],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_matches_every_word_in_any_order() {
        let labels = ["My Repos", "Starred", "rust-lang", "tokyo night moon"];
        assert_eq!(filter_indices(labels, ""), vec![0, 1, 2, 3]);
        assert_eq!(filter_indices(labels, "MOON night"), vec![3]);
        assert_eq!(filter_indices(labels, "r"), vec![0, 1, 2]);
        assert!(filter_indices(labels, "zzz").is_empty());
    }
}
