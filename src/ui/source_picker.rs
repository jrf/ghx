use ratatui::{Frame, layout::Rect};

use crate::ui::picker::{PICKER_HINT, Picker, PickerRow, filter_indices};
use crate::ui::repo_list::RepoList;

/// Type-to-filter picker for the repository source: My Repos, Starred, or
/// an organization.
pub struct SourcePicker {
    pub visible: bool,
    filter: String,
    filtered_indices: Vec<usize>,
    selected: usize,
}

impl SourcePicker {
    pub fn new() -> Self {
        Self {
            visible: false,
            filter: String::new(),
            filtered_indices: Vec::new(),
            selected: 0,
        }
    }

    pub fn open(&mut self, repos: &RepoList) {
        self.visible = true;
        self.filter.clear();
        self.refilter(repos);
        self.selected = self
            .filtered_indices
            .iter()
            .position(|&index| index == repos.active_source_index())
            .unwrap_or(0);
    }

    pub fn close(&mut self) {
        self.visible = false;
        self.filter.clear();
    }

    pub fn on_filter_key(&mut self, key: char, repos: &RepoList) {
        self.filter.push(key);
        self.refilter(repos);
        self.selected = 0;
    }

    pub fn on_filter_backspace(&mut self, repos: &RepoList) {
        self.filter.pop();
        self.refilter(repos);
        self.selected = 0;
    }

    pub fn move_down(&mut self) {
        if self.selected + 1 < self.filtered_indices.len() {
            self.selected += 1;
        }
    }

    pub fn move_up(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }

    pub fn move_to_first(&mut self) {
        self.selected = 0;
    }

    pub fn move_to_last(&mut self) {
        self.selected = self.filtered_indices.len().saturating_sub(1);
    }

    pub fn selected_source_index(&self) -> Option<usize> {
        self.filtered_indices.get(self.selected).copied()
    }

    fn refilter(&mut self, repos: &RepoList) {
        let labels = repos.source_labels();
        self.filtered_indices = filter_indices(labels.iter().map(String::as_str), &self.filter);
        self.selected = self
            .selected
            .min(self.filtered_indices.len().saturating_sub(1));
    }

    fn note(index: usize, active: usize) -> &'static str {
        match (index == active, index) {
            (true, _) => "active",
            (false, 0) => "personal",
            (false, 1) => "starred",
            (false, _) => "organization",
        }
    }

    pub fn render(&mut self, f: &mut Frame, repos: &RepoList, area: Rect) {
        // Organizations can finish loading while the picker is already open.
        self.refilter(repos);
        let labels = repos.source_labels();
        let active = repos.active_source_index();
        let content_width = labels
            .iter()
            .enumerate()
            .map(|(index, label)| label.chars().count() + 2 + Self::note(index, active).len())
            .max()
            .unwrap_or(0);
        let rows = self
            .filtered_indices
            .iter()
            .map(|&index| PickerRow {
                label: &labels[index],
                note: Some(Self::note(index, active)),
            })
            .collect();
        Picker {
            title: "Repository source",
            hint: PICKER_HINT,
            empty_message: "no matching source",
            filter: &self.filter,
            rows,
            selected: self.selected,
            total_rows: labels.len(),
            content_width,
        }
        .render(f, area);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repos_with_orgs() -> RepoList {
        let mut repos = RepoList::new();
        repos.orgs = vec!["Synthetic Alpha".into(), "Synthetic Beta".into()];
        repos
    }

    #[test]
    fn filters_sources_and_preserves_underlying_index() {
        let repos = repos_with_orgs();
        let mut picker = SourcePicker::new();
        picker.open(&repos);

        for c in "beta".chars() {
            picker.on_filter_key(c, &repos);
        }

        assert_eq!(picker.filtered_indices, vec![3]);
        assert_eq!(picker.selected_source_index(), Some(3));
    }

    #[test]
    fn opens_on_active_source_and_clamps_movement() {
        let mut repos = repos_with_orgs();
        repos.set_source_by_index(2);
        let mut picker = SourcePicker::new();
        picker.open(&repos);
        assert_eq!(picker.selected_source_index(), Some(2));

        picker.move_down();
        picker.move_down(); // stops at the last source
        assert_eq!(picker.selected_source_index(), Some(3));

        picker.on_filter_key('z', &repos);
        assert_eq!(picker.selected_source_index(), None);
        picker.on_filter_backspace(&repos);
        assert_eq!(picker.selected_source_index(), Some(0));
    }
}
