use crate::gh;
use crate::gh::ItemKind;
use crate::theme::{self, Theme};
use crate::ui::account_picker::AccountPicker;
use crate::ui::item_detail::ItemDetailView;
use crate::ui::lists_view::ListsView;
use crate::ui::notif_list::NotifList;
use crate::ui::repo_detail::RepoDetailView;
use crate::ui::repo_list::RepoList;
use crate::ui::search::SearchView;
use crate::ui::source_picker::SourcePicker;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Screen {
    Home,
    RepoDetail,
    ItemDetail,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    Repos,
    Lists,
    Search,
    Notifications,
}

pub struct App {
    pub screen: Screen,
    pub tab: Tab,
    pub repo_list: RepoList,
    pub repo_detail: Option<RepoDetailView>,
    pub item_detail: Option<ItemDetailView>,
    pub lists_view: ListsView,
    pub notif_list: NotifList,
    pub search: SearchView,
    pub account_picker: AccountPicker,
    pub source_picker: SourcePicker,
    pub selected_repo: Option<String>,
    pub context_repo: Option<String>,
    pub should_quit: bool,
    pub show_help: bool,
    pub show_actions: bool,
    pub tick: usize,
    // Theme picker
    pub show_theme_picker: bool,
    pub themes: Vec<(String, Theme)>,
    pub theme_index: usize,
    pub original_theme_index: usize,
    /// Text typed into the theme picker to narrow the list.
    pub theme_filter: String,
    /// Indices into `themes` that match `theme_filter`, in catalog order.
    pub theme_filtered: Vec<usize>,
    /// Highlighted row, as a position in `theme_filtered`.
    pub theme_selected: usize,
    item_origin: Screen,
}

impl App {
    pub fn new(context_repo: Option<String>) -> Self {
        let themes = theme::load_all_themes();
        let configured = theme::configured_theme_name();
        let theme_index = themes
            .iter()
            .position(|(n, _)| n == &configured)
            .unwrap_or(0);

        Self {
            screen: Screen::Home,
            tab: Tab::Repos,
            repo_list: RepoList::new(),
            repo_detail: None,
            item_detail: None,
            lists_view: ListsView::new(),
            notif_list: NotifList::new(),
            search: SearchView::new(),
            account_picker: AccountPicker::new(),
            source_picker: SourcePicker::new(),
            selected_repo: None,
            context_repo,
            should_quit: false,
            show_help: false,
            show_actions: false,
            tick: 0,
            show_theme_picker: false,
            themes,
            theme_index,
            original_theme_index: 0,
            theme_filter: String::new(),
            theme_filtered: Vec::new(),
            theme_selected: 0,
            item_origin: Screen::Home,
        }
    }

    pub fn init(&mut self) {
        self.repo_list.load_orgs();
        self.repo_list.load();

        if let Some(ref repo) = self.context_repo {
            let name = repo.clone();
            self.selected_repo = Some(name.clone());
            self.repo_detail = Some(RepoDetailView::new(name));
            self.screen = Screen::RepoDetail;
        }
    }

    pub fn reload_after_account_switch(&mut self) {
        self.screen = Screen::Home;
        self.tab = Tab::Repos;
        self.repo_list = RepoList::new();
        self.repo_detail = None;
        self.item_detail = None;
        self.lists_view = ListsView::new();
        self.notif_list = NotifList::new();
        self.search = SearchView::new();
        self.source_picker = SourcePicker::new();
        self.selected_repo = None;
        self.context_repo = None;
        self.repo_list.load_orgs();
        self.repo_list.load();
    }

    pub fn open_theme_picker(&mut self) {
        self.original_theme_index = self.theme_index;
        self.theme_filter.clear();
        self.rebuild_theme_filter();
        self.theme_selected = self
            .theme_filtered
            .iter()
            .position(|&i| i == self.theme_index)
            .unwrap_or(0);
        self.show_theme_picker = true;
    }

    /// Keep themes whose name contains every typed word ("night moon" finds
    /// "tokyo night moon"), ignoring case.
    fn rebuild_theme_filter(&mut self) {
        let terms: Vec<String> = self
            .theme_filter
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        self.theme_filtered = self
            .themes
            .iter()
            .enumerate()
            .filter(|(_, (name, _))| {
                let name = name.replace('-', " ").to_lowercase();
                terms.iter().all(|term| name.contains(term))
            })
            .map(|(i, _)| i)
            .collect();
        self.theme_selected = 0;
    }

    /// Preview the highlighted theme; with no match, show the original
    /// rather than whatever was last highlighted.
    fn preview_selected_theme(&mut self) {
        let index = self
            .theme_filtered
            .get(self.theme_selected)
            .copied()
            .unwrap_or(self.original_theme_index);
        if let Some((_, theme)) = self.themes.get(index) {
            self.theme_index = index;
            theme::set_theme(theme.clone());
        }
    }

    pub fn theme_picker_select(&mut self, position: usize) {
        if position < self.theme_filtered.len() {
            self.theme_selected = position;
            self.preview_selected_theme();
        }
    }

    pub fn theme_picker_move_down(&mut self) {
        let last = self.theme_filtered.len().saturating_sub(1);
        self.theme_picker_select((self.theme_selected + 1).min(last));
    }

    pub fn theme_picker_move_up(&mut self) {
        self.theme_picker_select(self.theme_selected.saturating_sub(1));
    }

    pub fn theme_picker_move_to_last(&mut self) {
        self.theme_picker_select(self.theme_filtered.len().saturating_sub(1));
    }

    pub fn theme_picker_type(&mut self, c: char) {
        self.theme_filter.push(c);
        self.rebuild_theme_filter();
        self.preview_selected_theme();
    }

    pub fn theme_picker_backspace(&mut self) {
        self.theme_filter.pop();
        self.rebuild_theme_filter();
        self.preview_selected_theme();
    }

    pub fn theme_picker_confirm(&mut self) {
        self.show_theme_picker = false;
    }

    pub fn theme_picker_cancel(&mut self) {
        self.theme_index = self.original_theme_index;
        theme::set_theme(self.themes[self.theme_index].1.clone());
        self.show_theme_picker = false;
    }

    pub fn next_tab(&mut self) {
        self.tab = match self.tab {
            Tab::Repos => Tab::Lists,
            Tab::Lists => Tab::Search,
            Tab::Search => Tab::Notifications,
            Tab::Notifications => Tab::Repos,
        };
    }

    pub fn prev_tab(&mut self) {
        self.tab = match self.tab {
            Tab::Repos => Tab::Notifications,
            Tab::Lists => Tab::Repos,
            Tab::Search => Tab::Lists,
            Tab::Notifications => Tab::Search,
        };
    }

    pub fn open_source_picker(&mut self) {
        self.source_picker.open(&self.repo_list);
    }

    pub fn select_repo_source(&mut self, index: usize) {
        self.screen = Screen::Home;
        self.tab = Tab::Repos;
        self.repo_detail = None;
        self.item_detail = None;
        self.selected_repo = None;
        self.repo_list.select_source_by_index(index);
    }

    pub fn on_enter(&mut self) {
        match self.screen {
            Screen::Home if self.tab == Tab::Repos => {
                if let Some(repo) = self.repo_list.selected_repo() {
                    self.enter_repo(repo.full_name.clone());
                }
            }
            Screen::Home if self.tab == Tab::Lists => {
                if self.lists_view.is_browsing_repos() {
                    if let Some(repo) = self.lists_view.selected_repo() {
                        self.enter_repo(repo.full_name.clone());
                    }
                } else {
                    self.lists_view.enter();
                }
            }
            Screen::Home if self.tab == Tab::Search => {
                if let Some(repo) = self.search.selected_repo() {
                    self.enter_repo(repo.full_name.clone());
                }
            }
            Screen::Home if self.tab == Tab::Notifications => {
                if let Some(target) = self
                    .notif_list
                    .selected()
                    .and_then(|notification| notification.item_target())
                {
                    self.enter_item(target.repo, target.number, target.kind);
                }
            }
            Screen::RepoDetail => {
                let selected = self
                    .repo_detail
                    .as_ref()
                    .and_then(|detail| match detail.tab {
                        crate::ui::repo_detail::RepoTab::Issues => detail
                            .selected_issue_number()
                            .map(|number| (number, ItemKind::Issue)),
                        crate::ui::repo_detail::RepoTab::PullRequests => detail
                            .selected_pr_number()
                            .map(|number| (number, ItemKind::PullRequest)),
                        crate::ui::repo_detail::RepoTab::Overview => None,
                    });
                if let (Some(repo), Some((number, kind))) = (self.selected_repo.clone(), selected) {
                    self.enter_item(repo, number, kind);
                }
            }
            _ => {}
        }
    }

    fn enter_repo(&mut self, name: String) {
        self.selected_repo = Some(name.clone());
        self.repo_detail = Some(RepoDetailView::new(name));
        self.screen = Screen::RepoDetail;
    }

    fn enter_item(&mut self, repo: String, number: u32, kind: ItemKind) {
        self.item_origin = self.screen;
        self.selected_repo = Some(repo.clone());
        self.item_detail = Some(ItemDetailView::new(repo, number, kind));
        self.screen = Screen::ItemDetail;
    }

    pub fn go_back(&mut self) {
        match self.screen {
            Screen::ItemDetail => {
                self.screen = self.item_origin;
                self.item_detail = None;
                if self.screen == Screen::Home {
                    self.selected_repo = None;
                }
            }
            Screen::RepoDetail => {
                self.screen = Screen::Home;
                self.repo_detail = None;
                self.selected_repo = None;
            }
            _ => {}
        }
    }

    pub fn on_open(&self) {
        match self.screen {
            Screen::Home if self.tab == Tab::Repos => {
                if let Some(repo) = self.repo_list.selected_repo() {
                    gh::open_repo(&repo.full_name);
                }
            }
            Screen::Home if self.tab == Tab::Lists => {
                if let Some(repo) = self.lists_view.selected_repo() {
                    gh::open_repo(&repo.full_name);
                }
            }
            Screen::Home if self.tab == Tab::Search => {
                if let Some(repo) = self.search.selected_repo() {
                    gh::open_repo(&repo.full_name);
                }
            }
            Screen::Home if self.tab == Tab::Notifications => {
                if let Some(notification) = self.notif_list.selected() {
                    if let Some(target) = notification.item_target() {
                        match target.kind {
                            ItemKind::Issue => gh::open_issue(&target.repo, target.number),
                            ItemKind::PullRequest => gh::open_pr(&target.repo, target.number),
                        }
                    } else {
                        gh::open_repo(&notification.repository.full_name);
                    }
                }
            }
            Screen::RepoDetail => {
                if let Some(ref detail) = self.repo_detail
                    && let Some(ref name) = self.selected_repo
                {
                    match detail.tab {
                        crate::ui::repo_detail::RepoTab::Issues => {
                            if let Some(number) = detail.selected_issue_number() {
                                gh::open_issue(name, number);
                            } else {
                                gh::open_repo(name);
                            }
                        }
                        crate::ui::repo_detail::RepoTab::PullRequests => {
                            if let Some(number) = detail.selected_pr_number() {
                                gh::open_pr(name, number);
                            } else {
                                gh::open_repo(name);
                            }
                        }
                        _ => gh::open_repo(name),
                    }
                }
            }
            Screen::ItemDetail => {
                if let Some(ref detail) = self.item_detail {
                    match detail.kind {
                        ItemKind::Issue => {
                            gh::open_issue(&detail.repo_name, detail.number);
                        }
                        ItemKind::PullRequest => {
                            gh::open_pr(&detail.repo_name, detail.number);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_tabs_cycle_without_changing_repository_source() {
        let mut app = App::new(None);
        app.repo_list.set_source_by_index(1);

        app.next_tab();
        assert_eq!(app.tab, Tab::Lists);
        app.next_tab();
        assert_eq!(app.tab, Tab::Search);
        app.next_tab();
        assert_eq!(app.tab, Tab::Notifications);
        app.next_tab();

        assert_eq!(app.tab, Tab::Repos);
        assert_eq!(app.repo_list.active_source_index(), 1);
    }

    fn app_with_themes(names: &[&str]) -> App {
        let mut app = App::new(None);
        // Reuse the current palette so previews don't change colors that
        // other tests read from the global theme.
        let palette = theme::current();
        app.themes = names
            .iter()
            .map(|name| (name.to_string(), palette.clone()))
            .collect();
        app.theme_index = 0;
        app
    }

    #[test]
    fn theme_filter_matches_every_word_in_any_order() {
        let mut app = app_with_themes(&[
            "catppuccin-mocha",
            "tokyo-night",
            "tokyo-night-moon",
            "tokyo-night-storm",
        ]);
        app.open_theme_picker();
        for c in "MOON night".chars() {
            app.theme_picker_type(c);
        }
        assert_eq!(app.theme_filtered, vec![2]);
        assert_eq!(app.theme_index, 2);

        for _ in 0.."MOON night".len() {
            app.theme_picker_backspace();
        }
        for c in "tokyo".chars() {
            app.theme_picker_type(c);
        }
        app.theme_picker_move_down();
        app.theme_picker_move_down();
        app.theme_picker_move_down(); // stops at the last match
        assert_eq!(app.theme_index, 3);

        app.theme_picker_type('z');
        assert!(app.theme_filtered.is_empty());
        assert_eq!(app.theme_index, 0, "no match previews the original theme");
    }

    #[test]
    fn theme_picker_opens_on_current_theme_and_cancel_restores_it() {
        let mut app = app_with_themes(&["one", "two", "three"]);
        app.theme_index = 1;
        app.open_theme_picker();
        assert_eq!(app.theme_selected, 1);

        app.theme_picker_move_down();
        assert_eq!(app.theme_index, 2);
        app.theme_picker_cancel();
        assert_eq!(app.theme_index, 1);
        assert!(!app.show_theme_picker);
    }
}
