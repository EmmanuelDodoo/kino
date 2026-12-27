use super::{
    INPUT_PADDING, INPUT_WIDTH, LIST_PADDING, PAGE_WIDTH, SCROLL_SPACING, SECTION_SPACING, SPACING,
    TEXT_SIZE, search_input,
};
use super::{
    horizontal_rule, input_actions, pick_task, section, section_label, segmented, segmented_label,
    toggler,
};
use crate::config::{GeneralSettings, Layout};
use crate::utils::{Scroll, icons, picklist_handle, scrollable, search, trim_path, typo::*};
use crate::{
    Element, Widget, app,
    theme::{self, Theme},
};
use devutils::source::SourceSet;
use iced::{
    Length, Task,
    alignment::{Horizontal, Vertical},
    widget::{
        self, button, center_x, checkbox, column, container, pick_list, rich_text, row, space,
        span, table, text, text_input, void,
    },
};
use registry::db::Operation;
use registry::models::{Directory, DirectoryId, MediaType, humanize_datetime};
use std::path::Path;
use std::time::Duration;
use widgets::expandable;

#[derive(Debug, Clone, Copy)]
pub enum HomeMessage {
    IncrRecents,
    DecrRecents,
    IncrSearch,
    DecrSearch,
    ShowDirs(bool),
    ToggleShowDirs,
}

#[derive(Debug, Clone)]
pub enum AppearanceMessage {
    Layout(Layout),
    Theme(Theme),
}

#[derive(Debug, Clone)]
pub enum MediaMessage {
    ScanDiscoverer(bool),
    ToggleScanDiscover,
    RestoreDeleted(bool),
    ToggleRestore,
    ToggleDirShow(bool),
    Scan(DirectoryId, bool),
    ScanAll,
    ToggleDirectoryAdd(DirectoryId),
    ToggleDirKind(DirectoryId),
    DirSource(DirectoryId, SourceSet),
    AddFolder,
    IncrMovieDepth,
    DecrMovieDepth,
    PreferredSub(String),
    PreferredAudio(String),
    IncrRefresh,
    DecrRefresh,
    None,
}

#[derive(Debug, Clone)]
pub enum MetadataMessage {
    TMDBRating(bool),
    ToggleTMDBRating,
    Auth(String),
    IncrFetch,
    DecrFetch,
    Source(SourceSet),
}

#[derive(Debug, Clone)]
pub enum Message {
    Home(HomeMessage),
    Appearance(AppearanceMessage),
    Media(MediaMessage),
    Metadata(MetadataMessage),
    Scroll(scrollable::Scroll),
    Search(String),
    SearchClear,
    OpenLog,
    OpenConfig,
    None,
}

#[derive(Debug, Clone)]
struct Dir {
    dir: Directory,
    toggled: Option<bool>,
    operation: Operation,
    original_media: MediaType,
    original_source: SourceSet,
    scan: bool,
}

impl Dir {
    fn new(dir: Directory) -> Self {
        Self {
            toggled: None,
            operation: Operation::Insert,
            original_media: dir.media_type,
            original_source: SourceSet::from_str(&dir.source),
            scan: true,
            dir,
        }
    }

    pub fn fetched(dir: Directory) -> Self {
        Self {
            toggled: Some(false),
            operation: Operation::Update,
            original_media: dir.media_type,
            original_source: SourceSet::from_str(&dir.source),
            scan: false,
            dir,
        }
    }

    fn toggle_add(&mut self) {
        self.operation = match self.operation {
            Operation::Update => Operation::Delete,
            Operation::Insert => Operation::Delete,
            Operation::Delete if self.toggled.is_none() => Operation::Insert,
            Operation::Delete => Operation::Update,
        };
    }

    fn toggle_kind(&mut self) {
        self.dir.media_type = match self.dir.media_type {
            MediaType::Shows => MediaType::Movies,
            MediaType::Movies => MediaType::Shows,
        };

        if let Some(toggled) = self.toggled.as_mut() {
            self.scan = self.dir.media_type != self.original_media;
            *toggled = !*toggled;
        }
    }

    fn select_source(&mut self, source: SourceSet) {
        self.dir.source = source.to_str().to_owned();
        self.scan = self.dir.source != self.original_source.to_str();
    }

    fn save(self) -> Option<(Directory, Option<Operation>, bool, bool)> {
        let source_changed = self.dir.source != self.original_source.to_str();
        match self.toggled {
            // Pre-existing not being scanned or deleted or source changed
            Some(false)
                if matches!(self.operation, Operation::Update) && !self.scan && !source_changed =>
            {
                None
            }
            None if matches!(self.operation, Operation::Delete) => None,
            _ => {
                let operation = if self.original_media != self.dir.media_type
                    || source_changed
                    || matches!(self.operation, Operation::Insert)
                    || (self.toggled.is_some() && matches!(self.operation, Operation::Delete))
                {
                    Some(self.operation)
                } else {
                    None
                };

                Some((self.dir, operation, self.scan, source_changed))
            }
        }
    }
}

#[derive(Debug, Clone)]
struct Searches {
    media: search::Search,
    metadata: search::Search,
    home: search::Search,
    appearance: search::Search,
    troubleshooting: search::Search,
}

const FOLDERS_STR: &str = "Media folders";
const DEPTH_STR: &str = "Movie folder depth";
const DEPTH_STR_DESC: &str = "How many levels of subfolders to search inside a movies folder. 0 searches only the folder itself.";
const DISCOVER_STR: &str = "Read video details while scanning";
const DISCOVER_STR_DESC: &str =
    "Collects codec, resolution and track information up front. Scans take longer.";
const AUDIO_STR: &str = "Audio language for new files";
const AUDIO_STR_DESC: &str =
    "Picked when a file is first scanned. You can change a file's track any time in the player";
const SUBTITLE_STR: &str = "Subtitle language for new files";
const SUBTITLE_STR_DESC: &str =
    "Picked when a file is first scanned. You can change a file's track any time in the player";
const RESTORE_STR: &str = "Restore deleted media on scan";
const RESTORE_STR_DESC: &str =
    "Brings back items you deleted from the library if their files are still there";

const TOKEN_STR: &str = "TMDB access token";
const TOKEN_STR_DESC: &str = "Needed to fetch posters, overviews and ratings";
const SOURCE_STR: &str = "Metadata source";
const RATINGS_STR: &str = "Use TMDB ratings";
const RATINGS_STR_DESC: &str =
    "Fill in ratings from TMDB when you haven't rated something yourself";
const FETCH_STR: &str = "Fetch metadata every";
const FETCH_STR_DESC: &str =
    "How often Kino looks up TMDB data for new media. Applies after restart";

const LAYOUT_STR: &str = "Content Layout";
const THEME_STR: &str = "Theme";

const CONFIG_STR: &str = "Config Directory";
const LOG_STR: &str = "Log File";

const RECENT_STR: &str = "Recently watched items on Home";
const RESULTS_STR: &str = "Number of search results to show";
const SIDEBAR: &str = "Show media folders in the sidebar";

impl Searches {
    fn new() -> Self {
        Self {
            media: Self::media(),
            metadata: Self::metadata(),
            home: Self::home(),
            appearance: Self::appearance(),
            troubleshooting: Self::troubleshooting(),
        }
    }

    fn media() -> search::Search {
        let folders = search::Entry::new(FOLDERS_STR).detail("Library");

        let depth = search::Entry::new(DEPTH_STR)
            .detail(DEPTH_STR_DESC)
            .detail("Library");

        let discover = search::Entry::new(DISCOVER_STR)
            .detail(DISCOVER_STR_DESC)
            .detail("Library");

        let audio = search::Entry::new(AUDIO_STR)
            .detail(AUDIO_STR_DESC)
            .detail("Library");

        let sub = search::Entry::new(SUBTITLE_STR)
            .detail(SUBTITLE_STR_DESC)
            .detail("Library");

        let restore = search::Entry::new(RESTORE_STR)
            .detail(RESTORE_STR_DESC)
            .detail("Library");

        search::Search::new([folders, depth, discover, audio, sub, restore])
    }

    fn metadata() -> search::Search {
        let token = search::Entry::new(TOKEN_STR)
            .detail(TOKEN_STR_DESC)
            .detail("Metadata");

        let source = search::Entry::new(SOURCE_STR).detail("Metadata");

        let ratings = search::Entry::new(RATINGS_STR)
            .detail(RATINGS_STR_DESC)
            .detail("Metadata");

        let fetch = search::Entry::new(FETCH_STR)
            .detail(FETCH_STR_DESC)
            .detail("Metadata");
        search::Search::new([token, source, ratings, fetch])
    }

    fn troubleshooting() -> search::Search {
        let config = search::Entry::new(CONFIG_STR).detail("Troubleshooting");
        let log = search::Entry::new(LOG_STR).detail("Troubleshooting");

        search::Search::new([config, log])
    }

    fn home() -> search::Search {
        let recent = search::Entry::new(RECENT_STR);
        let results = search::Entry::new(RESULTS_STR);
        let sidebar = search::Entry::new(SIDEBAR);

        search::Search::new([recent, results, sidebar])
    }

    fn appearance() -> search::Search {
        let layout = search::Entry::new(LAYOUT_STR).detail("Appearance");
        let theme = search::Entry::new(THEME_STR).detail("Appearance");

        search::Search::new([layout, theme])
    }

    fn set_query(&mut self, query: &str) {
        let Self {
            media,
            metadata,
            home,
            appearance,
            troubleshooting,
        } = self;

        media.set_query(query);
        metadata.set_query(query);
        home.set_query(query);
        appearance.set_query(query);
        troubleshooting.set_query(query);
    }
}

#[derive(Debug, Clone)]
pub struct State {
    config: GeneralSettings,
    searches: Searches,
    search_id: widget::Id,
    scroll: Scroll,

    directories: Vec<Dir>,
    directories_shown: bool,
}

impl State {
    pub fn new(config: GeneralSettings) -> Self {
        Self {
            config,
            searches: Searches::new(),
            search_id: widget::Id::unique(),
            scroll: Scroll::new(),
            directories: Vec::default(),
            directories_shown: false,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<app::Message> {
        match message {
            Message::Scroll(scroll) => {
                self.scroll.offset = scroll.destination().absolute_offset();
                Task::none()
            }
            Message::Home(hsg) => {
                match hsg {
                    HomeMessage::IncrSearch => {
                        let value = self.config.search_limit.unwrap_or(0) + 1;
                        self.config.search_limit = Some(value);
                    }
                    HomeMessage::DecrSearch => {
                        let value = self.config.search_limit.unwrap_or(0) - 1;
                        self.config.search_limit = Some(value.max(-1));
                    }
                    HomeMessage::IncrRecents => {
                        let value = self.config.recents_limit.unwrap_or(0) + 1;
                        self.config.recents_limit = Some(value);
                    }
                    HomeMessage::DecrRecents => {
                        let value = self.config.recents_limit.unwrap_or(0) - 1;
                        self.config.recents_limit = Some(value.max(-1));
                    }
                    HomeMessage::ShowDirs(show) => {
                        self.config.show_dirs = show;
                    }
                    HomeMessage::ToggleShowDirs => {
                        self.config.show_dirs = !self.config.show_dirs;
                    }
                }

                Task::none()
            }
            Message::Appearance(asg) => {
                match asg {
                    AppearanceMessage::Theme(theme) => {
                        self.config.set_theme(theme);
                    }
                    AppearanceMessage::Layout(layout) => {
                        self.config.layout = layout;
                    }
                }

                Task::none()
            }
            Message::Media(msg) => {
                //
                match msg {
                    MediaMessage::None => Task::none(),
                    MediaMessage::AddFolder => pick_task(),
                    MediaMessage::IncrRefresh => {
                        self.config.refresh_interval = self
                            .config
                            .refresh_interval
                            .saturating_add(Duration::from_secs(1));
                        Task::none()
                    }
                    MediaMessage::DecrRefresh => {
                        self.config.refresh_interval = self
                            .config
                            .refresh_interval
                            .saturating_sub(Duration::from_secs(1));
                        Task::none()
                    }
                    MediaMessage::IncrMovieDepth => {
                        self.config.movie_depth = self.config.movie_depth.saturating_add(1);
                        Task::none()
                    }
                    MediaMessage::DecrMovieDepth => {
                        self.config.movie_depth = self.config.movie_depth.saturating_sub(1);
                        Task::none()
                    }
                    MediaMessage::ToggleDirShow(show) => {
                        self.directories_shown = show;
                        Task::none()
                    }
                    MediaMessage::ToggleDirectoryAdd(id) => {
                        if let Some(dir) = self.directories.iter_mut().find(|dir| dir.dir.id == id)
                        {
                            dir.toggle_add();
                        };

                        Task::none()
                    }
                    MediaMessage::ToggleDirKind(id) => {
                        if let Some(dir) = self.directories.iter_mut().find(|dir| dir.dir.id == id)
                        {
                            dir.toggle_kind();
                        }

                        Task::none()
                    }
                    MediaMessage::DirSource(id, source) => {
                        if let Some(dir) = self.directories.iter_mut().find(|dir| dir.dir.id == id)
                        {
                            dir.select_source(source);
                        }

                        Task::none()
                    }
                    MediaMessage::ToggleRestore => {
                        self.config.restore_deleted = !self.config.restore_deleted;
                        Task::none()
                    }
                    MediaMessage::ToggleScanDiscover => {
                        self.config.scan_discoverer = !self.config.scan_discoverer;
                        Task::none()
                    }
                    MediaMessage::Scan(id, scan) => {
                        if let Some(dir) = self.directories.iter_mut().find(|dir| dir.dir.id == id)
                        {
                            dir.scan = scan;
                        }

                        Task::none()
                    }
                    MediaMessage::ScanAll => {
                        for dir in self.directories.iter_mut() {
                            dir.scan = true;
                        }

                        self.directories_shown = true;
                        Task::none()
                    }
                    MediaMessage::ScanDiscoverer(enable) => {
                        self.config.scan_discoverer = enable;

                        Task::none()
                    }
                    MediaMessage::RestoreDeleted(enable) => {
                        self.config.restore_deleted = enable;

                        Task::none()
                    }
                    MediaMessage::PreferredSub(preferred) => {
                        self.config.preferred_subtitle_codec =
                            (!preferred.is_empty()).then_some(preferred);

                        Task::none()
                    }
                    MediaMessage::PreferredAudio(preferred) => {
                        self.config.preferred_audio_codec =
                            (!preferred.is_empty()).then_some(preferred);

                        Task::none()
                    }
                }
            }
            Message::Metadata(msg) => {
                //

                match msg {
                    MetadataMessage::Auth(auth) => {
                        self.config.auth_token = auth;
                        Task::none()
                    }
                    MetadataMessage::TMDBRating(enable) => {
                        self.config.tmdb_rating = enable;
                        Task::none()
                    }
                    MetadataMessage::ToggleTMDBRating => {
                        self.config.tmdb_rating = !self.config.tmdb_rating;
                        Task::none()
                    }
                    MetadataMessage::IncrFetch => {
                        self.config.fetching_interval = self
                            .config
                            .fetching_interval
                            .saturating_add(Duration::from_secs(1));
                        Task::none()
                    }
                    MetadataMessage::DecrFetch => {
                        self.config.fetching_interval = self
                            .config
                            .fetching_interval
                            .saturating_sub(Duration::from_secs(1));
                        Task::none()
                    }
                    MetadataMessage::Source(source) => {
                        self.config.default_source = source;
                        Task::none()
                    }
                }
            }
            Message::Search(query) => {
                self.searches.set_query(&query);
                Task::none()
            }
            Message::SearchClear => {
                self.searches.set_query("");
                Task::none()
            }
            Message::OpenLog => {
                let Some(path) = self.config.log_path() else {
                    return Task::none();
                };

                match open::that(path) {
                    Ok(_) => Task::none(),
                    Err(error) => Task::done(app::Message::error(error, true)),
                }
            }
            Message::OpenConfig => {
                let Some(path) = self.config.config_dir() else {
                    return Task::none();
                };

                match open::that(path) {
                    Ok(_) => Task::none(),
                    Err(error) => Task::done(app::Message::error(error, true)),
                }
            }
            Message::None => Task::none(),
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

    pub fn fetched_directories(&mut self, dirs: Vec<Directory>) {
        self.directories.extend(dirs.into_iter().map(Dir::fetched));
    }

    pub fn contains_dir(&self, path: &impl AsRef<Path>) -> bool {
        let path = path.as_ref();
        self.directories.iter().any(|dir| dir.dir.path == path)
    }

    pub fn push_dir(&mut self, path: String, kind: MediaType) {
        let dir = Directory::new(
            path,
            kind,
            true,
            self.config.default_source.to_str().to_owned(),
        );
        let dir = Dir::new(dir);

        self.directories.push(dir);
        self.directories_shown = true;
    }

    pub fn save(
        self,
    ) -> (
        GeneralSettings,
        impl Iterator<Item = (Directory, Option<Operation>, bool, bool)>,
    ) {
        (
            self.config,
            self.directories.into_iter().filter_map(|dir| dir.save()),
        )
    }

    fn draw_content(&self) -> Element<'_, Message> {
        let GeneralSettings {
            layout,
            refresh_interval: _todo,
            recents_limit,
            search_limit,
            theme,
            themes,
            scan_discoverer,
            auth_token,
            movie_depth,
            fetching_interval,
            restore_deleted,
            tmdb_rating,
            preferred_subtitle_codec,
            preferred_audio_codec,
            default_source,
            show_dirs,
            config_dir: _unused,
        } = &self.config;

        let content = [
            self.draw_media(
                &self.directories,
                self.directories_shown,
                *scan_discoverer,
                *restore_deleted,
                *movie_depth,
                preferred_subtitle_codec,
                preferred_audio_codec,
            )
            .map(Message::Media)
            .boxed(),
            self.draw_metadata(
                auth_token.as_str(),
                *default_source,
                fetching_interval,
                *tmdb_rating,
            )
            .map(Message::Metadata)
            .boxed(),
            self.draw_general(recents_limit, search_limit, *show_dirs)
                .map(Message::Home)
                .boxed(),
            self.draw_appearance(layout, theme, themes)
                .map(Message::Appearance)
                .boxed(),
            self.draw_troubleshooting().boxed(),
        ];

        let content = column(content)
            .width(Length::Fill.max(PAGE_WIDTH))
            .spacing(36.0)
            .height(Length::Fill);

        content.boxed()
    }

    fn draw_media<'a>(
        &'a self,
        directories: &'a [Dir],
        directories_shown: bool,
        // refresh_interval: &Duration,
        scan_discoverer: bool,
        restore_deleted: bool,
        movie_depth: u8,
        preferred_sub: &'a Option<String>,
        preferred_audio: &'a Option<String>,
    ) -> Element<'a, MediaMessage> {
        let hits = self.searches.media.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        // let _refresh_interval = {
        //     let label = label(
        //         "Check for changes",
        //         "How often Kino rescans your folders for new or removed files",
        //     );
        //
        //     let interval = refresh_interval.as_secs();
        //
        //     let input = input_actions(
        //         format!("{interval}s"),
        //         MediaMessage::IncrRefresh,
        //         MediaMessage::DecrRefresh,
        //     );
        //
        //     row!(label, space::horizontal(), input).align_y(Vertical::Center)
        // };

        let theme = self.theme_ref();

        let content = hits
            .into_iter()
            .filter_map(|hit| match hit.index() {
                0 => {
                    let top = {
                        let label = segmented_label(FOLDERS_STR, hit.ranges(0), None, theme);

                        let size = TEXT_SIZE / RATIO;

                        let add = button(
                            row!(
                                icons::icon(icons::FOLDER_ADD).size(size * RATIO),
                                sized_medium("Add Folder", size)
                            )
                            .spacing(4.0)
                            .align_y(Vertical::Center),
                        )
                        .padding([5, 12])
                        .style(theme::button::text_primary_out)
                        .on_press(MediaMessage::AddFolder);

                        let scan = button(
                            row!(
                                icons::icon(icons::REFRESH).size(size * RATIO),
                                sized_medium("Scan All", size)
                            )
                            .spacing(4.0)
                            .align_y(Vertical::Center),
                        )
                        .padding([5, 12])
                        .style(theme::button::text_primary_out)
                        .on_press(MediaMessage::ScanAll);

                        let icon = if directories_shown {
                            icons::CHEV_DOWN
                        } else {
                            icons::CHEV_LEFT
                        };
                        let icon = icons::icon(icon).size(TEXT_SIZE);

                        let right = row!(add, scan).spacing(6.0).align_y(Vertical::Center);

                        let label = row!(icon, label).spacing(6.0).align_y(Vertical::Center);

                        row!(label, space::horizontal(), right).align_y(Vertical::Center)
                    };

                    let dirs = {
                        let size = TEXT_SIZE;
                        let header_size = size / RATIO;

                        let kind =
                            table::column(table_header("Media").size(header_size), |dir: &Dir| {
                                let tag = regular(dir.dir.media_type.to_string())
                                    .size(size / (RATIO * RATIO));

                                button(tag)
                                    .padding([2, 5])
                                    .style(|theme, status| {
                                        let default = theme::button::text_primary(theme, status);
                                        let border =
                                            default.border.color(default.text_color).width(0.75);

                                        button::Style { border, ..default }
                                    })
                                    .on_press(MediaMessage::ToggleDirKind(dir.dir.id))
                            })
                            .align_y(Vertical::Center);

                        let source =
                            table::column(table_header("Source").size(header_size), |dir: &Dir| {
                                let handle = picklist_handle(size);
                                let source = SourceSet::from_str(&dir.dir.source);
                                let id = dir.dir.id;

                                pick_list(Some(source), SourceSet::VARIANTS, |source| {
                                    source.to_str().to_owned()
                                })
                                .font(regular_font())
                                .on_select(move |source| MediaMessage::DirSource(id, source))
                                .handle(handle)
                                .padding(LIST_PADDING)
                                .text_size(TEXT_SIZE)
                                .style(theme::pick_list::default)
                            })
                            .align_y(Vertical::Center);

                        let path =
                            table::column(table_header("Path").size(header_size), |dir: &Dir| {
                                let path = trim_path(Path::new(&dir.dir.path), 4);

                                let path = span(path)
                                    .strikethrough(matches!(dir.operation, Operation::Delete))
                                    .font(mono_font())
                                    .size(size / RATIO);

                                container(
                                    rich_text([path]).on_link_click(|_: ()| MediaMessage::None),
                                )
                                .clip(true)
                            })
                            .width(Length::Fill)
                            .align_y(Vertical::Center);

                        let last = table::column(
                            table_header("Last scanned").size(header_size),
                            |dir: &Dir| {
                                let last = if dir.toggled.is_some() {
                                    humanize_datetime(dir.dir.last_scan, chrono::Local::now())
                                } else {
                                    "--:--".to_owned()
                                };

                                sized_italic(last, size / RATIO)
                            },
                        )
                        .align_x(Horizontal::Center)
                        .align_y(Vertical::Center);

                        let scan =
                            table::column(table_header("Scan").size(header_size), |dir: &Dir| {
                                checkbox(dir.scan)
                                    .on_toggle(|scan| MediaMessage::Scan(dir.dir.id, scan))
                            })
                            .align_x(Horizontal::Center)
                            .align_y(Vertical::Center);

                        let add = table::column(
                            table_header("Add/Remove").size(header_size),
                            |dir: &Dir| {
                                let deleted = matches!(dir.operation, Operation::Delete);
                                let icon = if deleted { icons::ADD } else { icons::DELETE };

                                let icon = icons::icon(icon).size(size);

                                button(icon)
                                    .padding([6, 6])
                                    .on_press(MediaMessage::ToggleDirectoryAdd(dir.dir.id))
                                    .style(move |theme, status| {
                                        if deleted {
                                            theme::button::text_primary(theme, status)
                                        } else {
                                            theme::button::text_danger(theme, status)
                                        }
                                    })
                            },
                        )
                        .align_x(Horizontal::Center)
                        .align_y(Vertical::Center);

                        table([kind, scan, source, path, last, add], directories)
                    };

                    let content = expandable(top, dirs)
                        .expanded(directories_shown)
                        .on_expand(MediaMessage::ToggleDirShow)
                        .spacing(6.0)
                        .boxed();

                    Some(content)
                }
                1 => {
                    let label = segmented_label(
                        DEPTH_STR,
                        hit.ranges(0),
                        Some((DEPTH_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let depth = movie_depth;

                    let input = input_actions(
                        depth,
                        MediaMessage::DecrMovieDepth,
                        MediaMessage::IncrMovieDepth,
                    );

                    let content = row!(label, space::horizontal(), input)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                2 => {
                    let label = segmented_label(
                        DISCOVER_STR,
                        hit.ranges(0),
                        Some((DISCOVER_STR_DESC, hit.ranges(1))),
                        theme,
                    );
                    let label = button(label)
                        .padding(0)
                        .on_press(MediaMessage::ToggleScanDiscover)
                        .style(theme::button::text);

                    let toggle = toggler(scan_discoverer).on_toggle(MediaMessage::ScanDiscoverer);

                    let content = row!(label, space::horizontal(), toggle)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                3 => {
                    let label = segmented_label(
                        AUDIO_STR,
                        hit.ranges(0),
                        Some((AUDIO_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let preferred = preferred_audio.as_deref().unwrap_or_default();
                    let input = text_input("eg: en, fr, de", preferred)
                        .width(INPUT_WIDTH)
                        .size(TEXT_SIZE)
                        .font(regular_font())
                        .padding(INPUT_PADDING)
                        .on_input(MediaMessage::PreferredAudio)
                        .align_x(Horizontal::Right);

                    let content = row!(label, space::horizontal(), input)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                4 => {
                    let label = segmented_label(
                        SUBTITLE_STR,
                        hit.ranges(0),
                        Some((SUBTITLE_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let preferred = preferred_sub.as_deref().unwrap_or_default();
                    let input = text_input("eg: en, fr, de", preferred)
                        .width(INPUT_WIDTH)
                        .size(TEXT_SIZE)
                        .font(regular_font())
                        .padding(INPUT_PADDING)
                        .on_input(MediaMessage::PreferredSub)
                        .align_x(Horizontal::Right);

                    let content = row!(label, space::horizontal(), input)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                5 => {
                    let label = segmented_label(
                        RESTORE_STR,
                        hit.ranges(0),
                        Some((RESTORE_STR_DESC, hit.ranges(1))),
                        theme,
                    );
                    let label = button(label)
                        .padding(0)
                        .on_press(MediaMessage::ToggleRestore)
                        .style(theme::button::text);

                    let toggle = toggler(restore_deleted).on_toggle(MediaMessage::RestoreDeleted);

                    let content = row!(label, space::horizontal(), toggle)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                _ => None,
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column(content).spacing(SECTION_SPACING);

        section("Library", content)
    }

    fn draw_metadata<'a>(
        &'a self,
        auth_token: &'a str,
        default_source: SourceSet,
        fetching_interval: &'a Duration,
        tmdb_rating: bool,
    ) -> Element<'a, MetadataMessage> {
        let hits = self.searches.metadata.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let theme = self.theme_ref();

        let content = hits
            .into_iter()
            .filter_map(|hit| match hit.index() {
                0 => {
                    let label = segmented_label(
                        TOKEN_STR,
                        hit.ranges(0),
                        Some((TOKEN_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let input = text_input("Token", auth_token)
                        .font(mono_font())
                        .size(TEXT_SIZE)
                        .padding(INPUT_PADDING)
                        .on_input(MetadataMessage::Auth);

                    let content = row!(label, space::horizontal(), input)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                1 => {
                    let label = segmented_label(SOURCE_STR, hit.ranges(0), None, theme);

                    let handle = picklist_handle(TEXT_SIZE);

                    let sources = pick_list(Some(default_source), SourceSet::VARIANTS, |source| {
                        source.to_str().to_owned()
                    })
                    .font(regular_font())
                    .on_select(MetadataMessage::Source)
                    .handle(handle.clone())
                    .padding(LIST_PADDING)
                    .text_size(TEXT_SIZE)
                    .style(theme::pick_list::default);

                    let content = row!(label, space::horizontal(), sources)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                2 => {
                    let label = segmented_label(
                        RATINGS_STR,
                        hit.ranges(0),
                        Some((RATINGS_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let label = button(label)
                        .padding(0)
                        .on_press(MetadataMessage::ToggleTMDBRating)
                        .style(theme::button::text);

                    let toggle = toggler(tmdb_rating).on_toggle(MetadataMessage::TMDBRating);

                    let content = row!(label, space::horizontal(), toggle)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                3 => {
                    let label = segmented_label(
                        FETCH_STR,
                        hit.ranges(0),
                        Some((FETCH_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let input = input_actions(
                        format!("{}s", fetching_interval.as_secs()),
                        MetadataMessage::DecrFetch,
                        MetadataMessage::IncrFetch,
                    );

                    let content = row!(label, space::horizontal(), input)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                _ => None,
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column(content).spacing(SECTION_SPACING);

        section("Metadata", content)
    }

    fn draw_appearance<'a>(
        &'a self,
        layout: &'a Layout,
        theme: &'a Theme,
        themes: &'a [Theme],
    ) -> Element<'a, AppearanceMessage> {
        let hits = self.searches.appearance.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let content = hits
            .into_iter()
            .filter_map(|hit| match hit.index() {
                0 => {
                    let label = segmented_label(LAYOUT_STR, hit.ranges(0), None, theme);

                    let layouts = Layout::VARIANTS
                        .into_iter()
                        .map(|l| (l.to_string(), AppearanceMessage::Layout(*l), l == layout));

                    let layouts = segmented(layouts);

                    let content = row!(label, space::horizontal(), layouts)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                1 => {
                    let label = segmented_label(THEME_STR, hit.ranges(0), None, theme);

                    let handle = picklist_handle(TEXT_SIZE);

                    let theme = pick_list(Some(theme), themes, ToString::to_string)
                        .font(regular_font())
                        .on_select(AppearanceMessage::Theme)
                        .handle(handle.clone())
                        .padding(LIST_PADDING)
                        .text_size(TEXT_SIZE)
                        .style(theme::pick_list::default);

                    let content = row!(label, space::horizontal(), theme)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                _ => None,
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column(content).spacing(SECTION_SPACING);

        section("Appearance", content)
    }

    fn draw_troubleshooting(&self) -> Element<'_, Message> {
        let hits = self.searches.troubleshooting.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let size = TEXT_SIZE;
        let padding = [5, 12];
        let theme = self.theme_ref();

        let content = hits.into_iter().filter_map(|hit| match hit.index() {
            0 => {
                let label = segmented_label(CONFIG_STR, hit.ranges(0), None, theme);
                let icon = icons::icon(icons::EXTERNAL).size(size / RATIO);

                let label = row!(label, icon).spacing(4).align_y(Vertical::Center);

                let content = button(label)
                    .padding(padding)
                    .on_press(Message::OpenConfig)
                    .style(theme::button::text_primary_out)
                    .boxed();

                Some(content)
            }
            1 => {
                let label = segmented_label(LOG_STR, hit.ranges(0), None, theme);
                let icon = icons::icon(icons::EXTERNAL).size(size / RATIO);

                let label = row!(label, icon).spacing(4).align_y(Vertical::Center);

                let content = button(label)
                    .padding(padding)
                    .on_press(Message::OpenLog)
                    .style(theme::button::text_primary_out)
                    .boxed();

                Some(content)
            }
            _ => None,
        });

        let content = row(content).spacing(17).align_y(Vertical::Center);

        column!(section_label("Troubleshooting"), content)
            .spacing(SPACING)
            .boxed()
    }

    fn draw_general<'a>(
        &'a self,
        recents_limit: &'a Option<i32>,
        search_limit: &'a Option<i32>,
        show_dirs: bool,
    ) -> Element<'a, HomeMessage> {
        let hits = self.searches.home.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let theme = self.theme_ref();
        let content = hits
            .into_iter()
            .filter_map(|hit| match hit.index() {
                0 => {
                    let label = segmented_label(RECENT_STR, hit.ranges(0), None, theme);

                    let recents = recents_limit
                        .map(|limit| limit.to_string())
                        .unwrap_or_default();

                    let input =
                        input_actions(recents, HomeMessage::DecrRecents, HomeMessage::IncrRecents);

                    let content = row!(label, space::horizontal(), input)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                1 => {
                    let label = segmented_label(RESULTS_STR, hit.ranges(0), None, theme);

                    let searches = search_limit
                        .map(|limit| limit.to_string())
                        .unwrap_or_default();

                    let input =
                        input_actions(searches, HomeMessage::DecrSearch, HomeMessage::IncrSearch);

                    let content = row!(label, space::horizontal(), input)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                2 => {
                    let label = segmented_label(SIDEBAR, hit.ranges(0), None, theme);

                    let label = button(label)
                        .padding(0)
                        .on_press(HomeMessage::ToggleShowDirs)
                        .style(theme::button::text);

                    let toggle = toggler(show_dirs).on_toggle(HomeMessage::ShowDirs);

                    let content = row!(label, space::horizontal(), toggle)
                        .align_y(Vertical::Center)
                        .boxed();

                    Some(content)
                }
                _ => None,
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column(content).spacing(SECTION_SPACING);

        section("Home & Search", content)
    }

    pub fn view(&self) -> impl Widget<Message> {
        let content = self.draw_content();

        let content = center_x(content);

        scrollable(content)
            .height(Length::Fill)
            .spacing(SCROLL_SPACING)
            .id(self.scroll.id.clone())
            .on_scroll(Message::Scroll)
    }

    pub fn theme_ref(&self) -> &Theme {
        &self.config.theme_ref()
    }

    pub fn top(&self) -> impl Widget<Message> {
        let header = h6("General");

        let search = search_input(
            self.searches.media.query(),
            Message::Search,
            Message::SearchClear,
            self.search_id.clone(),
        );

        row!(header, space::horizontal(), search).align_y(Vertical::Center)
    }
}

fn table_header<'a>(label: &'a str) -> text::Text<'a, Theme> {
    sized_medium(label, TEXT_SIZE / RATIO)
}
