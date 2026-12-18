use crate::app::Message;
use crate::config::{
    Config, GeneralSettings, HomeAction, Layout, PlayerAction, SettingsAction, SubtitleDescription,
    VideoFilters, VideoSettings,
};
use crate::db::Operation;
use crate::theme;
use crate::utils::{
    self, FontState, Optional, Scroll, dialog_actions, empty, icons, modal_container,
    path_container, picklist_handle, scroll_to, scrollable, trim_path, typo::*,
};
use crate::{Theme, Widget};
use devutils::source::SourceSet;
use iced::{
    Color, Length, Task,
    alignment::{Horizontal, Vertical},
    font::Family,
    widget::{
        button, center_x, checkbox, column, container, pick_list, rich_text, row, rule, slider,
        space, span, table, text, text_input,
    },
};
use registry::models::{Directory, DirectoryId, MediaType, humanize_datetime};
use std::path::{Path, PathBuf};
use std::time::Duration;
use widgets::{
    bipolar_slider, chip, expandable, font_selection,
    keyboard::{KeyPress, key_area},
};

use crate::Element;

const PADDING: [f32; 2] = [20.0, 24.0];
const TEXT_SIZE: f32 = P;
const INPUT_WIDTH: f32 = 56.0;
const SPACING: f32 = 6.0;
const INPUT_PADDING: [f32; 2] = [3.5, 5.0];
const LIST_PADDING: [f32; 2] = [5.0, 10.0];
const SECTION_SPACING: f32 = 16.0;
const SLIDER_WIDTH: f32 = 200.0;
const SLIDER_SPACING: f32 = 12.0;
const PAGE_WIDTH: f32 = 1000.0;

#[derive(Debug, Clone, Copy)]
pub enum KeyAction {
    General(Option<HomeAction>),
    Video(Option<PlayerAction>),
    Settings(Option<SettingsAction>),
}

impl KeyAction {
    fn none(&self) -> Self {
        match self {
            Self::Video(_) => Self::Video(None),
            Self::General(_) => Self::General(None),
            Self::Settings(_) => Self::Settings(None),
        }
    }

    fn is_some(&self) -> bool {
        matches!(
            self,
            Self::Video(Some(_)) | Self::Settings(Some(_)) | Self::General(Some(_))
        )
    }

    fn label(&self) -> Option<String> {
        match self {
            Self::Video(action) => action.map(|action| action.label().to_owned()),
            Self::General(action) => action.map(|action| action.label().to_owned()),
            Self::Settings(action) => action.map(|action| action.label().to_owned()),
        }
    }
}

impl From<HomeAction> for KeyAction {
    fn from(value: HomeAction) -> Self {
        Self::General(Some(value))
    }
}

impl From<PlayerAction> for KeyAction {
    fn from(value: PlayerAction) -> Self {
        Self::Video(Some(value))
    }
}

impl From<SettingsAction> for KeyAction {
    fn from(value: SettingsAction) -> Self {
        Self::Settings(Some(value))
    }
}

#[derive(Debug, Clone)]
struct ScrollState {
    general: Scroll,
    video: Scroll,
    keybinds: Scroll,
}

impl ScrollState {
    fn new() -> Self {
        Self {
            general: Scroll::new(),
            video: Scroll::new(),
            keybinds: Scroll::new(),
        }
    }
}

#[derive(Debug, Clone)]
enum Modal {
    FolderSelection {
        path: PathBuf,
        kind: MediaType,
    },
    CaptureKey {
        action: KeyAction,
        key: Option<KeyPress>,
        conflict: KeyAction,
    },
}

#[derive(Debug, Clone)]
struct ModalState {
    modal: Option<Modal>,
    open: bool,
}

impl ModalState {
    fn none() -> Self {
        Self {
            modal: None,
            open: false,
        }
    }

    fn open(&mut self, modal: Modal) {
        self.modal = Some(modal);
        self.open = true;
    }

    fn close(&mut self) -> Task<Message> {
        if self.modal.is_none() {
            Task::done(Message::Back)
        } else {
            self.open = false;
            Task::none()
        }
    }

    fn take(&mut self) -> Option<Modal> {
        self.open = false;
        self.modal.take()
    }

    fn as_ref(&self) -> Option<&Modal> {
        self.modal.as_ref()
    }

    fn as_mut(&mut self) -> Option<&mut Modal> {
        self.modal.as_mut()
    }

    fn view(&self) -> Option<(&Modal, bool)> {
        self.as_ref().map(|modal| (modal, self.open))
    }

    fn capturing_key(&self) -> bool {
        matches!(self.modal, Some(Modal::CaptureKey { .. }))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub enum Page {
    #[default]
    General,
    Video,
    Keybinds,
}

#[derive(Debug, Clone, Copy)]
pub enum FolderSelectionMessage {
    Cancel,
    Reselect,
    Kind(MediaType),
    Submit,
}

#[derive(Debug, Clone)]
pub enum VideoFilterMessage {
    Gamma(f64),
    Brightness(f64),
    Contrast(f64),
    Hue(f64),
    Saturation(f64),
}

#[derive(Debug, Clone)]
pub enum GeneralMessage {
    Refresh(String),
    Recents(String),
    IncrRecents,
    DecrRecents,
    Search(String),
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
    MovieDepth(String),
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
    Fetch(String),
    IncrFetch,
    DecrFetch,
    Source(SourceSet),
}

#[derive(Debug, Clone)]
pub enum PlaybackMessage {
    AutoNext(bool),
    ToggleAutoNext,
    Volume(f64),
    Speed(f64),
}

#[derive(Debug, Clone, Copy)]
pub enum StepMessage {
    Volume(f64),
    Speed(f64),
    Seek(f64),
    SeekShift(f64),
}

#[derive(Debug, Clone, Copy)]
pub enum WatchMessage {
    IncrCompl,
    DecrCompl,
    IncrTime,
    DecrTime,
}

#[derive(Debug, Clone)]
pub enum SeekingMessage {
    ThumbnailInterval(u32),
    IncrSpan,
    DecrSpan,
}

#[derive(Debug, Clone)]
pub enum SubtitleMessage {
    Dummy(String),
    Subtitles(bool),
    ToggleSubtitles,
    SubSizeIncr,
    SubSizeDecr,
    SubSize(String),
    SubColor(String),
    SubBackground(String),
    SubBackgroundAlpha(f32),
    Font(Family),
}

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    Goto(Page),
    Scroll(scrollable::Scroll),
    OpenLog,
    OpenConfig,
    General(GeneralMessage),
    Appearance(AppearanceMessage),
    Media(MediaMessage),
    Metadata(MetadataMessage),
    Playback(PlaybackMessage),
    Steps(StepMessage),
    Watch(WatchMessage),
    Seeking(SeekingMessage),
    VideoFilters(VideoFilterMessage),
    Subtitles(SubtitleMessage),
    Save,
    Cancel,
    FolderSelected(Option<PathBuf>),
    FolderSelection(FolderSelectionMessage),
    ClearAllBindings(KeyAction),
    ClearBinding(Page, KeyPress),
    NewKeyPress(KeyAction),
    KeyAction(KeyAction),
    SaveKeyBinding,
    ModalToggled(bool),
    CaptureKey(KeyPress),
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

    fn fetched(dir: Directory) -> Self {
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

#[derive(Debug)]
pub struct Settings {
    pub config: Config,
    subtitle_state: FontState,

    page: Page,
    modal: ModalState,

    scroll_state: ScrollState,

    text_color: String,
    background_color: String,

    directories: Vec<Dir>,
    directories_shown: bool,

    subtitle_dummy: String,
}

impl Settings {
    pub fn boot(config: Config, fonts: Vec<Family>) -> (Self, Task<Message>) {
        let mut new = Self::new(config, fonts);
        let scroll = new.update_scroll();
        let dirs = Task::done(Message::FetchDirectories);

        let tasks = Task::batch([scroll, dirs]);

        (new, tasks)
    }

    fn new(config: Config, fonts: Vec<Family>) -> Self {
        let text_color = config.video.subtitles.color.to_string();
        let background_color = config.video.subtitles.background_color.to_string();

        let subtitle_state = FontState::new(fonts, &config.video.subtitles.font);

        Self {
            config,
            subtitle_state,
            page: Page::default(),
            modal: ModalState::none(),
            scroll_state: ScrollState::new(),
            directories: Vec::default(),
            text_color,
            background_color,
            directories_shown: false,
            subtitle_dummy: "An example subtitle".to_owned(),
        }
    }

    pub fn update(&mut self, message: SettingsMessage) -> Task<Message> {
        match message {
            SettingsMessage::None => Task::none(),
            SettingsMessage::Goto(page) => self.goto(page),
            SettingsMessage::Scroll(scroll) => {
                let offset = scroll.destination().absolute_offset();
                match self.page {
                    Page::General => self.scroll_state.general.offset = offset,
                    Page::Video => self.scroll_state.video.offset = offset,
                    Page::Keybinds => self.scroll_state.keybinds.offset = offset,
                }

                Task::none()
            }
            SettingsMessage::ModalToggled(opened) => {
                if opened {
                    self.update_scroll()
                } else {
                    self.close_modal()
                }
            }
            SettingsMessage::Cancel => self.cancel(),
            SettingsMessage::Save => Task::done(Message::SaveSettings),
            SettingsMessage::General(gsg) => match gsg {
                GeneralMessage::Refresh(interval) => {
                    let interval = interval.trim();
                    if interval.is_empty() {
                        self.config.general.refresh_interval = Duration::ZERO;
                        return Task::none();
                    }

                    let Ok(interval) = interval.parse::<u64>() else {
                        let msg = Message::error(format!("Invalid input: {interval}"), true);
                        return Task::done(msg);
                    };

                    self.config.general.refresh_interval = Duration::from_secs(interval);

                    Task::none()
                }
                GeneralMessage::Search(searches) => {
                    let search = searches.trim();
                    if search.is_empty() {
                        self.config.general.search_limit = None;
                        return Task::none();
                    }

                    let Ok(searches) = searches.parse::<i32>().map(|value| value.max(0)) else {
                        let msg = Message::error(format!("Invalid input: {searches}"), true);
                        return Task::done(msg);
                    };

                    self.config.general.search_limit = Some(searches);

                    Task::none()
                }
                GeneralMessage::IncrSearch => {
                    let value = self.config.general.search_limit.unwrap_or(0) + 1;
                    self.config.general.search_limit = Some(value);
                    Task::none()
                }
                GeneralMessage::DecrSearch => {
                    let value = self.config.general.search_limit.unwrap_or(0) - 1;
                    self.config.general.search_limit = Some(value.max(-1));
                    Task::none()
                }
                GeneralMessage::Recents(recents) => {
                    let recents = recents.trim();
                    if recents.is_empty() {
                        self.config.general.recents_limit = None;
                        return Task::none();
                    }

                    let Ok(recents) = recents.parse::<i32>().map(|value| value.max(0)) else {
                        let msg = Message::error(format!("Invalid input: {recents}"), true);
                        return Task::done(msg);
                    };

                    self.config.general.recents_limit = Some(recents);

                    Task::none()
                }
                GeneralMessage::IncrRecents => {
                    let value = self.config.general.recents_limit.unwrap_or(0) + 1;
                    self.config.general.recents_limit = Some(value);
                    Task::none()
                }
                GeneralMessage::DecrRecents => {
                    let value = self.config.general.recents_limit.unwrap_or(0) - 1;
                    self.config.general.recents_limit = Some(value.max(-1));
                    Task::none()
                }
                GeneralMessage::ShowDirs(show) => {
                    self.config.general.show_dirs = show;
                    Task::none()
                }
                GeneralMessage::ToggleShowDirs => {
                    self.config.general.show_dirs = !self.config.general.show_dirs;
                    Task::none()
                }
            },
            SettingsMessage::Appearance(asg) => match asg {
                AppearanceMessage::Theme(theme) => {
                    self.config.general.set_theme(theme);
                    Task::none()
                }
                AppearanceMessage::Layout(layout) => {
                    self.config.general.layout = layout;

                    Task::none()
                }
            },
            SettingsMessage::Media(msg) => match msg {
                MediaMessage::None => Task::none(),
                MediaMessage::AddFolder => pick_task(),
                MediaMessage::IncrRefresh => {
                    self.config.general.refresh_interval = self
                        .config
                        .general
                        .refresh_interval
                        .saturating_add(Duration::from_secs(1));
                    Task::none()
                }
                MediaMessage::DecrRefresh => {
                    self.config.general.refresh_interval = self
                        .config
                        .general
                        .refresh_interval
                        .saturating_sub(Duration::from_secs(1));
                    Task::none()
                }
                MediaMessage::MovieDepth(depth) => {
                    let depth = depth.trim();
                    if depth.is_empty() {
                        self.config.general.movie_depth = 0;
                        return Task::none();
                    }

                    let Ok(depth) = depth.parse::<u8>() else {
                        let msg = Message::error(format!("Invalid input: {depth}"), true);
                        return Task::done(msg);
                    };

                    self.config.general.movie_depth = depth;
                    Task::none()
                }
                MediaMessage::IncrMovieDepth => {
                    self.config.general.movie_depth =
                        self.config.general.movie_depth.saturating_add(1);
                    Task::none()
                }
                MediaMessage::DecrMovieDepth => {
                    self.config.general.movie_depth =
                        self.config.general.movie_depth.saturating_sub(1);
                    Task::none()
                }
                MediaMessage::ToggleDirShow(show) => {
                    self.directories_shown = show;
                    Task::none()
                }
                MediaMessage::ToggleDirectoryAdd(id) => {
                    if let Some(dir) = self.directories.iter_mut().find(|dir| dir.dir.id == id) {
                        dir.toggle_add();
                    };

                    Task::none()
                }
                MediaMessage::ToggleDirKind(id) => {
                    if let Some(dir) = self.directories.iter_mut().find(|dir| dir.dir.id == id) {
                        dir.toggle_kind();
                    }

                    Task::none()
                }
                MediaMessage::DirSource(id, source) => {
                    if let Some(dir) = self.directories.iter_mut().find(|dir| dir.dir.id == id) {
                        dir.select_source(source);
                    }

                    Task::none()
                }
                MediaMessage::ToggleRestore => {
                    self.config.general.restore_deleted = !self.config.general.restore_deleted;
                    Task::none()
                }
                MediaMessage::ToggleScanDiscover => {
                    self.config.general.scan_discoverer = !self.config.general.scan_discoverer;
                    Task::none()
                }
                MediaMessage::Scan(id, scan) => {
                    if let Some(dir) = self.directories.iter_mut().find(|dir| dir.dir.id == id) {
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
                    self.config.general.scan_discoverer = enable;

                    Task::none()
                }
                MediaMessage::RestoreDeleted(enable) => {
                    self.config.general.restore_deleted = enable;

                    Task::none()
                }
                MediaMessage::PreferredSub(preferred) => {
                    self.config.general.preferred_subtitle_codec =
                        (!preferred.is_empty()).then_some(preferred);

                    Task::none()
                }
                MediaMessage::PreferredAudio(preferred) => {
                    self.config.general.preferred_audio_codec =
                        (!preferred.is_empty()).then_some(preferred);

                    Task::none()
                }
            },
            SettingsMessage::Metadata(msg) => match msg {
                MetadataMessage::Auth(auth) => {
                    self.config.general.auth_token = auth;
                    Task::none()
                }
                MetadataMessage::Fetch(interval) => {
                    let interval = interval.trim();
                    if interval.is_empty() {
                        self.config.general.fetching_interval = Duration::ZERO;
                        return Task::none();
                    }

                    let Ok(interval) = interval.parse::<u64>() else {
                        let msg = Message::error(format!("Invalid input: {interval}"), true);
                        return Task::done(msg);
                    };

                    self.config.general.fetching_interval = Duration::from_secs(interval);

                    Task::none()
                }
                MetadataMessage::TMDBRating(enable) => {
                    self.config.general.tmdb_rating = enable;
                    Task::none()
                }
                MetadataMessage::ToggleTMDBRating => {
                    self.config.general.tmdb_rating = !self.config.general.tmdb_rating;
                    Task::none()
                }
                MetadataMessage::IncrFetch => {
                    self.config.general.fetching_interval = self
                        .config
                        .general
                        .fetching_interval
                        .saturating_add(Duration::from_secs(1));
                    Task::none()
                }
                MetadataMessage::DecrFetch => {
                    self.config.general.fetching_interval = self
                        .config
                        .general
                        .fetching_interval
                        .saturating_sub(Duration::from_secs(1));
                    Task::none()
                }
                MetadataMessage::Source(source) => {
                    self.config.general.default_source = source;
                    Task::none()
                }
            },
            SettingsMessage::Playback(psg) => match psg {
                PlaybackMessage::Volume(new) => {
                    self.config.video.volume = new;
                    Task::none()
                }
                PlaybackMessage::Speed(new) => {
                    self.config.video.speed = new;
                    Task::none()
                }
                PlaybackMessage::AutoNext(toggle) => {
                    self.config.video.auto_next = toggle;
                    Task::none()
                }
                PlaybackMessage::ToggleAutoNext => {
                    self.config.video.auto_next = !self.config.video.auto_next;
                    Task::none()
                }
            },
            SettingsMessage::Steps(ssg) => {
                match ssg {
                    StepMessage::Volume(new) => {
                        self.config.video.volume_change_amt = new;
                    }
                    StepMessage::Speed(new) => {
                        self.config.video.speed_change_amt = new;
                    }
                    StepMessage::Seek(new) => {
                        self.config.video.seek_change_amt = new;
                    }
                    StepMessage::SeekShift(new) => {
                        self.config.video.seek_shift_change_amt = new;
                    }
                }

                Task::none()
            }
            SettingsMessage::Watch(wsg) => {
                let diff = 0.05;
                match wsg {
                    WatchMessage::IncrCompl => {
                        self.config.video.completion_point =
                            (self.config.video.completion_point + diff).min(1.0);
                    }
                    WatchMessage::DecrCompl => {
                        self.config.video.completion_point =
                            (self.config.video.completion_point - diff).max(0.0);
                    }
                    WatchMessage::IncrTime => {
                        self.config.video.completion_watch_time =
                            (self.config.video.completion_watch_time + diff).min(1.0);
                    }
                    WatchMessage::DecrTime => {
                        self.config.video.completion_watch_time =
                            (self.config.video.completion_watch_time - diff).max(0.0);
                    }
                }

                Task::none()
            }
            SettingsMessage::Seeking(ssg) => match ssg {
                SeekingMessage::ThumbnailInterval(interval) => {
                    self.config.video.thumbnail_interval = interval;

                    Task::none()
                }
                SeekingMessage::IncrSpan => {
                    self.config.video.comment_span += 1;
                    Task::none()
                }
                SeekingMessage::DecrSpan => {
                    self.config.video.comment_span =
                        self.config.video.comment_span.saturating_sub(1);
                    Task::none()
                }
            },
            SettingsMessage::VideoFilters(vsg) => match vsg {
                VideoFilterMessage::Gamma(value) => {
                    self.config.video.filters.gamma = value;
                    Task::none()
                }
                VideoFilterMessage::Hue(value) => {
                    self.config.video.filters.hue = value;
                    Task::none()
                }
                VideoFilterMessage::Brightness(value) => {
                    self.config.video.filters.brightness = value;
                    Task::none()
                }
                VideoFilterMessage::Contrast(value) => {
                    self.config.video.filters.contrast = value;
                    Task::none()
                }
                VideoFilterMessage::Saturation(value) => {
                    self.config.video.filters.saturation = value;
                    Task::none()
                }
            },
            SettingsMessage::Subtitles(ssg) => match ssg {
                SubtitleMessage::Subtitles(show) => {
                    self.config.video.show_subtitles = show;
                    Task::none()
                }
                SubtitleMessage::ToggleSubtitles => {
                    self.config.video.show_subtitles = !self.config.video.show_subtitles;
                    Task::none()
                }
                SubtitleMessage::SubSizeIncr => {
                    self.config.video.subtitles.size =
                        (self.config.video.subtitles.size + 1).min(60);
                    Task::none()
                }
                SubtitleMessage::SubSizeDecr => {
                    self.config.video.subtitles.size =
                        (self.config.video.subtitles.size - 1).max(5);
                    Task::none()
                }
                SubtitleMessage::SubSize(size) => {
                    let size = size.trim();
                    if size.is_empty() {
                        self.config.video.subtitles.size = 5;
                        return Task::none();
                    }

                    let Ok(size) = size.parse::<u32>() else {
                        let msg = Message::error(format!("Invalid input: {size}"), true);
                        return Task::done(msg);
                    };

                    self.config.video.subtitles.size = size.max(5);

                    Task::none()
                }
                SubtitleMessage::SubColor(color) => {
                    if let Ok(color) = color.parse::<Color>() {
                        self.config.video.subtitles.color = color;
                    }

                    self.text_color = color;

                    Task::none()
                }
                SubtitleMessage::SubBackground(color) => {
                    if let Ok(color) = color.parse::<Color>() {
                        self.config.video.subtitles.background_color = Color {
                            a: self.config.video.subtitles.background_color.a,
                            ..color
                        };
                    }

                    self.background_color = color;

                    Task::none()
                }
                SubtitleMessage::SubBackgroundAlpha(alpha) => {
                    self.config.video.subtitles.background_color = Color {
                        a: alpha,
                        ..self.config.video.subtitles.background_color
                    };
                    Task::none()
                }
                SubtitleMessage::Dummy(dummy) => {
                    self.subtitle_dummy = dummy;

                    Task::none()
                }
                SubtitleMessage::Font(family) => {
                    self.config.video.subtitles.font = family.to_string();
                    self.subtitle_state.selected = Some(family);
                    Task::none()
                }
            },
            SettingsMessage::FolderSelected(folder) => {
                let Some(folder) = folder else {
                    return Task::none();
                };

                let modal = Modal::FolderSelection {
                    path: folder,
                    kind: MediaType::Movies,
                };

                self.modal.open(modal);

                self.update_scroll()
            }
            SettingsMessage::FolderSelection(fsg) => match fsg {
                FolderSelectionMessage::Cancel => self.cancel(),
                FolderSelectionMessage::Reselect => pick_task(),
                FolderSelectionMessage::Kind(new) => {
                    if let Some(Modal::FolderSelection { kind, .. }) = self.modal.as_mut() {
                        *kind = new;
                    }

                    Task::none()
                }
                FolderSelectionMessage::Submit => {
                    let Some(Modal::FolderSelection { path, kind }) = self.modal.take() else {
                        return self.update_scroll();
                    };

                    let path = path.canonicalize().unwrap().display().to_string();
                    let path = path
                        .strip_prefix(r"\\?\")
                        .map(ToOwned::to_owned)
                        .unwrap_or(path);

                    if self.directories.iter().any(|dir| dir.dir.path == path) {
                        return self.update_scroll();
                    }

                    let dir = Directory::new(
                        path,
                        kind,
                        true,
                        self.config.general.default_source.to_str().to_owned(),
                    );

                    let dir = Dir::new(dir);

                    self.directories.push(dir);
                    self.directories_shown = true;

                    self.update_scroll()
                }
            },
            SettingsMessage::ClearAllBindings(action) => {
                match action {
                    KeyAction::General(Some(action)) => {
                        self.config.keystore.clear_home(action);
                    }
                    KeyAction::Video(Some(action)) => {
                        self.config.keystore.clear_player(action);
                    }
                    KeyAction::Settings(Some(action)) => {
                        self.config.keystore.clear_settings(action);
                    }
                    _ => {}
                }

                Task::none()
            }
            SettingsMessage::ClearBinding(page, keypress) => {
                match page {
                    Page::General => {
                        self.config.keystore.remove_home(keypress);
                    }
                    Page::Video => {
                        self.config.keystore.remove_player(keypress);
                    }
                    Page::Keybinds => {
                        self.config.keystore.remove_settings(keypress);
                    }
                }

                Task::none()
            }
            SettingsMessage::NewKeyPress(action) => {
                let modal = Modal::CaptureKey {
                    conflict: action.none(),
                    action,
                    key: None,
                };

                self.modal.open(modal);
                self.update_scroll()
            }
            SettingsMessage::KeyAction(action) => {
                if let Some(Modal::CaptureKey { action: old, .. }) = self.modal.as_mut() {
                    *old = action
                }

                Task::none()
            }
            SettingsMessage::SaveKeyBinding => {
                let Some(Modal::CaptureKey {
                    action,
                    key,
                    conflict: _unused,
                }) = self.modal.take()
                else {
                    return Task::none();
                };

                match action {
                    KeyAction::General(action) => {
                        if let Some((action, key)) = action.zip(key) {
                            self.config.keystore.insert_home(key, action);
                        }
                    }
                    KeyAction::Video(action) => {
                        if let Some((action, key)) = action.zip(key) {
                            self.config.keystore.insert_player(key, action);
                        }
                    }
                    KeyAction::Settings(action) => {
                        if let Some((action, key)) = action.zip(key) {
                            self.config.keystore.insert_settings(key, action);
                        }
                    }
                }

                self.update_scroll()
            }
            SettingsMessage::OpenLog => {
                let Some(path) = self.config.log_path() else {
                    return Task::none();
                };

                match open::that(path) {
                    Ok(_) => Task::none(),
                    Err(error) => Task::done(Message::error(error, true)),
                }
            }
            SettingsMessage::OpenConfig => {
                let Some(path) = self.config.config_dir() else {
                    return Task::none();
                };

                match open::that(path) {
                    Ok(_) => Task::none(),
                    Err(error) => Task::done(Message::error(error, true)),
                }
            }
            SettingsMessage::CaptureKey(key) => {
                self.captured_key(key);
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, SettingsMessage> {
        let content = container(
            row!(self.side(), self.content_area())
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(4),
        );

        match self.modal.view() {
            None => content.boxed(),
            Some((view, opened)) => {
                let modal = |overlay| {
                    widgets::modal(content, overlay)
                        .on_blur(SettingsMessage::Cancel)
                        .toggle(opened)
                        .on_complete(SettingsMessage::ModalToggled)
                        .center()
                        .boxed()
                };

                match view {
                    Modal::FolderSelection { path, kind } => {
                        let overlay = draw_folder_selection(path, kind);

                        modal(overlay)
                    }
                    Modal::CaptureKey {
                        action,
                        key,
                        conflict,
                    } => {
                        let overlay = draw_capture_key(action, key, conflict);
                        modal(overlay)
                    }
                }
            }
        }
    }

    fn side(&self) -> Element<'_, SettingsMessage> {
        let header = {
            let text = h4("Settings");

            container(text).padding([5, 10]).align_y(Vertical::Center)
        };

        let options = column!(
            side_button(
                "General",
                SettingsMessage::Goto(Page::General),
                matches!(self.page, Page::General)
            ),
            side_button(
                "Video Player",
                SettingsMessage::Goto(Page::Video),
                matches!(self.page, Page::Video)
            ),
            side_button(
                "Key Bindings",
                SettingsMessage::Goto(Page::Keybinds),
                matches!(self.page, Page::Keybinds)
            ),
        )
        .spacing(20);

        let content = column!(header, space::vertical().height(20.0), options)
            .padding(iced::Padding::ZERO.left(12))
            .width(275.0)
            .height(Length::Fill);

        let content = container(content);

        content.boxed()
    }

    fn content_area(&self) -> impl Widget<SettingsMessage> {
        let title = match self.page {
            Page::General => "General",
            Page::Video => "Video Settings",
            Page::Keybinds => "Keybindings",
        };

        let title = container(h6(title)).height(28.0).center_x(Length::Fill);

        let content = match self.page {
            Page::General => self.general().boxed(),
            Page::Video => self.video().boxed(),
            Page::Keybinds => self.keybinds().boxed(),
        };

        let scroll = match self.page {
            Page::General => self.scroll_state.general.id.clone(),
            Page::Video => self.scroll_state.video.id.clone(),
            Page::Keybinds => self.scroll_state.keybinds.id.clone(),
        };

        let top = column!(title, horizontal_rule());

        let content = scrollable(content)
            .height(Length::Fill)
            .spacing(24.0)
            .id(scroll)
            .on_scroll(SettingsMessage::Scroll);

        let actions = dialog_actions(SettingsMessage::Save, SettingsMessage::Cancel);

        let content = column!(top, content, actions)
            .height(Length::Fill)
            .spacing(16)
            .padding([40, 80]);

        container(content)
            .clip(true)
            .height(Length::Fill)
            .width(Length::Fill)
    }

    fn general(&self) -> impl Widget<SettingsMessage> {
        let size = TEXT_SIZE;

        let GeneralSettings {
            layout,
            refresh_interval,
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
        } = &self.config.general;

        let general =
            draw_general(recents_limit, search_limit, *show_dirs).map(SettingsMessage::General);

        let appearance = draw_appearance(layout, theme, themes).map(SettingsMessage::Appearance);

        let media = draw_media(
            &self.directories,
            self.directories_shown,
            refresh_interval,
            *scan_discoverer,
            *restore_deleted,
            *movie_depth,
            preferred_subtitle_codec,
            preferred_audio_codec,
        )
        .map(SettingsMessage::Media);

        let metadata = draw_metadata(auth_token, *default_source, fetching_interval, *tmdb_rating)
            .map(SettingsMessage::Metadata);

        let open = {
            let padding = [5, 12];
            let config = {
                let label = label_maker("Config Directory");
                let icon = icons::icon(icons::EXTERNAL).size(size / RATIO);

                let label = row!(label, icon).spacing(4).align_y(Vertical::Center);

                button(label)
                    .padding(padding)
                    .on_press(SettingsMessage::OpenConfig)
                    .style(theme::button::text_primary_out)
            };

            let log = {
                let label = label_maker("Log File");
                let icon = icons::icon(icons::EXTERNAL).size(size / RATIO);

                let label = row!(label, icon).spacing(4).align_y(Vertical::Center);

                button(label)
                    .padding(padding)
                    .on_press(SettingsMessage::OpenLog)
                    .style(theme::button::text_primary_out)
            };

            let content = row!(config, log).align_y(Vertical::Center).spacing(16);

            column!(section_label("Troubleshooting"), content).spacing(SPACING)
        };

        let content = column!(media, metadata, general, appearance, open,)
            .width(Length::Fill.max(PAGE_WIDTH))
            .spacing(36.0)
            .height(Length::Fill);

        let content = center_x(content);

        content
    }

    fn video(&self) -> impl Widget<SettingsMessage> {
        let VideoSettings {
            thumbnail_interval,
            volume,
            speed,
            volume_change_amt,
            seek_change_amt,
            seek_shift_change_amt,
            speed_change_amt,
            show_subtitles,
            auto_start: _todo,
            auto_next,
            completion_point,
            completion_watch_time,
            subtitles,
            // I cannot think of a reason why these should persist here
            // plus I'm lazy
            muted: _mute,
            filters,
            comment_span,
        } = &self.config.video;

        let playback = draw_playback(*volume, *speed, *auto_next).map(SettingsMessage::Playback);

        let steps = draw_steps(
            *volume_change_amt,
            *speed_change_amt,
            *seek_change_amt,
            *seek_shift_change_amt,
        )
        .map(SettingsMessage::Steps);

        let watch =
            draw_watch(*completion_point, *completion_watch_time).map(SettingsMessage::Watch);

        let seeking =
            draw_seeking(*thumbnail_interval, *comment_span).map(SettingsMessage::Seeking);

        let filters = draw_filters(filters).map(SettingsMessage::VideoFilters);

        let subtitles = draw_subtitles(
            *show_subtitles,
            &self.subtitle_state,
            subtitles,
            &self.subtitle_dummy,
            &self.text_color,
        )
        .map(SettingsMessage::Subtitles);

        let content = column!(playback, steps, watch, seeking, filters, subtitles,)
            .width(Length::Fill.max(PAGE_WIDTH))
            .spacing(24);

        let content = center_x(content);

        content
    }

    fn keybinds(&self) -> impl Widget<SettingsMessage> {
        let spacing = 10.0;
        let bindings_spacing = 5;

        let home = {
            let bindings = self.config.keystore.home_all().map(|(action, bindings)| {
                row_keys(
                    action.label(),
                    (*action).into(),
                    Page::General,
                    action.hint(),
                    bindings,
                )
            });

            let bindings = column(bindings).spacing(bindings_spacing);

            let title = section_label("GENERAL");
            let new = {
                let icon = icons::icon(icons::ADD).size(TEXT_SIZE);
                let label = label_maker("New");

                row!(icon, label).spacing(8.0).align_y(Vertical::Center)
            };

            let new = button(new)
                .on_press(SettingsMessage::NewKeyPress(KeyAction::General(None)))
                .style(theme::button::text_primary);

            let title = row!(title, space::horizontal(), new).align_y(Vertical::Center);

            column!(title, bindings).spacing(spacing)
        };

        let player = {
            let bindings = self.config.keystore.player_all().map(|(action, bindings)| {
                row_keys(
                    action.label(),
                    (*action).into(),
                    Page::Video,
                    action.hint(),
                    bindings,
                )
            });

            let bindings = column(bindings).spacing(bindings_spacing);

            let title = section_label("PLAYBACK");
            let new = {
                let icon = icons::icon(icons::ADD).size(TEXT_SIZE);
                let label = label_maker("New");

                row!(icon, label).spacing(8.0).align_y(Vertical::Center)
            };

            let new = button(new)
                .on_press(SettingsMessage::NewKeyPress(KeyAction::Video(None)))
                .style(theme::button::text_primary);

            let title = row!(title, space::horizontal(), new).align_y(Vertical::Center);

            column!(title, bindings).spacing(spacing)
        };

        let settings = {
            let bindings = self
                .config
                .keystore
                .settings_all()
                .map(|(action, bindings)| {
                    row_keys(
                        action.label(),
                        (*action).into(),
                        Page::Keybinds,
                        None,
                        bindings,
                    )
                });

            let bindings = column(bindings).spacing(bindings_spacing);

            let title = section_label("SETTINGS");

            let new = {
                let icon = icons::icon(icons::ADD).size(TEXT_SIZE);
                let label = label_maker("New");

                row!(icon, label).spacing(8.0).align_y(Vertical::Center)
            };

            let new = button(new)
                .on_press(SettingsMessage::NewKeyPress(KeyAction::Settings(None)))
                .style(theme::button::text_primary);

            let title = row!(title, space::horizontal(), new).align_y(Vertical::Center);

            column!(title, bindings).spacing(spacing)
        };

        let content = column!(home, settings, player)
            .width(Length::Fill.max(PAGE_WIDTH))
            .spacing(48.0)
            .height(Length::Fill);

        let content = center_x(content);

        content
    }

    fn update_scroll(&mut self) -> Task<Message> {
        match self.page {
            Page::General => scroll_to(
                self.scroll_state.general.id.clone(),
                self.scroll_state.general.offset,
            ),
            Page::Video => scroll_to(
                self.scroll_state.video.id.clone(),
                self.scroll_state.video.offset,
            ),
            Page::Keybinds => scroll_to(
                self.scroll_state.keybinds.id.clone(),
                self.scroll_state.keybinds.offset,
            ),
        }
    }

    fn close_modal(&mut self) -> Task<Message> {
        match self.modal.take() {
            None => Task::done(Message::Back),
            Some(Modal::FolderSelection { .. }) | Some(Modal::CaptureKey { .. }) => {
                self.update_scroll()
            }
        }
    }

    fn cancel(&mut self) -> Task<Message> {
        self.modal.close()
    }

    fn goto(&mut self, page: Page) -> Task<Message> {
        self.page = page;

        self.update_scroll()
    }

    fn walk_up(&mut self) -> Task<Message> {
        let new = match self.page {
            Page::General => Page::Keybinds,
            Page::Video => Page::General,
            Page::Keybinds => Page::Video,
        };

        self.goto(new)
    }

    fn walk_down(&mut self) -> Task<Message> {
        let new = match self.page {
            Page::General => Page::Video,
            Page::Video => Page::Keybinds,
            Page::Keybinds => Page::General,
        };

        self.goto(new)
    }

    fn captured_key(&mut self, key: KeyPress) {
        if let Some(Modal::CaptureKey {
            key: old,
            action,
            conflict,
        }) = self.modal.as_mut()
        {
            match action {
                KeyAction::Video(new) => {
                    let new = new.as_ref();
                    let current = self.config.keystore.get_player(&key);

                    *conflict = if current.is_some() && current != new {
                        KeyAction::Video(current.cloned())
                    } else {
                        action.none()
                    };
                }
                KeyAction::General(new) => {
                    let new = new.as_ref();
                    let current = self.config.keystore.get_home(&key);

                    *conflict = if current.is_some() && current != new {
                        KeyAction::General(current.cloned())
                    } else {
                        action.none()
                    };
                }
                KeyAction::Settings(new) => {
                    let new = new.as_ref();
                    let current = self.config.keystore.get_settings(&key);

                    *conflict = if current.is_some() && current != new {
                        KeyAction::Settings(current.cloned())
                    } else {
                        action.none()
                    };
                }
            };

            *old = Some(key);
        }
    }

    pub fn capturing_key(&self) -> bool {
        self.modal.capturing_key()
    }

    pub fn action(&mut self, action: SettingsAction) -> Task<Message> {
        match action {
            SettingsAction::Cancel => self.cancel(),
            SettingsAction::Up => self.walk_up(),
            SettingsAction::Down => self.walk_down(),
        }
    }

    pub fn fetched_directories(&mut self, dirs: Vec<Directory>) {
        self.directories.extend(dirs.into_iter().map(Dir::fetched));
    }

    pub fn save(
        self,
    ) -> (
        Config,
        impl Iterator<Item = (Directory, Option<Operation>, bool, bool)>,
    ) {
        let directories = self.directories.into_iter().filter_map(|dir| dir.save());
        let config = self.config;

        (config, directories)
    }
}

fn side_button<'a>(
    value: &'a str,
    message: SettingsMessage,
    current: bool,
) -> Element<'a, SettingsMessage> {
    let text = bold(value);

    container(
        button(text)
            .width(Length::Fill)
            .style(move |theme, status| {
                if current {
                    theme::button::neutral(theme, status)
                } else {
                    theme::button::text_hover(theme, status)
                }
            })
            .on_press(message),
    )
    .clip(true)
    .height(Length::Fit.max(48.0))
    .boxed()
}

async fn pick_folder() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .pick_folder()
        .await
        .map(|handle| handle.path().to_path_buf())
}

fn pick_task() -> Task<Message> {
    Task::perform(pick_folder(), |folder| {
        Message::Settings(SettingsMessage::FolderSelected(folder))
    })
}

fn draw_folder_selection<'a>(path: &'a Path, kind: &'a MediaType) -> Element<'a, SettingsMessage> {
    let size = TEXT_SIZE;

    let header = label(
        "Add media folder",
        "Kino scans this folder and keeps it in your library.",
    );

    let folder = {
        let path = trim_path(path, 3);

        let path = path_container(path, size / RATIO, true).width(Length::Fill);

        let label = sized_medium("Folder", size);

        let reselect = button(sized_medium("Browse...", size))
            .padding([5, 12])
            .on_press(SettingsMessage::FolderSelection(
                FolderSelectionMessage::Reselect,
            ))
            .style(theme::button::subtle_2);

        let path = row!(path, reselect).align_y(Vertical::Center).spacing(8);

        column!(label, path).spacing(2)
    };

    let kind = {
        let header = sized_medium("Contains", size);

        let kinds = {
            let height = 80;
            let is_movie = *kind == MediaType::Movies;
            let active = |theme: &Theme, status: button::Status| {
                let schema = theme.schema();
                let base = theme::button::primary(theme, status);
                let border = base.border.width(1.250).color(schema.primary.weak.color);
                let background = schema.primary.weak.color.scale_alpha(0.15);

                button::Style {
                    background: Some(background.into()),
                    text_color: schema.background.base.text,
                    border,
                    ..base
                }
            };

            let inactive = |theme: &Theme, status| {
                let schema = theme.schema();
                let base = theme::button::text(theme, status);
                let border = base.border.width(1.250).color(schema.background.weak.color);

                button::Style {
                    text_color: schema.background.base.text,
                    border,
                    ..base
                }
            };

            let movie = button(label("Movies", "Each video file is a film"))
                .height(height)
                .on_press(FolderSelectionMessage::Kind(MediaType::Movies))
                .padding([8, 12])
                .style(if is_movie { active } else { inactive });

            let shows = button(label(
                "TV shows",
                "Each subfolder is a show, with seasons inside",
            ))
            .height(height)
            .on_press(FolderSelectionMessage::Kind(MediaType::Shows))
            .padding([8, 12])
            .style(if is_movie { inactive } else { active });

            row!(movie, shows).spacing(16)
        };

        column!(header, kinds).spacing(4)
    }
    .map(SettingsMessage::FolderSelection);

    let actions = center_x(dialog_actions(
        SettingsMessage::FolderSelection(FolderSelectionMessage::Submit),
        SettingsMessage::FolderSelection(FolderSelectionMessage::Cancel),
    ));

    let content = column!(header, folder, kind, actions).spacing(24);

    modal_container(content)
        .width(550)
        .padding([12, 20])
        .boxed()
}

fn draw_capture_key<'a>(
    action: &'a KeyAction,
    keypress: &'a Option<KeyPress>,
    conflict: &'a KeyAction,
) -> Element<'a, SettingsMessage> {
    let size = TEXT_SIZE;

    let header = {
        let description = action
            .label()
            .map(|label| format!("Openend from \"{label}\""));
        label("Add shortcut".to_owned(), description)
    };

    let is_modifier = keypress
        .as_ref()
        .map(|key| key.is_modifier())
        .unwrap_or_default();
    let key = match keypress {
        Some(keypress) => {
            let keypress = captured_label(keypress).boxed();
            container(keypress)
        }
        None => container(sized_regular("Press a Key", size).boxed()),
    }
    .center_x(Length::Fill)
    .center_y(40)
    .height(80)
    .width(Length::Fill)
    .padding([2, 4])
    .style(move |theme: &Theme| {
        let color = if is_modifier {
            theme.schema().primary.base.color
        } else {
            theme.schema().secondary.strong.color
        };
        let default = theme::container::transparent(theme);
        let border = default.border.color(color).width(1.5);

        container::Style { border, ..default }
    });

    let key = key_area(key).on_press(|key| Some(SettingsMessage::CaptureKey(key)));

    let has_conflict = conflict.is_some();

    let conflict = {
        fn to_conflict<T: std::fmt::Display>(action: T) -> impl Widget<SettingsMessage> {
            medium(format!(
                "Conflicts with \"{action}\". Adding it here removes it from there."
            ))
            .size(TEXT_SIZE / RATIO)
            .style(theme::text::warning)
        }

        match conflict {
            KeyAction::General(Some(action)) => to_conflict(action).boxed(),
            KeyAction::Video(Some(action)) => to_conflict(action).boxed(),
            KeyAction::Settings(Some(action)) => to_conflict(action).boxed(),
            _ => empty(),
        }
    };

    let key = column!(key).spacing(4.0);

    let key = if has_conflict {
        key.push(conflict)
    } else {
        key
    };

    let (action, set_action) = {
        let label = label("Action", None);
        let padding = [5, 12];

        let (lst, set): (Element<'_, SettingsMessage>, bool) = match action {
            KeyAction::General(selected) => (
                pick_list(*selected, HomeAction::VARIANTS, ToString::to_string)
                    .style(theme::pick_list::default)
                    .font(regular_font())
                    .on_select(|action| {
                        SettingsMessage::KeyAction(KeyAction::General(Some(action)))
                    })
                    .handle(picklist_handle(size))
                    .padding(padding)
                    .text_size(size)
                    .boxed(),
                selected.is_some(),
            ),
            KeyAction::Video(selected) => (
                pick_list(*selected, PlayerAction::VARIANTS, ToString::to_string)
                    .style(theme::pick_list::default)
                    .on_select(|action| SettingsMessage::KeyAction(KeyAction::Video(Some(action))))
                    .font(regular_font())
                    .handle(picklist_handle(size))
                    .padding(padding)
                    .text_size(size)
                    .boxed(),
                selected.is_some(),
            ),
            KeyAction::Settings(selected) => (
                pick_list(*selected, SettingsAction::VARIANTS, ToString::to_string)
                    .style(theme::pick_list::default)
                    .font(regular_font())
                    .on_select(|action| {
                        SettingsMessage::KeyAction(KeyAction::Settings(Some(action)))
                    })
                    .handle(picklist_handle(size))
                    .padding(padding)
                    .text_size(size)
                    .boxed(),
                selected.is_some(),
            ),
        };

        (column!(label, lst).spacing(4.0), set)
    };

    let set = set_action && keypress.is_some();

    let content = column!(header, key, action).spacing(24);

    let btns = {
        let save = if has_conflict { "Reassign" } else { "Save" };

        let save = button(medium(save))
            .style(theme::styles::button::primary)
            .on_press_maybe(set.then_some(SettingsMessage::SaveKeyBinding));

        let cancel = button(medium("Cancel"))
            .style(theme::styles::button::neutral)
            .on_press(SettingsMessage::Cancel);

        utils::dialog_buttons(save, cancel)
    };

    let content = column!(content, btns).spacing(40);

    modal_container(content)
        .width(500)
        .padding([12, 20])
        .boxed()
}

fn label_maker<'a>(label: impl text::IntoFragment<'a>) -> text::Text<'a, Theme> {
    sized_medium(label, TEXT_SIZE)
}

fn label<'a, Message: 'a, T: text::IntoFragment<'a>>(
    label: T,
    description: impl Optional<T>,
) -> impl Widget<Message> {
    let description = description
        .option()
        .map(|description| sized_medium(description, TEXT_SIZE / RATIO).style(theme::text::bw));

    column!(sized_medium(label, TEXT_SIZE), description)
        .spacing(2)
        .width(Length::Fit.max(450))
}

fn section_label<'a>(label: impl text::IntoFragment<'a>) -> text::Text<'a, Theme> {
    sized_bold(label, TEXT_SIZE)
}

fn table_header<'a>(label: &'a str) -> text::Text<'a, Theme> {
    sized_medium(label, TEXT_SIZE / RATIO)
}

fn row_keys<'a>(
    lbl: &'a str,
    action: KeyAction,
    page: Page,
    hint: Option<&'a str>,
    bindings: &'a [KeyPress],
) -> impl Widget<SettingsMessage> + 'a {
    let is_empty = bindings.is_empty();
    let default = sized_italic("Not set", H7).style(theme::text::bw).boxed();

    let bindings = bindings.into_iter().map(|key| {
        let content = mono(key.label()).size(TEXT_SIZE);
        let icon = button(icons::icon(icons::CANCEL).size(H8))
            .style(theme::button::text_primary_2)
            .padding(2)
            .on_press(SettingsMessage::ClearBinding(page, key.clone()));

        let content = chip(content, icon).spacing(6).padding([4, 10]);

        content
    });

    let bindings = row(bindings).spacing(12).width(Length::Fill).wrap().boxed();

    let label = container(label(lbl, hint)).width(350);

    let content = row!(label, if is_empty { default } else { bindings })
        .align_y(Vertical::Center)
        .width(Length::Fill);

    let new = {
        let icon = icons::icon(icons::ADD).size(TEXT_SIZE);
        let label = sized_medium("Add", TEXT_SIZE / RATIO);
        let new = row!(icon, label).spacing(2.0).align_y(Vertical::Center);

        button(new)
            .padding([2, 6])
            .on_press(SettingsMessage::NewKeyPress(action))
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

fn draw_subtitles<'a>(
    show_subtitles: bool,
    state: &'a FontState,
    subtitles: &'a SubtitleDescription,
    subtitle_dummy: &'a str,
    text_color: &'a str,
) -> impl Widget<SubtitleMessage> + 'a {
    let color_width = 94.0;

    let dummy = {
        let sub = utils::draw_subtitles(subtitle_dummy, subtitles, 1.0);

        let content = iced::widget::bottom_center(sub)
            .center_x(Length::Fill)
            .align_bottom(150)
            .padding(iced::Padding::ZERO.bottom(8))
            .style(|theme| {
                use iced::{Background, color, gradient::Linear};

                let base = theme::container::transparent(theme);
                let gradient = Linear::new(2.356)
                    .add_stop(0.0, color!(0x4b5560))
                    .add_stop(0.55, color!(0x6d6a63))
                    .add_stop(1.0, color!(0x545c52));

                let background = Background::Gradient(gradient.into());

                container::Style {
                    background: Some(background),
                    ..base
                }
            });

        content
    };

    let subtitles_toggle = {
        let label = label("Show subtitles", None);
        let label = button(label)
            .padding(0)
            .on_press(SubtitleMessage::ToggleSubtitles)
            .style(theme::button::text);

        let toggle = toggler(show_subtitles).on_toggle(SubtitleMessage::Subtitles);

        row!(label, space::horizontal(), toggle).align_y(Vertical::Center)
    };

    let color = {
        use iced::color;
        let label = label("Text Color", None);

        let samples = sample_colors(
            [color!(0xf2f2f2), color!(0xffe14d), color!(0xff8243)],
            SubtitleMessage::SubColor,
            Some(subtitles.color),
        );

        let input = text_input("hex value", text_color)
            .width(color_width)
            .size(TEXT_SIZE)
            .font(mono_font())
            .align_x(Horizontal::Right)
            .padding([4, 8])
            .on_input(SubtitleMessage::SubColor);

        let input = row!(samples, input).align_y(Vertical::Center).spacing(10);

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let background = {
        use iced::color;
        let label = label("Background", None);

        let samples = sample_colors(
            [color!(0xf2f2f2), color!(0x000)],
            SubtitleMessage::SubBackground,
            Some(subtitles.background_color),
        );

        row!(label, space::horizontal(), samples).align_y(Vertical::Center)
    };

    let background_op = {
        let label = label("Background Opacity", None);

        let slider = slider(
            0.0..=1.0,
            subtitles.background_color.a,
            SubtitleMessage::SubBackgroundAlpha,
        )
        .step(0.01)
        .shift_step(0.05)
        .width(SLIDER_WIDTH);

        let value =
            sized_medium(format!("{:.0}%", subtitles.background_color.a * 100.0), H7).width(24);

        let slider = row!(slider, value)
            .spacing(SLIDER_SPACING)
            .align_y(Vertical::Center);

        row!(label, space::horizontal(), slider).align_y(Vertical::Center)
    };

    let font = {
        let label = label("Font", None);

        let selection = font_selection(
            &state.state,
            "Select font",
            state.selected,
            SubtitleMessage::Font,
        )
        .padding([4, 8])
        .width(Length::Fill.max(256))
        // .input_style(theme::text_input::secondary)
        .size(TEXT_SIZE);

        let size = input_actions(
            subtitles.size,
            SubtitleMessage::SubSizeDecr,
            SubtitleMessage::SubSizeIncr,
        );

        row!(
            label,
            space::horizontal(),
            row!(selection, size).spacing(12).align_y(Vertical::Center)
        )
        .align_y(Vertical::Center)
    };

    let content = column!(
        dummy,
        horizontal_rule(),
        subtitles_toggle,
        horizontal_rule(),
        font,
        horizontal_rule(),
        color,
        horizontal_rule(),
        background,
        horizontal_rule(),
        background_op,
    )
    .spacing(10.0);

    section("Subtitles", content)
}

fn section<'a, Message: 'a>(
    label: &'a str,
    content: impl Widget<Message> + 'a,
) -> Element<'a, Message> {
    let header = section_label(label);

    let content = container(content)
        .padding(PADDING)
        .style(theme::container::bw);

    column!(header, content).spacing(SPACING).boxed()
}

fn draw_general<'a>(
    recents_limit: &Option<i32>,
    search_limit: &Option<i32>,
    show_dirs: bool,
) -> Element<'a, GeneralMessage> {
    let recents_limit = {
        let label = label("Recently watched items on Home", None);

        let recents = recents_limit
            .map(|limit| limit.to_string())
            .unwrap_or_default();

        let input = input_actions(
            recents,
            GeneralMessage::IncrRecents,
            GeneralMessage::DecrRecents,
        );

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let search_limit = {
        let label = label("Number of search results to show", None);

        let searches = search_limit
            .map(|limit| limit.to_string())
            .unwrap_or_default();

        let input = input_actions(
            searches,
            GeneralMessage::IncrSearch,
            GeneralMessage::DecrSearch,
        );

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let show_dirs = {
        let label = label("Show media folders in the sidebar", None);

        let label = button(label)
            .padding(0)
            .on_press(GeneralMessage::ToggleShowDirs)
            .style(theme::button::text);

        let toggle = toggler(show_dirs).on_toggle(GeneralMessage::ShowDirs);

        row!(label, space::horizontal(), toggle).align_y(Vertical::Center)
    };

    let content = column!(
        recents_limit,
        horizontal_rule(),
        search_limit,
        horizontal_rule(),
        show_dirs,
    )
    .spacing(SECTION_SPACING);

    section("Home & search", content)
}

fn draw_appearance<'a>(
    layout: &'a Layout,
    theme: &'a Theme,
    themes: &'a [Theme],
) -> Element<'a, AppearanceMessage> {
    let layouts = {
        let layouts = Layout::VARIANTS
            .into_iter()
            .map(|l| (l.to_string(), AppearanceMessage::Layout(*l), l == layout));

        let layouts = segmented(layouts);
        let label = label_maker("Content layout ");

        row!(label, space::horizontal(), layouts).align_y(Vertical::Center)
    };

    let theme = {
        let handle = picklist_handle(TEXT_SIZE);

        let label = label_maker("Theme ");

        let theme = pick_list(Some(theme), themes, ToString::to_string)
            .font(regular_font())
            .on_select(AppearanceMessage::Theme)
            .handle(handle.clone())
            .padding(LIST_PADDING)
            .text_size(TEXT_SIZE)
            .style(theme::pick_list::default);

        row!(label, space::horizontal(), theme).align_y(Vertical::Center)
    };

    let content = column!(layouts, horizontal_rule(), theme,).spacing(SECTION_SPACING);

    section("Appearance", content)
}

fn draw_media<'a>(
    directories: &'a [Dir],
    directories_shown: bool,
    refresh_interval: &Duration,
    scan_discoverer: bool,
    restore_deleted: bool,
    movie_depth: u8,
    preferred_sub: &'a Option<String>,
    preferred_audio: &'a Option<String>,
) -> Element<'a, MediaMessage> {
    let dirs = {
        let top = {
            let label = label("Media folders", None);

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

            let kind = table::column(table_header("Media").size(header_size), |dir: &Dir| {
                let tag = regular(dir.dir.media_type.to_string()).size(size / (RATIO * RATIO));

                button(tag)
                    .padding([2, 5])
                    .style(|theme, status| {
                        let default = theme::button::text_primary(theme, status);
                        let border = default.border.color(default.text_color).width(0.75);

                        button::Style { border, ..default }
                    })
                    .on_press(MediaMessage::ToggleDirKind(dir.dir.id))
            })
            .align_y(Vertical::Center);

            let source = table::column(table_header("Source").size(header_size), |dir: &Dir| {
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

            let path = table::column(table_header("Path").size(header_size), |dir: &Dir| {
                let path = trim_path(Path::new(&dir.dir.path), 4);

                let path = span(path)
                    .strikethrough(matches!(dir.operation, Operation::Delete))
                    .font(mono_font())
                    .size(size / RATIO);

                container(rich_text([path]).on_link_click(|_: ()| MediaMessage::None)).clip(true)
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

            let scan = table::column(table_header("Scan").size(header_size), |dir: &Dir| {
                checkbox(dir.scan).on_toggle(|scan| MediaMessage::Scan(dir.dir.id, scan))
            })
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center);

            let add = table::column(table_header("Add/Remove").size(header_size), |dir: &Dir| {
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
            })
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center);

            table([kind, scan, source, path, last, add], directories)
        };

        expandable(top, dirs)
            .expanded(directories_shown)
            .on_expand(MediaMessage::ToggleDirShow)
            .spacing(6.0)
    };

    let _refresh_interval = {
        let label = label(
            "Check for changes",
            "How often Kino rescans your folders for new or removed files",
        );

        let interval = refresh_interval.as_secs();

        let input = input_actions(
            format!("{interval}s"),
            MediaMessage::IncrRefresh,
            MediaMessage::DecrRefresh,
        );

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let discoverer = {
        let label = label(
            "Read video details while scanning",
            "Collects codec, resolution and track information up front. Scans take longer.",
        );
        let label = button(label)
            .padding(0)
            .on_press(MediaMessage::ToggleScanDiscover)
            .style(theme::button::text);

        let toggle = toggler(scan_discoverer).on_toggle(MediaMessage::ScanDiscoverer);

        row!(label, space::horizontal(), toggle).align_y(Vertical::Center)
    };

    let restore_deletes = {
        let label = label(
            "Restore deleted media on scan",
            "Brings back items you deleted from the library if their files are still there",
        );
        let label = button(label)
            .padding(0)
            .on_press(MediaMessage::ToggleRestore)
            .style(theme::button::text);

        let toggle = toggler(restore_deleted).on_toggle(MediaMessage::RestoreDeleted);

        row!(label, space::horizontal(), toggle).align_y(Vertical::Center)
    };

    let movie_depth = {
        let label = label(
            "Movie folder depth",
            "How many levels of subfolders to search inside a movies folder. 0 searches only the folder itself.",
        );

        let depth = movie_depth;

        let input = input_actions(
            depth,
            MediaMessage::IncrMovieDepth,
            MediaMessage::DecrMovieDepth,
        );

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let preferred_sub = {
        let label = label(
            "Subtitle language for new files",
            "Picked when a file is first scanned. You can change a file's track any time in the player",
        );

        let preferred = preferred_sub.as_deref().unwrap_or_default();
        let input = text_input("eg: en, fr, de", preferred)
            .width(INPUT_WIDTH)
            .size(TEXT_SIZE)
            .font(regular_font())
            .padding(INPUT_PADDING)
            .on_input(MediaMessage::PreferredSub)
            .align_x(Horizontal::Right);

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let preferred_audio = {
        let label = label(
            "Audio language for new files",
            "Picked when a file is first scanned. You can change a file's track any time in the player",
        );

        let preferred = preferred_audio.as_deref().unwrap_or_default();
        let input = text_input("eg: en, fr, de", preferred)
            .width(INPUT_WIDTH)
            .size(TEXT_SIZE)
            .font(regular_font())
            .padding(INPUT_PADDING)
            .on_input(MediaMessage::PreferredAudio)
            .align_x(Horizontal::Right);

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let content = column!(
        dirs,
        // todo
        // horizontal_rule(),
        // refresh_interval,
        horizontal_rule(),
        movie_depth,
        horizontal_rule(),
        discoverer,
        horizontal_rule(),
        preferred_audio,
        horizontal_rule(),
        preferred_sub,
        horizontal_rule(),
        restore_deletes,
    )
    .spacing(SECTION_SPACING);

    section("Library", content)
}

fn draw_metadata<'a>(
    auth_token: &'a str,
    default_source: SourceSet,
    fetching_interval: &Duration,
    tmdb_rating: bool,
) -> Element<'a, MetadataMessage> {
    let fetching_interval = {
        let label = label(
            "Fetch metadata every",
            "How often Kino looks up TMDB data for new media. Applies after restart",
        );

        let input = input_actions(
            format!("{}s", fetching_interval.as_secs()),
            MetadataMessage::IncrFetch,
            MetadataMessage::DecrFetch,
        );

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let tmdb_rating = {
        let label = label(
            "Use TMDB ratings ",
            "Fill in ratings from TMDB when you haven't rated something yourself",
        );
        let label = button(label)
            .padding(0)
            .on_press(MetadataMessage::ToggleTMDBRating)
            .style(theme::button::text);

        let toggle = toggler(tmdb_rating).on_toggle(MetadataMessage::TMDBRating);

        row!(label, space::horizontal(), toggle).align_y(Vertical::Center)
    };

    let auth = {
        let label = label(
            "TMDB access token",
            "Needed to fetch posters, overviews and ratings",
        );

        let input = text_input("Token", auth_token)
            .font(mono_font())
            .size(TEXT_SIZE)
            .padding(INPUT_PADDING)
            .on_input(MetadataMessage::Auth);

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let source = {
        let handle = picklist_handle(TEXT_SIZE);
        let label = label_maker("Metadata source");

        let sources = pick_list(Some(default_source), SourceSet::VARIANTS, |source| {
            source.to_str().to_owned()
        })
        .font(regular_font())
        .on_select(MetadataMessage::Source)
        .handle(handle.clone())
        .padding(LIST_PADDING)
        .text_size(TEXT_SIZE)
        .style(theme::pick_list::default);

        row!(label, space::horizontal(), sources).align_y(Vertical::Center)
    };

    let content = column!(
        auth,
        horizontal_rule(),
        source,
        horizontal_rule(),
        tmdb_rating,
        horizontal_rule(),
        fetching_interval,
    )
    .spacing(SECTION_SPACING);

    section("Metadata", content)
}

fn draw_steps<'a>(
    volume_change_amt: f64,
    speed_change_amt: f64,
    seek_change_amt: f64,
    seek_shift_change_amt: f64,
) -> impl Widget<StepMessage> + 'a {
    let volume_amt = {
        let label = label("Volume", "Volume up/down changes it by");

        let options = [0.01, 0.02, 0.05, 0.1].into_iter().map(|value| {
            (
                format!("{:.0}%", value * 100.0),
                StepMessage::Volume(value),
                value == volume_change_amt,
            )
        });

        let volume = segmented(options);

        row!(label, space::horizontal(), volume).align_y(Vertical::Center)
    };

    let speed_amt = {
        let label = label("Speed", "Faster/slower changes it by");

        let options = [0.05, 0.1, 0.25]
            .into_iter()
            .map(|value| (value, StepMessage::Seek(value), speed_change_amt == value));

        let speed = segmented(options);

        row!(label, space::horizontal(), speed).align_y(Vertical::Center)
    };

    let seek_amt = {
        let label = label("Seek", "Seek back/forward jumps by");

        let options = [
            ("5s", StepMessage::Seek(5.0), seek_change_amt == 5.0),
            ("10s", StepMessage::Seek(10.0), seek_change_amt == 10.0),
            ("15s", StepMessage::Seek(15.0), seek_change_amt == 15.0),
            ("30s", StepMessage::Seek(30.0), seek_change_amt == 30.0),
        ];
        let seek = segmented(options);

        row!(label, space::horizontal(), seek).align_y(Vertical::Center)
    };

    let seek_amt_shift = {
        let label = label("Long seek", "Long seek back/forward jumps by");

        let options = [
            (
                "10s",
                StepMessage::SeekShift(10.0),
                seek_shift_change_amt == 10.0,
            ),
            (
                "30s",
                StepMessage::SeekShift(30.0),
                seek_shift_change_amt == 30.0,
            ),
            (
                "60s",
                StepMessage::SeekShift(60.0),
                seek_shift_change_amt == 60.0,
            ),
            (
                "2min",
                StepMessage::SeekShift(120.0),
                seek_shift_change_amt == 120.0,
            ),
        ];

        let seek = segmented(options);

        row!(label, space::horizontal(), seek).align_y(Vertical::Center)
    };

    let content = column!(
        volume_amt,
        horizontal_rule(),
        speed_amt,
        horizontal_rule(),
        seek_amt,
        horizontal_rule(),
        seek_amt_shift,
    )
    .spacing(SECTION_SPACING);

    section("Keyboard steps", content)
}

fn draw_watch<'a>(
    completion_point: f64,
    completion_watch_time: f64,
) -> impl Widget<WatchMessage> + 'a {
    let completion_point = {
        let label = label(
            "Mark as watched after reaching",
            "Credits usually start in the last 5% of a film",
        );

        let amt = format!("{:.0}%", completion_point * 100.0);

        let input = input_actions(amt, WatchMessage::DecrCompl, WatchMessage::IncrCompl);

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let completion_time = {
        let label = label(
            "...and having watched at least",
            "Skipping ahead to the end doesn't count as watching",
        );

        let amt = format!("{:.0}", completion_watch_time * 100.0);

        let input = input_actions(amt, WatchMessage::DecrTime, WatchMessage::IncrTime);

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let content =
        column!(completion_point, horizontal_rule(), completion_time).spacing(SECTION_SPACING);

    section("Watched status", content)
}

fn draw_playback<'a>(volume: f64, speed: f64, auto_next: bool) -> Element<'a, PlaybackMessage> {
    let volume = {
        let label = label("Volume", None);

        let value = sized_medium(format!("{:.0}%", volume * 100.0), TEXT_SIZE / RATIO).width(24);
        let volume = slider(0.0..=1.0, volume, PlaybackMessage::Volume)
            .step(0.05)
            .shift_step(0.1)
            .width(SLIDER_WIDTH);

        let volume = row!(volume, value)
            .align_y(Vertical::Center)
            .spacing(SLIDER_SPACING);

        row!(label, space::horizontal(), volume).align_y(Vertical::Center)
    };

    let speed = {
        let label = label("Speed", None);

        let options = [0.75, 1.0, 1.25, 1.5, 2.0]
            .into_iter()
            .map(|value| (value, PlaybackMessage::Speed(value), speed == value));

        let speed = segmented(options);

        row!(label, space::horizontal(), speed).align_y(Vertical::Center)
    };

    let auto_next = {
        let label = label(
            "Play the next video automatically",
            "When a video ends, continue with the next one in the playlist",
        );
        let label = button(label)
            .padding(0)
            .on_press(PlaybackMessage::ToggleAutoNext)
            .style(theme::button::text);

        let toggle = toggler(auto_next).on_toggle(PlaybackMessage::AutoNext);

        row!(label, space::horizontal(), toggle).align_y(Vertical::Center)
    };

    let content = column!(
        auto_next,
        horizontal_rule(),
        volume,
        horizontal_rule(),
        speed,
    )
    .spacing(SECTION_SPACING);

    section("Playback", content)
}

fn draw_seeking<'a>(thumbnail_interval: u32, comment_span: u64) -> Element<'a, SeekingMessage> {
    let thumbnail = {
        let label = label(
            "Preview thumbnails every",
            "Shorter gaps give more precies previews and take longer to generate",
        );

        let options = [
            (
                "5s",
                SeekingMessage::ThumbnailInterval(5),
                thumbnail_interval == 5,
            ),
            (
                "10s",
                SeekingMessage::ThumbnailInterval(10),
                thumbnail_interval == 10,
            ),
            (
                "30s",
                SeekingMessage::ThumbnailInterval(30),
                thumbnail_interval == 30,
            ),
            (
                "60s",
                SeekingMessage::ThumbnailInterval(60),
                thumbnail_interval == 60,
            ),
        ];
        let thumbnail = segmented(options);

        row!(label, space::horizontal(), thumbnail).align_y(Vertical::Center)
    };

    let cspan = {
        let label = label(
            "Comments shown around the playhead",
            "Comments within this window of the current time are listed",
        );

        let amt = format!("{comment_span}s");

        let input = input_actions(amt, SeekingMessage::DecrSpan, SeekingMessage::IncrSpan);

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let content = column!(thumbnail, horizontal_rule(), cspan,).spacing(SECTION_SPACING);

    section("Seek bar & comments", content)
}

fn draw_filters<'a>(filters: &VideoFilters) -> Element<'a, VideoFilterMessage> {
    let gamma = filter_slider("Gamma", 0.0..=2.0, filters.gamma, VideoFilterMessage::Gamma);

    let brightness = filter_slider(
        "Brightness",
        -1.0..=1.0,
        filters.brightness,
        VideoFilterMessage::Brightness,
    );

    let contrast = filter_slider(
        "Contrast",
        0.0..=2.0,
        filters.contrast,
        VideoFilterMessage::Contrast,
    );

    let hue = filter_slider("Hue", -1.0..=1.0, filters.hue, VideoFilterMessage::Hue);

    let saturation = filter_slider(
        "Saturation",
        0.0..=2.0,
        filters.saturation,
        VideoFilterMessage::Saturation,
    );

    let content = column!(
        brightness,
        horizontal_rule(),
        contrast,
        horizontal_rule(),
        saturation,
        horizontal_rule(),
        hue,
        horizontal_rule(),
        gamma,
    )
    .spacing(SECTION_SPACING);

    section("Picture", content)
}

fn horizontal_rule<'a, Message: 'a>() -> Element<'a, Message> {
    rule::horizontal(1.0).boxed()
}

fn toggler<'a, Message: 'a + Clone>(is_checked: bool) -> widgets::Toggler<'a, Message, Theme> {
    utils::toggler(is_checked).style(theme::toggler::primary_inv)
}

pub fn segmented<'a, Message: 'a + Clone, T: iced::widget::text::IntoFragment<'a>>(
    options: impl IntoIterator<Item = (T, Message, bool)>,
) -> impl Widget<Message> + 'a {
    let options = options
        .into_iter()
        .map(|(label, on_select, selected)| {
            let content = button(sized_medium(label, H7))
                .padding([6, 10])
                .on_press(on_select)
                .style(move |theme: &Theme, status| {
                    let radius = theme.schema().radii.fields * 0.4;
                    let base = if selected {
                        theme::button::subtle_primary(theme, status)
                    } else {
                        theme::button::subtle_2(theme, status)
                    };

                    button::Style {
                        border: base.border.rounded(radius),
                        ..base
                    }
                })
                .boxed();

            let vert = rule::vertical(1.15).boxed();

            [vert, content]
        })
        .flatten()
        .skip(1);

    let content = row(options).align_y(Vertical::Center);

    crate::utils::segment_container(content)
}

fn input_actions<'a, Message: 'a + Clone>(
    value: impl iced::widget::text::IntoFragment<'a>,
    sub: impl Optional<Message>,
    add: impl Optional<Message>,
) -> impl Widget<Message> + 'a {
    crate::utils::input_actions(value, sub, add, TEXT_SIZE)
}

fn sample_colors<'a, Message: 'a + Clone>(
    samples: impl IntoIterator<Item = iced::Color>,
    on_press: impl Fn(String) -> Message + 'a,
    current: Option<Color>,
) -> impl Widget<Message> + 'a {
    crate::utils::sample_colors(samples, on_press, current, 24)
}

fn captured_label<'a>(key: &KeyPress) -> impl Widget<SettingsMessage> + 'a {
    let label = if key.is_modifier() {
        key.modifiers.map(|modifier| format!("{modifier} + ..."))
    } else {
        Some(key.label())
    };

    let content = label.map(|label| mono(label).size(TEXT_SIZE));

    let content = container(content)
        .padding([4, 10])
        .style(|theme| {
            let default = theme::container::bordered(theme);
            let border = default.border.width(1.5);

            container::Style { border, ..default }
        })
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center);

    content
}

fn filter_slider<'a, Message: 'a + Clone>(
    lbl: &'a str,
    range: std::ops::RangeInclusive<f64>,
    value: f64,
    on_change: impl Fn(f64) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let label = label(lbl, None);

    let slider = bipolar_slider(range, value, on_change)
        .step(0.05)
        .shift_step(0.1)
        .width(SLIDER_WIDTH);

    let value = sized_medium(format!("{:.01}", value), TEXT_SIZE / RATIO).width(24);

    let slider = row!(slider, value)
        .spacing(SLIDER_SPACING)
        .align_y(Vertical::Center);

    row!(label, space::horizontal(), slider).align_y(Vertical::Center)
}
