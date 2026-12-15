use crate::gh::{self, Repo, UserList};
use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{List, ListItem, ListState, Paragraph, Wrap},
};
use std::collections::HashMap;
use std::sync::mpsc;
use std::thread;

use super::*;

enum ListsMode {
    Names,
    Repos,
}

pub struct ListsView {
    lists: Vec<UserList>,
    name_state: ListState,
    repo_state: ListState,
    mode: ListsMode,
    selected_list: usize,
    loading: bool,
    error: Option<String>,
    filter: String,
    pub filtering: bool,
    filtered_name_indices: Vec<usize>,
    filtered_indices: Vec<usize>,
    rx: Option<mpsc::Receiver<Result<Vec<UserList>, String>>>,
    /// Repositories per list id, fetched lazily when a list is opened.
    items: HashMap<String, Vec<Repo>>,
    items_loading: Option<String>,
    items_error: Option<String>,
    items_rx: Option<mpsc::Receiver<ItemsResult>>,
}

type ItemsResult = (String, Result<Vec<Repo>, String>);

impl ListsView {
    pub fn new() -> Self {
        Self {
            lists: Vec::new(),
            name_state: ListState::default(),
            repo_state: ListState::default(),
            mode: ListsMode::Names,
            selected_list: 0,
            loading: false,
            error: None,
            filter: String::new(),
            filtering: false,
            filtered_name_indices: Vec::new(),
            filtered_indices: Vec::new(),
            rx: None,
            items: HashMap::new(),
            items_loading: None,
            items_error: None,
            items_rx: None,
        }
    }

    pub fn ensure_loaded(&mut self) {
        if !self.lists.is_empty() || self.loading || self.error.is_some() {
            return;
        }
        self.load();
    }

    pub fn has_error(&self) -> bool {
        match self.mode {
            ListsMode::Names => self.error.is_some(),
            ListsMode::Repos => self.items_error.is_some(),
        }
    }

    /// Reloads whatever is currently shown: the repos of the open list, or
    /// the list names.
    pub fn retry(&mut self) {
        match self.mode {
            ListsMode::Repos => {
                if self.items_loading.is_none()
                    && let Some(id) = self.current_list_id()
                {
                    self.load_items(id);
                }
            }
            ListsMode::Names => {
                if !self.loading {
                    self.load();
                }
            }
        }
    }

    fn current_list_id(&self) -> Option<String> {
        self.lists.get(self.selected_list).map(|l| l.id.clone())
    }

    fn current_repos(&self) -> Option<&Vec<Repo>> {
        let list = self.lists.get(self.selected_list)?;
        self.items.get(&list.id)
    }

    fn load_items(&mut self, list_id: String) {
        self.items_loading = Some(list_id.clone());
        self.items_error = None;
        let (tx, rx) = mpsc::channel::<ItemsResult>();
        self.items_rx = Some(rx);

        thread::spawn(move || {
            let result = gh::list_items(&list_id).map_err(|e| e.to_string());
            let _ = tx.send((list_id, result));
        });
    }

    fn load(&mut self) {
        self.loading = true;
        self.error = None;
        self.items.clear();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        thread::spawn(move || {
            let result = gh::list_user_lists().map_err(|e| e.to_string());
            let _ = tx.send(result);
        });
    }

    pub fn poll(&mut self) {
        if let Some(ref rx) = self.rx
            && let Ok(result) = rx.try_recv()
        {
            self.rx = None;
            self.loading = false;
            match result {
                Ok(lists) => {
                    self.lists = lists;
                    self.refilter();
                }
                Err(e) => self.error = Some(e),
            }
        }

        if let Some(ref rx) = self.items_rx
            && let Ok((list_id, result)) = rx.try_recv()
        {
            self.items_rx = None;
            self.items_loading = None;
            match result {
                Ok(repos) => {
                    self.items.insert(list_id.clone(), repos);
                    if self.is_browsing_repos()
                        && self.current_list_id().as_deref() == Some(list_id.as_str())
                    {
                        self.refilter();
                    }
                }
                Err(e) => self.items_error = Some(e),
            }
        }
    }

    pub fn is_browsing_repos(&self) -> bool {
        matches!(self.mode, ListsMode::Repos)
    }

    pub fn has_filter(&self) -> bool {
        !self.filter.is_empty()
    }

    pub fn selected_repo(&self) -> Option<&Repo> {
        if let ListsMode::Repos = self.mode {
            let repos = self.current_repos()?;
            let idx = self.repo_state.selected()?;
            let &real = self.filtered_indices.get(idx)?;
            repos.get(real)
        } else {
            None
        }
    }

    pub fn enter(&mut self) {
        match self.mode {
            ListsMode::Names => {
                if let Some(i) = self.name_state.selected() {
                    let Some(&selected_list) = self.filtered_name_indices.get(i) else {
                        return;
                    };
                    self.selected_list = selected_list;
                    self.mode = ListsMode::Repos;
                    self.filter.clear();
                    self.filtering = false;
                    self.items_error = None;
                    self.refilter();
                    if let Some(id) = self.current_list_id()
                        && !self.items.contains_key(&id)
                        && self.items_loading.as_deref() != Some(id.as_str())
                    {
                        self.load_items(id);
                    }
                }
            }
            ListsMode::Repos => {}
        }
    }

    pub fn go_back(&mut self) -> bool {
        match self.mode {
            ListsMode::Repos => {
                self.mode = ListsMode::Names;
                self.filter.clear();
                self.filtering = false;
                self.refilter();
                true
            }
            ListsMode::Names => false,
        }
    }

    fn refilter(&mut self) {
        if matches!(self.mode, ListsMode::Names) {
            let query = self.filter.to_lowercase();
            self.filtered_name_indices = self
                .lists
                .iter()
                .enumerate()
                .filter(|(_, list)| query.is_empty() || list.name.to_lowercase().contains(&query))
                .map(|(index, _)| index)
                .collect();
            self.name_state
                .select(if self.filtered_name_indices.is_empty() {
                    None
                } else {
                    Some(0)
                });
            return;
        }

        let Some(repos) = self.current_repos() else {
            self.filtered_indices.clear();
            self.repo_state.select(None);
            return;
        };
        {
            if self.filter.is_empty() {
                self.filtered_indices = (0..repos.len()).collect();
            } else {
                let query = self.filter.to_lowercase();
                self.filtered_indices = repos
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| {
                        r.full_name.to_lowercase().contains(&query)
                            || r.description
                                .as_deref()
                                .unwrap_or("")
                                .to_lowercase()
                                .contains(&query)
                    })
                    .map(|(i, _)| i)
                    .collect();
            }
            if self.filtered_indices.is_empty() {
                self.repo_state.select(None);
            } else {
                self.repo_state.select(Some(0));
            }
        }
    }

    pub fn on_filter_key(&mut self, c: char) {
        self.filter.push(c);
        self.refilter();
    }

    pub fn on_filter_backspace(&mut self) {
        self.filter.pop();
        self.refilter();
    }

    pub fn on_filter_clear(&mut self) {
        self.filter.clear();
        self.filtering = false;
        self.refilter();
    }

    fn current_state(&mut self) -> &mut ListState {
        match self.mode {
            ListsMode::Names => &mut self.name_state,
            ListsMode::Repos => &mut self.repo_state,
        }
    }

    fn current_len(&self) -> usize {
        match self.mode {
            ListsMode::Names => self.filtered_name_indices.len(),
            ListsMode::Repos => self.filtered_indices.len(),
        }
    }

    fn total_len(&self) -> usize {
        match self.mode {
            ListsMode::Names => self.lists.len(),
            ListsMode::Repos => self.current_repos().map_or(0, Vec::len),
        }
    }

    pub fn move_down(&mut self) {
        let len = self.current_len();
        let state = self.current_state();
        if let Some(i) = state.selected()
            && i + 1 < len
        {
            state.select(Some(i + 1));
        }
    }

    pub fn move_up(&mut self) {
        let state = self.current_state();
        if let Some(i) = state.selected()
            && i > 0
        {
            state.select(Some(i - 1));
        }
    }

    pub fn move_to_first(&mut self) {
        if self.current_len() > 0 {
            self.current_state().select(Some(0));
        }
    }

    pub fn move_to_last(&mut self) {
        let len = self.current_len();
        if len > 0 {
            self.current_state().select(Some(len - 1));
        }
    }

    pub fn page_down(&mut self, page_size: usize) {
        let len = self.current_len();
        let state = self.current_state();
        if let Some(i) = state.selected() {
            state.select(Some((i + page_size).min(len.saturating_sub(1))));
        }
    }

    pub fn page_up(&mut self, page_size: usize) {
        let state = self.current_state();
        if let Some(i) = state.selected() {
            state.select(Some(i.saturating_sub(page_size)));
        }
    }

    pub fn current_list_name(&self) -> Option<&str> {
        if let ListsMode::Repos = self.mode {
            self.lists.get(self.selected_list).map(|l| l.name.as_str())
        } else {
            None
        }
    }

    pub fn render(&mut self, f: &mut Frame, area: Rect, tick: usize) {
        if self.loading {
            f.render_widget(spinner_line(tick, "Loading lists..."), area);
            return;
        }
        if let Some(ref err) = self.error {
            let message = vec![
                Line::from(Span::styled(
                    format!(" GitHub Lists unavailable: {err}"),
                    Style::default().fg(red()),
                )),
                Line::from(vec![
                    Span::styled(" r", style_key()),
                    Span::styled(" Retry", style_dim()),
                ]),
            ];
            f.render_widget(Paragraph::new(message).wrap(Wrap { trim: false }), area);
            return;
        }

        let content_area = if self.filtering || !self.filter.is_empty() {
            let chunks = ratatui::layout::Layout::vertical([
                ratatui::layout::Constraint::Length(1),
                ratatui::layout::Constraint::Min(1),
            ])
            .split(area);
            let filter_line = if self.filtering {
                Line::from(vec![
                    Span::styled(" / ", style_key()),
                    Span::styled(format!("{}\u{2588}", self.filter), style_normal()),
                ])
            } else {
                Line::from(Span::styled(
                    format!(
                        " filter: {} ({}/{})",
                        self.filter,
                        self.current_len(),
                        self.total_len()
                    ),
                    style_dim(),
                ))
            };
            f.render_widget(filter_line, chunks[0]);
            chunks[1]
        } else {
            area
        };

        match self.mode {
            ListsMode::Names => self.render_names(f, content_area),
            ListsMode::Repos => self.render_repos(f, content_area, tick),
        }
    }

    fn render_names(&mut self, f: &mut Frame, area: Rect) {
        if self.filtered_name_indices.is_empty() {
            let message = if self.filter.is_empty() {
                " No lists found".to_string()
            } else {
                format!(" No lists match ‘{}’", self.filter)
            };
            f.render_widget(Line::from(Span::styled(message, style_dim())), area);
            return;
        }
        let items: Vec<ListItem> = self
            .filtered_name_indices
            .iter()
            .map(|&index| {
                let list = &self.lists[index];
                let count = list.item_count;
                ListItem::new(Line::from(vec![
                    Span::styled(&list.name, style_normal()),
                    Span::styled(format!(" ({count})"), style_dim()),
                ]))
            })
            .collect();

        let list = List::new(items)
            .highlight_style(style_selected())
            .highlight_symbol("> ");

        f.render_stateful_widget(list, area, &mut self.name_state);
    }

    fn render_repos(&mut self, f: &mut Frame, area: Rect, tick: usize) {
        if let Some(ref err) = self.items_error {
            let message = vec![
                Line::from(Span::styled(
                    format!(" Could not load list: {err}"),
                    Style::default().fg(red()),
                )),
                Line::from(vec![
                    Span::styled(" r", style_key()),
                    Span::styled(" Retry", style_dim()),
                ]),
            ];
            f.render_widget(Paragraph::new(message).wrap(Wrap { trim: false }), area);
            return;
        }
        let Some(repos) = self
            .lists
            .get(self.selected_list)
            .and_then(|l| self.items.get(&l.id))
        else {
            f.render_widget(spinner_line(tick, "Loading repositories..."), area);
            return;
        };
        if self.filtered_indices.is_empty() {
            let message = if self.filter.is_empty() {
                " No repositories in this list".to_string()
            } else {
                format!(" No repositories match ‘{}’", self.filter)
            };
            f.render_widget(Line::from(Span::styled(message, style_dim())), area);
            return;
        }

        let items: Vec<ListItem> = self
            .filtered_indices
            .iter()
            .map(|&idx| {
                let repo = &repos[idx];
                let mut spans = vec![Span::styled(&repo.full_name, style_normal())];
                if repo.is_private {
                    spans.push(Span::styled(" ⊝", style_purple()));
                }
                if repo.star_count > 0 {
                    spans.push(Span::styled(format!(" *{}", repo.star_count), style_dim()));
                }
                if let Some(ref ts) = repo.updated_at {
                    spans.push(Span::styled(format!(" · {}", timeago(ts)), style_dim()));
                }
                if let Some(ref desc) = repo.description
                    && !desc.is_empty()
                {
                    spans.push(Span::styled(format!(" — {desc}"), style_dim()));
                }
                ListItem::new(Line::from(spans))
            })
            .collect();

        let list = List::new(items)
            .highlight_style(style_selected())
            .highlight_symbol("> ");

        f.render_stateful_widget(list, area, &mut self.repo_state);
    }
}
