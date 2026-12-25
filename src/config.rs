use crate::theme::Theme;
use crate::utils::icons;
use core::variants;
use devutils::source::SourceSet;
use iced::Color;
pub use keys::KeyStore;
use serde::{Deserialize, Serialize, de, ser};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
pub use subtitles::SubtitleDescription;

mod keys;

pub fn se_color<S: ser::Serializer>(color: &Color, s: S) -> Result<S::Ok, S::Error> {
    let color = color.to_string();

    s.serialize_str(&color)
}

pub fn de_color<'de, D: de::Deserializer<'de>>(d: D) -> Result<Color, D::Error> {
    use de::Visitor;

    struct ColorVisitor;

    impl<'de> Visitor<'de> for ColorVisitor {
        type Value = Color;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            write!(formatter, "a valid Color string")
        }

        fn visit_str<E>(self, v: &str) -> Result<Self::Value, E>
        where
            E: de::Error,
        {
            v.parse::<Color>().map_err(|error| de::Error::custom(error))
        }
    }

    d.deserialize_str(ColorVisitor)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct VideoFilters {
    pub brightness: f64,
    pub contrast: f64,
    pub hue: f64,
    pub saturation: f64,
    pub gamma: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default = "VideoSettings::defaults", rename = "Player")]
pub struct VideoSettings {
    pub thumbnail_interval: u32,
    pub volume: f64,
    pub speed: f64,
    pub volume_change_amt: f64,
    pub seek_change_amt: f64,
    pub seek_shift_change_amt: f64,
    pub speed_change_amt: f64,
    pub show_subtitles: bool,
    pub muted: bool,
    /// Whether a loaded video automatically starts playing
    pub auto_start: bool,
    /// Whether the next video in a playlist is automatically loaded and played.
    pub auto_next: bool,
    /// The percentage at which a video is considered as 'watched'.
    pub completion_point: f64,
    /// The percentage watch time at which a video is considered 'watched'.
    pub completion_watch_time: f64,

    pub subtitles: SubtitleDescription,

    pub filters: VideoFilters,

    pub comment_span: u64,
}

impl VideoSettings {
    fn defaults() -> Self {
        Self {
            thumbnail_interval: 10,
            volume: 1.0,
            speed: 1.0,
            volume_change_amt: 0.05,
            seek_change_amt: 5.0,
            seek_shift_change_amt: 10.0,
            speed_change_amt: 0.1,
            show_subtitles: true,
            muted: false,
            auto_start: true,
            auto_next: true,
            completion_point: 0.95,
            completion_watch_time: 0.75,
            subtitles: SubtitleDescription::defaults(),
            filters: VideoFilters {
                brightness: 0.00,
                contrast: 1.0,
                hue: 0.0,
                saturation: 1.0,
                gamma: 1.0,
            },
            comment_span: 90,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default = "GeneralSettings::defaults", rename = "General")]
pub struct GeneralSettings {
    pub layout: Layout,
    pub refresh_interval: Duration,
    pub recents_limit: Option<i32>,
    pub search_limit: Option<i32>,
    #[serde(default, skip_serializing_if = "Theme::is_custom")]
    pub theme: Theme,
    #[serde(skip)]
    pub themes: Vec<Theme>,
    pub scan_discoverer: bool,
    pub auth_token: String,
    pub movie_depth: u8,
    pub fetching_interval: Duration,
    pub restore_deleted: bool,
    pub preferred_subtitle_codec: Option<String>,
    pub preferred_audio_codec: Option<String>,
    pub tmdb_rating: bool,
    pub default_source: SourceSet,
    pub show_dirs: bool,
    #[serde(skip)]
    pub config_dir: Option<PathBuf>,
}

impl GeneralSettings {
    fn defaults() -> Self {
        Self {
            layout: Layout::default(),
            refresh_interval: Duration::from_secs(600),
            theme: Theme::default(),
            themes: vec![],
            recents_limit: Some(5),
            search_limit: Some(5),
            scan_discoverer: true,
            auth_token: String::default(),
            movie_depth: 2,
            fetching_interval: Duration::from_secs(300),
            restore_deleted: true,
            preferred_subtitle_codec: Some("en".into()),
            preferred_audio_codec: Some("en".into()),
            tmdb_rating: true,
            default_source: SourceSet::Tmdb,
            show_dirs: false,
            config_dir: None,
        }
    }

    fn debug_defaults() -> Self {
        Self {
            layout: Layout::default(),
            refresh_interval: Duration::from_secs(120),
            theme: Theme::default(),
            themes: vec![],
            recents_limit: Some(5),
            search_limit: Some(5),
            scan_discoverer: false,
            auth_token: String::default(),
            movie_depth: 0,
            fetching_interval: Duration::from_secs(30),
            restore_deleted: true,
            preferred_subtitle_codec: Some("en".into()),
            preferred_audio_codec: Some("en".into()),
            tmdb_rating: true,
            default_source: SourceSet::Tmdb,
            show_dirs: true,
            config_dir: Some(PathBuf::from(Config::DEV_PATH)),
        }
    }

    fn load_themes(&mut self, theme: Option<Theme>) {
        if let Some(theme) = theme {
            self.theme = theme;
        }

        self.themes = self.theme.all();
    }

    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    pub fn config_dir(&self) -> Option<PathBuf> {
        self.config_dir
            .as_ref()?
            .canonicalize()
            .inspect_err(|error| {
                let error = error.to_string();
                tracing::error!(error);
            })
            .ok()
    }

    pub fn config_path(&self) -> Option<PathBuf> {
        let path = self
            .config_dir
            .as_ref()
            .map(|dir| dir.join(Config::CONFIG_PATH))?;

        match path.canonicalize() {
            Ok(path) => Some(path),
            Err(error) => {
                let error = error.to_string();
                tracing::error!(error);
                Some(path)
            }
        }
    }

    pub fn log_path(&self) -> Option<PathBuf> {
        let path = self
            .config_dir
            .as_ref()
            .map(|dir| dir.join(Config::LOG_FILE))?;

        match path.canonicalize() {
            Ok(path) => Some(path),
            Err(error) => {
                let error = error.to_string();
                tracing::error!(error);
                Some(path)
            }
        }
    }

    pub fn db_path(&self) -> PathBuf {
        self.config_dir
            .as_ref()
            .map(|dir| dir.join("kino.db"))
            .unwrap_or_else(|| [Config::DEV_PATH, "kino.db"].iter().collect())
    }

    pub fn images_path(&self) -> PathBuf {
        self.config_dir
            .as_ref()
            .map(|dir| dir.join("images"))
            .unwrap_or_else(|| [Config::DEV_PATH, "images"].iter().collect())
    }

    pub fn theme_ref(&self) -> &Theme {
        &self.theme
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(default = "Config::defaults")]
pub struct Config {
    pub video: VideoSettings,
    pub general: GeneralSettings,
    #[serde(rename = "keybindings", skip_serializing)]
    pub keystore: KeyStore,
    #[serde(skip)]
    pub span_writer: Option<tracing_appender::non_blocking::WorkerGuard>,
}

impl Clone for Config {
    fn clone(&self) -> Self {
        let Config {
            video,
            general,
            keystore,
            span_writer: _writer,
        } = self;

        Self {
            video: video.clone(),
            general: general.clone(),
            keystore: keystore.clone(),
            span_writer: None,
        }
    }
}

impl Config {
    const CONFIG_PATH: &str = "config.toml";
    const THEME_PATH: &str = "theme.toml";
    const BINDINGS_PATH: &str = "keybindings.toml";
    const LOG_FILE: &str = "kino.log";
    const DEV_PATH: &str = ".dev";

    pub fn load_bindings(path: impl AsRef<Path>) -> Option<KeyStore> {
        let bindings = std::fs::read_to_string(path).ok()?;

        toml::from_str::<KeyStore>(&bindings).ok()
    }

    pub fn load_theme(path: impl AsRef<Path>) -> Option<Theme> {
        let theme = std::fs::read_to_string(path).ok()?;

        toml::from_str::<crate::theme::Custom>(&theme)
            .ok()
            .map(|custom| custom.into())
    }

    pub fn load() -> (Self, Vec<String>) {
        use directories::ProjectDirs;

        let project = ProjectDirs::from("", "", "kino").expect("Cannot create project directory");
        let config_dir = project.config_local_dir();
        let images = config_dir.join("images");

        std::fs::create_dir_all(images).expect("Cannot create project directory structure");

        Self::load_path(config_dir)
    }

    fn load_path(config_dir: impl AsRef<Path>) -> (Self, Vec<String>) {
        tracing::debug!("Loading Config");
        let config_dir = config_dir.as_ref();
        let mut errors = Vec::with_capacity(3);

        let config_path = config_dir.join(Self::CONFIG_PATH);

        let theme = config_dir.join(Self::THEME_PATH);
        let theme = Self::load_theme(theme);

        let bindings = config_dir.join(Self::BINDINGS_PATH);
        let bindings = Self::load_bindings(bindings);

        tracing::debug!("Reading config contents");
        let config = match std::fs::read_to_string(config_path).map_err(|error| error.kind()) {
            Ok(config) => config,
            Err(std::io::ErrorKind::NotFound) => {
                return (Config::defaults().prep(config_dir, theme, bindings), errors);
            }
            Err(error) => {
                errors.push(format!("Config file reading error.\n{error}"));

                return (Config::defaults().prep(config_dir, theme, bindings), errors);
            }
        };

        match toml::from_str::<Config>(&config) {
            Ok(config) => (config.prep(config_dir, theme, bindings), errors),
            Err(error) => {
                errors.push(format!("Config file loading error.\n{error}"));

                (Config::defaults().prep(config_dir, theme, bindings), errors)
            }
        }
    }

    fn prep(
        mut self,
        dir: impl AsRef<Path>,
        theme: Option<Theme>,
        bindings: Option<KeyStore>,
    ) -> Self {
        use std::fs::OpenOptions;
        use tracing_subscriber::EnvFilter;

        tracing::debug!("preping config");
        let dir = dir.as_ref();
        let log = dir.join(Self::LOG_FILE);

        self.general.config_dir = Some(dir.to_path_buf());
        self.general.load_themes(theme);
        if let Some(bindings) = bindings {
            self.keystore = bindings;
        }

        match OpenOptions::new().append(true).create(true).open(log) {
            Ok(log) => {
                let (non_blocking, writer_guard) = tracing_appender::non_blocking(log);
                let filter = EnvFilter::new("error,kino=debug");

                self.span_writer = Some(writer_guard);

                tracing_subscriber::fmt()
                    .with_writer(non_blocking)
                    .with_ansi(false)
                    .with_env_filter(filter)
                    .init();
            }
            Err(error) => {
                tracing::error!("Error opening log file: \n{error}");
            }
        };

        self
    }

    fn save_bindings(&self, config_dir: &Path) -> Result<(), String> {
        if self.keystore.is_defaults() {
            return Ok(());
        }

        let bindings = toml_string(&self.keystore).map_err(|error| error.to_string())?;
        let path = config_dir.join(Self::BINDINGS_PATH);

        std::fs::write(path, bindings).map_err(|error| error.to_string())
    }

    fn save_theme(&self, config_dir: &Path) -> Result<(), String> {
        let Some(custom) = self.general.theme.custom() else {
            return Ok(());
        };

        let theme = toml_string(&custom).map_err(|error| error.to_string())?;

        let path = config_dir.join(Self::THEME_PATH);

        std::fs::write(path, theme).map_err(|error| error.to_string())
    }

    fn save_path(&self, config_dir: impl AsRef<Path>) -> Result<(), String> {
        let config_dir = config_dir.as_ref();

        self.save_theme(config_dir)?;
        self.save_bindings(config_dir)?;

        let path = config_dir.join(Self::CONFIG_PATH);

        let config = toml_string(self).map_err(|error| error.to_string())?;

        std::fs::write(path, config).map_err(|error| error.to_string())
    }

    pub fn save(&self) -> Result<(), String> {
        match &self.general.config_dir {
            Some(dir) => self.save_path(dir),
            None => self.save_path(Self::DEV_PATH),
        }
    }

    pub fn defaults() -> Self {
        Self {
            video: VideoSettings::defaults(),
            general: GeneralSettings::defaults(),
            keystore: KeyStore::defaults(),
            span_writer: None,
        }
    }

    pub fn dev() -> Self {
        tracing::debug!("Loading dev config");
        let new = Self {
            general: GeneralSettings::debug_defaults(),
            video: VideoSettings::defaults(),
            keystore: KeyStore::defaults(),
            span_writer: None,
        };

        new.prep(Self::DEV_PATH, None, None)
    }

    pub fn theme(&self) -> Theme {
        self.general.theme.clone()
    }

    pub fn theme_ref(&self) -> &Theme {
        self.general.theme_ref()
    }

    pub fn layout(&self) -> Layout {
        self.general.layout
    }

    pub fn refresh_interval(&self) -> Duration {
        self.general.refresh_interval
    }

    pub fn search_limit(&self) -> Option<i32> {
        self.general.search_limit
    }

    pub fn config_dir(&self) -> Option<PathBuf> {
        self.general.config_dir()
    }

    pub fn config_path(&self) -> Option<PathBuf> {
        self.general.config_path()
    }

    pub fn log_path(&self) -> Option<PathBuf> {
        self.general.log_path()
    }

    pub fn db_path(&self) -> PathBuf {
        self.general.db_path()
    }

    pub fn images_path(&self) -> PathBuf {
        self.general.images_path()
    }

    pub fn fetching_interval(&self) -> Duration {
        self.general.fetching_interval
    }

    pub fn tmdb_auth(&self) -> String {
        self.general.auth_token.clone()
    }
}

mod subtitles {
    use super::{de_color, se_color};
    use crate::utils::typo::DEFAULT_SUBTITLE_FONT_NAME;
    use iced::{Color, color};
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Clone, Serialize, Deserialize)]
    #[serde(default = "SubtitleDescription::defaults")]
    pub struct SubtitleDescription {
        pub size: u32,
        #[serde(serialize_with = "se_color", deserialize_with = "de_color")]
        pub color: Color,
        pub font: String,
        #[serde(serialize_with = "se_color", deserialize_with = "de_color")]
        pub background_color: Color,
    }

    impl SubtitleDescription {
        pub(super) fn defaults() -> Self {
            Self {
                size: 20,
                color: color!(0xff8243),
                font: DEFAULT_SUBTITLE_FONT_NAME.to_owned(),
                background_color: Color::BLACK.scale_alpha(0.69),
            }
        }
    }
}

#[derive(Clone, Debug, Copy)]
pub enum Screen {
    Home,
    Player,
    Settings,
    // Log,
}

variants! {
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
    pub enum Layout {
        #[default]
        Grid,
        List,
        Compact,
    }

}

impl Layout {
    pub fn icon(&self) -> char {
        match self {
            Self::Grid => icons::GRID,
            Self::List => icons::LIST,
            Self::Compact => icons::COMPACT_LIST,
        }
    }
}

impl std::fmt::Display for Layout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Self::Grid => "Grid",
                Self::List => "List",
                Self::Compact => "Compact list",
            }
        )
    }
}

variants! {
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
    pub enum HomeAction {
        Back,
        Forward,
        LayoutToggle,
        SettingsOpen,
        RefreshContent,
        /// Refreshes both content and the side menu
        #[serde(rename = "RefreshAll")]
        Refresh,
        SearchToggle,
        WishNew,
        SelectionStart,
        CloseModal,
    }
}

impl HomeAction {
    pub fn label(&self) -> &str {
        match self {
            Self::Back => "Back",
            Self::Forward => "Forward",
            Self::SearchToggle => "Search",
            Self::SettingsOpen => "Open settings",
            Self::RefreshContent => "Refresh page",
            Self::Refresh => "Refresh everything",
            Self::LayoutToggle => "Switch layout",
            Self::SelectionStart => "New playlist",
            Self::WishNew => "Add to wishlist",
            Self::CloseModal => "Close dialog",
        }
    }

    pub fn hint(&self) -> Option<&str> {
        match self {
            Self::RefreshContent => Some("Reloads what's on screen"),
            Self::Refresh => Some("Also reloads the collections in the sidebar"),
            Self::LayoutToggle => Some("Cycles through grid, list and compact"),
            Self::SelectionStart => Some("Click media to add it, in the order you want it played"),
            Self::WishNew => Some("Opens the wishlist with a new entry ready"),
            Self::SearchToggle => Some("Search for media"),
            _ => None,
        }
    }
}

impl std::fmt::Display for HomeAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label())
    }
}

variants! {
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
    pub enum PlayerAction {
        PlayToggle,
        PlayNext,
        PlayPrevious,
        FullscreenToggle,
        SeekBack,
        SeekBackShift,
        SeekFront,
        SeekFrontShift,
        VolumeIncrease,
        VolumeDecrease,
        MuteToggle,
        SpeedIncrease,
        SpeedDecrease,
        SpeedReset,
        SubtitlesToggle,
        VideoConfig,
        VideoComment,
        PlaylistToggle,
        VideoCommentNew,
        #[serde(rename = "CollectionAdd")]
        Add,
        CloseView,
        Back,
        /// Used for either exiting fullscreen or closing modal windows
        Exit,
    }

}

impl PlayerAction {
    pub fn label(&self) -> &str {
        match self {
            Self::PlayToggle => "Play / pause",
            Self::PlayNext => "Next video",
            Self::PlayPrevious => "Previous video",
            Self::FullscreenToggle => "Fullscreen",
            Self::SeekBack => "Seek back",
            Self::SeekFront => "Seek front",
            Self::SeekFrontShift => "Long seek front",
            Self::SeekBackShift => "Long seek back",
            Self::VolumeIncrease => "Volume up",
            Self::VolumeDecrease => "Volume down",
            Self::MuteToggle => "Mute",
            Self::SpeedReset => "Normal speed",
            Self::SpeedIncrease => "Faster",
            Self::SpeedDecrease => "Slower",
            Self::SubtitlesToggle => "Subtitles",
            Self::VideoComment => "Comments",
            Self::VideoCommentNew => "New comment",
            Self::PlaylistToggle => "Playlist",
            Self::VideoConfig => "Player settings",
            Self::Add => "Add to collection",
            Self::CloseView => "Close dialog",
            Self::Exit => "Exit fullscreen or close",
            Self::Back => "Leave player",
        }
    }

    pub fn hint(&self) -> Option<&str> {
        match self {
            Self::SeekBack | Self::SeekFront => Some("By the seek step in Player settings"),
            Self::SeekBackShift | Self::SeekFrontShift => {
                Some("By the long seek step in Player settings")
            }
            Self::SpeedIncrease | Self::SpeedDecrease => {
                Some("By the speed step in Player settings")
            }
            Self::VideoComment => Some("Shows or hides the comments panel"),
            Self::VideoCommentNew => Some("Starts a comment at the current time"),
            Self::PlaylistToggle => Some("Shows or hides the playlist"),
            Self::Exit => Some("Closes an open dialog or panel first, otherwise leaves fullscreen"),
            Self::Back => Some("Returns to the library"),
            _ => None,
        }
    }
}

impl std::fmt::Display for PlayerAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label())
    }
}

variants! {

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
    pub enum SettingsAction {
        Up,
        Down,
        Cancel,
        Search,
    }
}

impl SettingsAction {
    pub fn label(&self) -> &str {
        match self {
            Self::Up => "Previous section",
            Self::Down => "Next section",
            Self::Cancel => "Discard and close",
            Self::Search => "Search",
        }
    }
}

impl std::fmt::Display for SettingsAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label())
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Action {
    Home(HomeAction),
    Player(PlayerAction),
    Settings(SettingsAction),
}

impl From<PlayerAction> for Action {
    fn from(value: PlayerAction) -> Self {
        Self::Player(value)
    }
}

impl From<HomeAction> for Action {
    fn from(value: HomeAction) -> Self {
        Self::Home(value)
    }
}

impl From<SettingsAction> for Action {
    fn from(value: SettingsAction) -> Self {
        Self::Settings(value)
    }
}

fn toml_string<T: serde::ser::Serialize>(value: &T) -> Result<String, toml::ser::Error> {
    toml::to_string_pretty(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_load_save() -> Result<(), String> {
        let path = format!(
            "{}{}resources{}docs",
            env!("CARGO_MANIFEST_DIR"),
            std::path::MAIN_SEPARATOR,
            std::path::MAIN_SEPARATOR
        );
        println!("{path}");
        let (config, errors) = Config::load_path(&path);
        assert!(errors.is_empty());
        // println!("{errors:#?}");

        config.save_path(path)
    }
}
