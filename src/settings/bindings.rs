use super::{KeyAction, Page, search_input, section_label, segmented_label};
use super::{PAGE_WIDTH, SCROLL_SPACING, TEXT_SIZE};
use crate::config::{HomeAction, KeyStore, PlayerAction, SettingsAction};
use crate::utils::{Scroll, icons, scrollable, search, typo::*};
use crate::{
    Element, Widget, app,
    theme::{self, Theme},
};
use iced::{
    Length, Task,
    alignment::Vertical,
    widget::{self, button, center_x, column, container, row, space, void},
};
use widgets::{KeyPress, chip};

const SPACING: f32 = 10.0;
const BINDINGS_SPACING: f32 = 5.0;

#[derive(Debug, Clone)]
pub enum Message {
    ClearBinding(Page, KeyPress),
    Search(String),
    SearchClear,
    Scroll(scrollable::Scroll),
    NewKeyPress(KeyAction),
}

#[derive(Debug, Clone)]
struct Searches {
    general: search::Search,
    player: search::Search,
    settings: search::Search,
}

impl Searches {
    fn new(config: &KeyStore) -> Self {
        Self {
            general: Self::general(config),
            player: Self::player(config),
            settings: Self::settings(config),
        }
    }

    fn general(config: &KeyStore) -> search::Search {
        let entries = config.home_all().map(|(action, keys)| {
            let entry = match action.hint() {
                Some(hint) => search::Entry::new(action.label()).detail(hint),
                None => search::Entry::new(action.label()),
            };

            let keys = keys.into_iter().map(|key| key.label());

            entry.details(keys)
        });

        search::Search::new(entries)
    }

    fn player(config: &KeyStore) -> search::Search {
        let entries = config.player_all().map(|(action, keys)| {
            let entry = match action.hint() {
                Some(hint) => search::Entry::new(action.label()).detail(hint),
                None => search::Entry::new(action.label()),
            };

            let keys = keys.into_iter().map(|key| key.label());

            entry.details(keys)
        });

        search::Search::new(entries)
    }

    fn settings(config: &KeyStore) -> search::Search {
        let entries = config.settings_all().map(|(action, keys)| {
            let entry = search::Entry::new(action.label());

            let keys = keys.into_iter().map(|key| key.label());

            entry.details(keys)
        });

        search::Search::new(entries)
    }

    fn set_query(&mut self, query: &str) {
        let Self {
            general,
            player,
            settings,
        } = self;

        general.set_query(query);
        player.set_query(query);
        settings.set_query(query);
    }
}

#[derive(Debug)]
pub struct State {
    config: KeyStore,
    searches: Searches,
    search_id: widget::Id,
    scroll: Scroll,
}

impl State {
    pub fn new(config: KeyStore) -> Self {
        let searches = Searches::new(&config);
        Self {
            config,
            searches,
            search_id: widget::Id::unique(),
            scroll: Scroll::new(),
        }
    }

    pub fn update(&mut self, message: Message) -> Option<KeyAction> {
        match message {
            Message::Search(query) => {
                self.searches.set_query(&query);
                None
            }
            Message::SearchClear => {
                self.searches.set_query("");
                None
            }
            Message::Scroll(scroll) => {
                self.scroll.offset = scroll.destination().absolute_offset();
                None
            }
            Message::ClearBinding(page, keypress) => {
                match page {
                    Page::General => {
                        self.config.remove_home(keypress);
                    }
                    Page::Video => {
                        self.config.remove_player(keypress);
                    }
                    Page::Keybinds => {
                        self.config.remove_settings(keypress);
                    }
                }

                None
            }
            Message::NewKeyPress(action) => {
                //
                Some(action)
            }
        }
    }

    pub fn update_scroll(&self) -> Task<app::Message> {
        self.scroll.scroll_to()
    }

    pub fn clear_search(&mut self) {
        self.searches.set_query("");
    }

    pub fn focus_search(&self) -> Task<app::Message> {
        widget::operation::focus(self.search_id.clone())
    }

    fn home<'a>(&'a self, theme: &Theme) -> Element<'a, Message> {
        let hits = self.searches.general.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let bindings =
            self.config
                .home_all()
                .enumerate()
                .filter_map(|(idx, (action, bindings))| {
                    let hit = hits.iter().find(|hit| hit.index() == idx)?;

                    let content = row_keys(
                        action.label(),
                        (*action).into(),
                        Page::General,
                        action.hint(),
                        bindings,
                        hit,
                        theme,
                    );
                    Some(content)
                });

        let bindings = column(bindings).spacing(BINDINGS_SPACING);

        let title = section_label("GENERAL");
        let new = {
            let icon = icons::icon(icons::ADD).size(TEXT_SIZE);
            let label = sized_medium("New", TEXT_SIZE);

            row!(icon, label).spacing(8.0).align_y(Vertical::Center)
        };

        let new = button(new)
            .on_press(Message::NewKeyPress(KeyAction::General(None)))
            .style(theme::button::text_primary);

        let title = row!(title, space::horizontal(), new).align_y(Vertical::Center);

        let content = column!(title, bindings).spacing(SPACING);

        content.boxed()
    }

    fn player<'a>(&'a self, theme: &Theme) -> Element<'a, Message> {
        let hits = self.searches.player.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let bindings =
            self.config
                .player_all()
                .enumerate()
                .filter_map(|(idx, (action, bindings))| {
                    let hit = hits.iter().find(|hit| hit.index() == idx)?;

                    let content = row_keys(
                        action.label(),
                        (*action).into(),
                        Page::Video,
                        action.hint(),
                        bindings,
                        hit,
                        theme,
                    );
                    Some(content)
                });

        let bindings = column(bindings).spacing(BINDINGS_SPACING);

        let title = section_label("PLAYBACK");
        let new = {
            let icon = icons::icon(icons::ADD).size(TEXT_SIZE);
            let label = sized_medium("New", TEXT_SIZE);

            row!(icon, label).spacing(8.0).align_y(Vertical::Center)
        };

        let new = button(new)
            .on_press(Message::NewKeyPress(KeyAction::Video(None)))
            .style(theme::button::text_primary);

        let title = row!(title, space::horizontal(), new).align_y(Vertical::Center);

        let content = column!(title, bindings).spacing(SPACING);

        content.boxed()
    }

    fn settings<'a>(&'a self, theme: &Theme) -> Element<'a, Message> {
        let hits = self.searches.settings.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let bindings =
            self.config
                .settings_all()
                .enumerate()
                .filter_map(|(idx, (action, bindings))| {
                    let hit = hits.iter().find(|hit| hit.index() == idx)?;

                    let content = row_keys(
                        action.label(),
                        (*action).into(),
                        Page::Keybinds,
                        None,
                        bindings,
                        hit,
                        theme,
                    );
                    Some(content)
                });

        let bindings = column(bindings).spacing(BINDINGS_SPACING);

        let title = section_label("SETTINGS");

        let new = {
            let icon = icons::icon(icons::ADD).size(TEXT_SIZE);
            let label = sized_medium("New", TEXT_SIZE);

            row!(icon, label).spacing(8.0).align_y(Vertical::Center)
        };

        let new = button(new)
            .on_press(Message::NewKeyPress(KeyAction::Settings(None)))
            .style(theme::button::text_primary);

        let title = row!(title, space::horizontal(), new).align_y(Vertical::Center);

        let content = column!(title, bindings).spacing(SPACING);

        content.boxed()
    }

    pub fn view(&self, theme: &Theme) -> impl Widget<Message> {
        let home = self.home(theme);

        let player = self.player(theme);

        let settings = self.settings(theme);

        let content = column!(home, settings, player)
            .width(Length::Fill.max(PAGE_WIDTH))
            .spacing(48.0)
            .height(Length::Fill);

        let content = center_x(content);

        scrollable(content)
            .height(Length::Fill)
            .spacing(SCROLL_SPACING)
            .id(self.scroll.id.clone())
            .on_scroll(Message::Scroll)
    }

    pub fn top(&self) -> impl Widget<Message> {
        let header = h6("Key Bindings");

        let search = search_input(
            self.searches.general.query(),
            Message::Search,
            Message::SearchClear,
            self.search_id.clone(),
        );

        row!(header, space::horizontal(), search).align_y(Vertical::Center)
    }

    pub fn save(self) -> KeyStore {
        self.config
    }

    pub fn insert_home(&mut self, key: KeyPress, action: HomeAction) {
        self.config.insert_home(key, action);
    }

    pub fn insert_player(&mut self, key: KeyPress, action: PlayerAction) {
        self.config.insert_player(key, action);
    }

    pub fn insert_settings(&mut self, key: KeyPress, action: SettingsAction) {
        self.config.insert_settings(key, action);
    }

    pub fn get_home(&self, key: &KeyPress) -> Option<&HomeAction> {
        self.config.get_home(key)
    }

    pub fn get_player(&self, key: &KeyPress) -> Option<&PlayerAction> {
        self.config.get_player(key)
    }

    pub fn get_settings(&self, key: &KeyPress) -> Option<&SettingsAction> {
        self.config.get_settings(key)
    }
}

fn row_keys<'a>(
    label: &'a str,
    action: KeyAction,
    page: Page,
    hint: Option<&'a str>,
    bindings: &'a [KeyPress],
    hit: &search::Hit,
    theme: &Theme,
) -> impl Widget<Message> + 'a {
    let is_empty = bindings.is_empty();
    let default = sized_italic("Not set", H7).style(theme::text::bw).boxed();

    let hint = hint.map(|hint| (hint, hit.ranges(1)));

    let label = segmented_label(label, hit.ranges(0), hint, theme);

    let label = container(label).width(350);

    let bindings = bindings.into_iter().map(|key| {
        let content = mono(key.label()).size(TEXT_SIZE);
        let icon = button(icons::icon(icons::CANCEL).size(H8))
            .style(theme::button::text_primary_2)
            .padding(2)
            .on_press(Message::ClearBinding(page, key.clone()));

        let content = chip(content, icon).spacing(6).padding([4, 10]);

        content
    });

    let bindings = row(bindings).spacing(12).width(Length::Fill).wrap().boxed();

    let content = row!(label, if is_empty { default } else { bindings })
        .align_y(Vertical::Center)
        .width(Length::Fill);

    let new = {
        let icon = icons::icon(icons::ADD).size(TEXT_SIZE);
        let label = sized_medium("Add", TEXT_SIZE / RATIO);
        let new = row!(icon, label).spacing(2.0).align_y(Vertical::Center);

        button(new)
            .padding([2, 6])
            .on_press(Message::NewKeyPress(action))
            .style(theme::button::text_primary_out)
    };

    let content = chip(content, new)
        .spacing(4)
        .padding([8, 14])
        .style(|theme: &Theme, status| {
            let schema = theme.schema();
            let base = theme::chip::default(theme, status);
            let background = match status {
                chip::Status::Active => schema.background.strong.color,
                chip::Status::Hovered => schema.background.weak.color,
            };

            chip::Style {
                background: Some(background.into()),
                border: base.border.color(background),
                ..base
            }
        });

    content
}
