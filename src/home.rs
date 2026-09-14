use crate::theme::{self, Theme};
use crate::{Element, Widget};
use core::variants;
use iced::{
    Length, Padding, Subscription, Task,
    alignment::{Horizontal, Vertical},
    time::{Duration, Instant},
    widget::{
        self, bottom, button, center, column, container, grid, operation, pick_list, popover, row,
        rule, scrollable, space, stack, text, text_editor, text_input,
    },
    window,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

mod collection;
mod collections;
mod directory;
mod draws;
mod episode;
mod movie;
mod movies;
mod pages;
mod season;
mod series;
pub mod shared;
mod shows;
mod wishlist;

use crate::app::{
    EpisodeUpdate, FetchPath, MediaUpdateKind, MovieUpdate, SeasonUpdate, ShowUpdate,
};
use devutils::source::SourceSet;
use draws::*;
use registry::models::{
    Audio, AudioId, Collection, CollectionId, CollectionView, Directory, DirectoryId, Episode,
    EpisodeId, Media, MediaType, Movie, MovieId, Season, SeasonId, Show, ShowId, SimpleCollection,
    Subtitle, SubtitleId, VideoInfo, VideoInfoId, Wish, WishId, WishKind,
    collection::{
        ItemId, Items,
        triggers::{self, Comparison, DeleteId, DeleteTrigger, InsertId, InsertTrigger, Logic},
    },
    media, wish,
};
use registry::{
    filter::{self, Filter, SearchFilter},
    sort::{Sort, SortKind},
};

use crate::app::{FetchId, Message, WishMessage};
use crate::config::{HomeAction, Layout};
use crate::utils::{Scroll, empty, icons, icons::*, picklist_handle, scroll_to, tooltip, typo::*};

use collection::{CollectionMessage, CollectionPage};
use collections::{Collections, CollectionsMessage};
use directory::{DirectoryMessage, DirectoryPage};
pub use episode::{EpisodeItem, EpisodeItemTask};
use episode::{EpisodePage, EpisodePageMessage};
pub use movie::{MovieItem, MovieItemTask};
use movie::{MoviePage, MoviePageMessage};
use movies::{Movies, MoviesMessage};
use pages::{Page, PageKind};
pub use season::{SeasonItem, SeasonItemTask};
use season::{SeasonPage, SeasonPageMessage};
pub use series::{ShowItem, ShowItemTask};
use series::{ShowPage, ShowPageMessage};
use shared::{CollectionTask, CollectionThumbnail, Icon, SearchView, ThumbnailTaskKind};
use shows::{TvShows, TvShowsMessage};
use widgets::{marquee, modal, throbber};
pub use wishlist::WishThumbnailTask;
use wishlist::{WishThumbnail, Wishlist, WishlistMessage};

const SIDE_ICON_SPACING: f32 = 8.0;

#[derive(Debug, Clone)]
pub enum FilterMessage {
    Mode,
    Clear,
    ProgressKind(filter::ProgressKind),
    ProgressComp,
    RatingKind(filter::RatingKind),
    RatingComp,
    CommentsNum(String),
    CommentsComp,
    ReleaseYear(String),
    ReleaseComp,
    DurationHours(String),
    DurationMinutes(String),
    DurationComp,
}

#[derive(Debug, Clone, Copy)]
pub enum SortMessage {
    AddSort(SortKind),
    RemoveSort(SortKind),
    ReverseSort(SortKind),
    Clear,
    ToggleReverse,
}

#[derive(Debug, Clone)]
pub enum ConfigMessage {
    Name(String),
    Description(text_editor::Action),
    View(CollectionView),
    Icon(Icon),
    Save,
}

#[derive(Debug, Clone)]
pub struct CollectionConfig {
    id: Option<CollectionId>,
    name: String,
    empty_name: bool,
    description: text_editor::Content,
    icon: Icon,
    view: CollectionView,
    theme: Option<u32>,
    name_input: widget::Id,
}

impl CollectionConfig {
    pub fn update(&mut self, collection: &mut Collection) {
        let Self {
            id: _id,
            name,
            description,
            icon,
            view,
            theme,
            name_input: _text_input,
            empty_name: _empty_name,
        } = self;

        collection.name = name.clone();
        let description = description.text();
        if description.is_empty() {
            collection.description = None;
        } else {
            collection.description = Some(description);
        }
        collection.icon = Some(icon.to_u32());
        collection.theme = *theme;
        collection.view = *view;
    }

    pub fn from_collection(collection: &Collection) -> (Self, widget::Id) {
        let description =
            text_editor::Content::with_text(collection.description.as_deref().unwrap_or_default());

        let name_input = widget::Id::unique();

        (
            Self {
                id: Some(collection.id),
                name: collection.name.clone(),
                empty_name: collection.name.is_empty(),
                description,
                view: collection.view,
                icon: Icon::new(collection.icon),
                theme: collection.theme,
                name_input: name_input.clone(),
            },
            name_input,
        )
    }

    pub fn new() -> (Self, widget::Id) {
        let name_input = widget::Id::unique();

        (
            Self {
                id: None,
                name: String::new(),
                empty_name: true,
                description: text_editor::Content::new(),
                icon: Icon::new(None),
                view: CollectionView::Shown,
                theme: None,
                name_input: name_input.clone(),
            },
            name_input,
        )
    }
}

#[derive(Debug)]
pub struct SearchState {
    items: Vec<SearchView>,
    search: String,
    last_edit: Option<Instant>,
    filter: Option<SearchFilter>,
    text_input: widget::Id,
}

#[derive(Debug, Clone)]
pub enum SearchMessage {
    Load,
    Search(String),
    Searching,
    ClearFilter,
}

#[derive(Debug, Clone)]
pub struct CollectionAddState {
    item: ItemId,
    initial: HashSet<CollectionId>,
    selected: HashSet<CollectionId>,
}

#[derive(Debug, Clone)]
pub enum CollectionAddMessage {
    Toggle(bool, CollectionId),
    Save,
}

#[derive(Debug, Clone)]
pub enum LogicMessage {
    Name(String),
    NameComp(bool),
    Synopsis(String),
    SynopsisComp(bool),
    Tags(String),
    TagsComp(bool),
    Dir(String),
    DirComp(bool),
    Last(String),
    LastComp(Comparison),
    Duration(String),
    DurationComp(Comparison),
    Progress(String),
    ProgressComp(Comparison),
    Watch(String),
    WatchComp(Comparison),
    Release(String),
    ReleaseComp(Comparison),
    Rating(String),
    RatingComp(Comparison),
    Comment(String),
    CommentComp(Comparison),
}

#[derive(Debug, Clone)]
pub enum TriggerMessage {
    Save,
    GenerateDelete(InsertId),
    ToggleExpandInsert(InsertId, bool),
    ToggleExpandDelete(DeleteId, bool),
    Tab,
    AddInsert,
    AddDelete,
    DuplicateInsert(InsertId),
    DuplicateDelete(DeleteId),
    RemoveInsert(InsertId),
    RemoveDelete(DeleteId),
    NameInsert(InsertId, String),
    NameDelete(DeleteId, String),
    MediaInsert(InsertId, triggers::Media),
    MediaDelete(DeleteId, triggers::Media),
    ROEInsert(InsertId, bool),
    ROEDelete(DeleteId, bool),
    ToggleROEInsert(InsertId),
    ToggleROEDelete(DeleteId),
    LogicInsert(InsertId, LogicMessage),
    LogicDelete(DeleteId, LogicMessage),
}

#[derive(Debug, Clone)]
pub enum SelectionMessage {
    Select(ItemId),
    Cancel,
    Play,
}

#[derive(Debug, Clone)]
pub enum WishViewMessage {
    Name(String),
    Kind(WishKindSelection),
    Source(SourceSet),
    Season(String),
    Episode(String),
    SourceId(String),
    Save,
}

variants! {
#[derive(Debug, Clone, Copy, PartialEq)]
    pub enum WishKindSelection {
        Movie,
        Show,
        Season,
        Episode,
    }
}

#[derive(Debug, Clone)]
pub enum MovieEditMessage {
    Name(String),
    Overview(text_editor::Action),
    Rating(String),
    Video(VideoInfoId),
    Audio(AudioId),
    Subtitle(SubtitleId),
    Directory(DirectoryId),
    SubDelete(SubtitleId),
    Source(SourceSet),
    SourceId(String),
    MarkWatched(bool),
    Poster(Option<PathBuf>),
    Backdrop(Option<PathBuf>),
    PickPoster,
    PickBackdrop,
    Refetch,
    Remove,
    Archive(bool),
    VideoExpanded(bool),
    AudioExpanded(bool),
    SubsExpanded(bool),
    DirExpanded(bool),
    PickPath,
    Path(Option<PathBuf>),
    Save,
}

#[derive(Debug, Clone)]
pub enum ShowEditMessage {
    Name(String),
    Overview(text_editor::Action),
    Rating(String),
    Directory(DirectoryId),
    Source(SourceSet),
    SourceId(String),
    MarkWatched(bool),
    Poster(Option<PathBuf>),
    Backdrop(Option<PathBuf>),
    PickPoster,
    PickBackdrop,
    Refetch,
    Remove,
    Archive(bool),
    DirExpanded(bool),
    PickPath,
    Path(Option<PathBuf>),
    Save,
}

#[derive(Debug, Clone)]
pub enum SeasonEditMessage {
    Name(String),
    Overview(text_editor::Action),
    Rating(String),
    SourceId(String),
    MarkWatched(bool),
    Poster(Option<PathBuf>),
    PickPoster,
    Refetch,
    Remove,
    Archive(bool),
    PickPath,
    Path(Option<PathBuf>),
    Save,
}

#[derive(Debug, Clone)]
pub enum EpisodeEditMessage {
    Name(String),
    Overview(text_editor::Action),
    Rating(String),
    Video(VideoInfoId),
    Audio(AudioId),
    Subtitle(SubtitleId),
    SubDelete(SubtitleId),
    SourceId(String),
    MarkWatched(bool),
    Poster(Option<PathBuf>),
    PickPoster,
    Refetch,
    Remove,
    Archive(bool),
    VideoExpanded(bool),
    AudioExpanded(bool),
    SubsExpanded(bool),
    PickPath,
    Path(Option<PathBuf>),
    Save,
}

#[derive(Debug, Clone)]
pub struct WishNewState {
    id: Option<WishId>,
    name: String,
    season: String,
    season_num: Option<u16>,
    episode: String,
    episode_num: Option<u16>,
    pub kind: WishKindSelection,
    pub name_input: widget::Id,
    pub season_input: widget::Id,
    pub episode_input: widget::Id,
    pub source: SourceSet,
    pub source_id: String,
}

impl WishNewState {
    fn new(source: SourceSet) -> (Self, widget::Id) {
        let name = widget::Id::unique();

        (
            Self {
                id: None,
                name: String::default(),
                season: String::default(),
                episode: String::default(),
                season_num: None,
                episode_num: None,
                kind: WishKindSelection::Movie,
                name_input: name.clone(),
                season_input: widget::Id::unique(),
                episode_input: widget::Id::unique(),
                source,
                source_id: String::default(),
            },
            name,
        )
    }

    fn edit(wish: &Wish) -> (Self, widget::Id) {
        let name_input = widget::Id::unique();

        let source = SourceSet::from_str(&wish.source);
        let (kind, season_num, episode_num) = match &wish.kind {
            wish::WishKind::Movie { .. } => (WishKindSelection::Movie, None, None),
            wish::WishKind::Show { .. } => (WishKindSelection::Show, None, None),
            wish::WishKind::Season { number, .. } => {
                (WishKindSelection::Season, Some(*number), None)
            }
            wish::WishKind::Episode { season, number, .. } => {
                (WishKindSelection::Episode, Some(*season), Some(*number))
            }
        };

        let season = season_num.map(|num| num.to_string()).unwrap_or_default();
        let episode = episode_num.map(|num| num.to_string()).unwrap_or_default();

        (
            Self {
                id: Some(wish.id),
                name: wish.name.clone(),
                season,
                episode,
                season_num,
                episode_num,
                kind,
                name_input: name_input.clone(),
                season_input: widget::Id::unique(),
                episode_input: widget::Id::unique(),
                source,
                source_id: String::default(),
            },
            name_input,
        )
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn season(&self) -> &str {
        &self.season
    }

    pub fn episode(&self) -> &str {
        &self.episode
    }

    pub fn invalid_name(&self) -> bool {
        self.name.trim().is_empty()
    }

    pub fn invalid_episode(&self) -> bool {
        self.episode_num.is_none() || self.episode.trim().is_empty()
    }

    pub fn invalid_season(&self) -> bool {
        self.season_num.is_none() || self.season.trim().is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct MovieEditState {
    id: MovieId,
    name: String,
    placeholder: String,
    overview: text_editor::Content,
    ratings: String,
    selected_video: Option<VideoInfoId>,
    selected_audio: Option<AudioId>,
    selected_sub: Option<SubtitleId>,
    source: SourceSet,
    source_id: String,
    watched: bool,
    poster: Option<PathBuf>,
    backdrop: Option<PathBuf>,
    archive: bool,
    // dvas
    expands: u8,
    path: PathBuf,
    dir: DirectoryId,
}

impl MovieEditState {
    fn new(movie: &Movie) -> Self {
        let path = PathBuf::from(&movie.path);

        Self {
            id: movie.id,
            name: movie.name().to_owned(),
            placeholder: movie.name().to_owned(),
            overview: text_editor::Content::with_text(movie.synopsis()),
            ratings: movie
                .rating()
                .map(|rating| format!("{rating:.2}"))
                .unwrap_or("0.0".to_owned()),
            selected_video: movie.video_id,
            selected_audio: movie.audio_id,
            selected_sub: movie.subtitle_id,
            source: SourceSet::from_str(movie.source()),
            source_id: String::default(),
            watched: false,
            poster: None,
            backdrop: None,
            archive: matches!(movie.status, media::Status::Archived),
            expands: 7,
            path,
            dir: movie.directory,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn invalid_name(&self) -> bool {
        self.name.trim().is_empty()
    }

    fn get_expand(&self, bit: u8) -> bool {
        let value = (self.expands >> bit) & 1;
        value != 0
    }

    fn set_expand(&mut self, bit: u8, value: bool) {
        let value = value as u8;
        self.expands = (self.expands & !(1 << bit)) | (value << bit);
    }

    pub fn expanded_video(&self) -> bool {
        self.get_expand(2)
    }

    pub fn video_expand(&mut self, expand: bool) {
        self.set_expand(2, expand);
    }

    pub fn expanded_audio(&self) -> bool {
        self.get_expand(1)
    }

    pub fn audio_expand(&mut self, expand: bool) {
        self.set_expand(1, expand);
    }

    pub fn expanded_subs(&self) -> bool {
        self.get_expand(0)
    }

    pub fn subs_expand(&mut self, expand: bool) {
        self.set_expand(0, expand);
    }

    pub fn expanded_dirs(&self) -> bool {
        self.get_expand(3)
    }

    pub fn dirs_expand(&mut self, expand: bool) {
        self.set_expand(3, expand);
    }
}

#[derive(Debug, Clone)]
pub struct ShowEditState {
    id: ShowId,
    name: String,
    placeholder: String,
    overview: text_editor::Content,
    ratings: String,
    source: SourceSet,
    source_id: String,
    watched: bool,
    poster: Option<PathBuf>,
    backdrop: Option<PathBuf>,
    archive: bool,
    path: PathBuf,
    dir: DirectoryId,
    dirs_expanded: bool,
}

impl ShowEditState {
    fn new(show: &Show) -> Self {
        let path = PathBuf::from(&show.path);

        Self {
            id: show.id,
            name: show.name().to_owned(),
            placeholder: show.name().to_owned(),
            overview: text_editor::Content::with_text(show.synopsis()),
            ratings: show
                .rating()
                .map(|rating| format!("{rating:.2}"))
                .unwrap_or("0.0".to_owned()),
            source: SourceSet::from_str(show.source()),
            source_id: String::default(),
            watched: false,
            poster: None,
            backdrop: None,
            archive: matches!(show.status, media::Status::Archived),
            path,
            dir: show.directory,
            dirs_expanded: false,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn invalid_name(&self) -> bool {
        self.name.trim().is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct SeasonEditState {
    id: SeasonId,
    name: String,
    placeholder: String,
    overview: text_editor::Content,
    ratings: String,
    source: SourceSet,
    source_id: String,
    watched: bool,
    poster: Option<PathBuf>,
    archive: bool,
    path: PathBuf,
    dir: PathBuf,
}

impl SeasonEditState {
    fn new(season: &Season, dir: PathBuf) -> Self {
        let path = PathBuf::from(&season.path);

        Self {
            id: season.id,
            name: season.name().to_owned(),
            placeholder: season.name().to_owned(),
            overview: text_editor::Content::with_text(season.synopsis()),
            ratings: season
                .rating()
                .map(|rating| format!("{rating:.2}"))
                .unwrap_or("0.0".to_owned()),
            source: SourceSet::from_str(season.source()),
            source_id: String::default(),
            watched: false,
            poster: None,
            archive: matches!(season.status, media::Status::Archived),
            path,
            dir,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn invalid_name(&self) -> bool {
        self.name.trim().is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct EpisodeEditState {
    id: EpisodeId,
    name: String,
    placeholder: String,
    overview: text_editor::Content,
    ratings: String,
    selected_video: Option<VideoInfoId>,
    selected_audio: Option<AudioId>,
    selected_sub: Option<SubtitleId>,
    source: SourceSet,
    source_id: String,
    watched: bool,
    poster: Option<PathBuf>,
    archive: bool,

    // vas
    expands: u8,
    path: PathBuf,
    dir: PathBuf,
}

impl EpisodeEditState {
    fn new(episode: &Episode, dir: PathBuf) -> Self {
        let path = PathBuf::from(&episode.path);

        Self {
            id: episode.id,
            name: episode.name().to_owned(),
            placeholder: episode.name().to_owned(),
            overview: text_editor::Content::with_text(episode.synopsis()),
            ratings: episode
                .rating()
                .map(|rating| format!("{rating:.2}"))
                .unwrap_or("0.0".to_owned()),
            selected_video: episode.video_id,
            selected_audio: episode.audio_id,
            selected_sub: episode.subtitle_id,
            source: SourceSet::from_str(episode.source()),
            source_id: String::default(),
            watched: false,
            poster: None,
            archive: matches!(episode.status, media::Status::Archived),
            expands: 7,
            dir,
            path,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn invalid_name(&self) -> bool {
        self.name.trim().is_empty()
    }

    fn get_expand(&self, bit: u8) -> bool {
        let value = (self.expands >> bit) & 1;
        value != 0
    }

    fn set_expand(&mut self, bit: u8, value: bool) {
        let value = value as u8;
        self.expands = (self.expands & !(1 << bit)) | (value << bit);
    }

    pub fn expanded_video(&self) -> bool {
        self.get_expand(2)
    }

    pub fn video_expand(&mut self, expand: bool) {
        self.set_expand(2, expand);
    }

    pub fn expanded_audio(&self) -> bool {
        self.get_expand(1)
    }

    pub fn audio_expand(&mut self, expand: bool) {
        self.set_expand(1, expand);
    }

    pub fn expanded_subs(&self) -> bool {
        self.get_expand(0)
    }

    pub fn subs_expand(&mut self, expand: bool) {
        self.set_expand(0, expand);
    }
}

#[derive(Debug, Clone)]
pub enum ViewMessage {
    CollectionConfig,
    CollectionTriggers,
    Wish(Option<WishId>),
    Add(ItemId),
    AddToCollection(CollectionId),
    Search,
    RemoveMedia { id: ItemId, name: String },
    RemoveCollection { id: CollectionId, name: String },
    RemoveWish { id: WishId, name: String },
    Selection,
    MovieEdit(MovieId),
    ShowEdit(ShowId),
    EpisodeEdit(EpisodeId),
    SeasonEdit(SeasonId),
    WishModal(WishId),
}

#[derive(Debug)]
pub enum Modal {
    CollectionConfig(CollectionConfig),
    Search(SearchState, Option<CollectionId>),
    CollectionAdd(CollectionAddState),
    MovieEdit(Box<MovieEditState>),
    ShowEdit(Box<ShowEditState>),
    SeasonEdit(Box<SeasonEditState>),
    EpisodeEdit(Box<EpisodeEditState>),
    RemoveMedia {
        id: ItemId,
        name: String,
    },
    RemoveCollection {
        id: CollectionId,
        name: String,
    },
    RemoveWish {
        id: WishId,
        name: String,
    },
    CollectionTriggers {
        id: CollectionId,
        view_inserts: bool,
        itriggers: Vec<(bool, InsertTrigger, bool, String, String)>,
        removed_inserts: Vec<InsertTrigger>,
        dtriggers: Vec<(bool, DeleteTrigger, bool, String, String)>,
        removed_deletes: Vec<DeleteTrigger>,
    },
    Selection(Vec<ItemId>),
    WishNew(WishNewState),
    WishDrawer(WishId),
}

impl Modal {
    fn is_selection(&self) -> bool {
        matches!(self, Self::Selection(_))
    }
}

#[derive(Debug)]
pub struct ModalState {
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

    fn close(&mut self) {
        self.open = false;
    }

    fn as_ref(&self) -> Option<&Modal> {
        self.modal.as_ref()
    }

    fn as_mut(&mut self) -> Option<&mut Modal> {
        self.modal.as_mut()
    }

    fn is_selection(&self) -> bool {
        self.modal
            .as_ref()
            .map(|modal| modal.is_selection())
            .unwrap_or_default()
    }

    fn take(&mut self) -> Option<Modal> {
        self.open = false;
        self.modal.take()
    }

    fn view(&self) -> Option<(&Modal, bool)> {
        self.as_ref().map(|modal| (modal, self.open))
    }
}

#[derive(Debug, Clone)]
enum State {
    Loading,
    Recent {
        shows: Vec<ShowItem>,
        movies: Vec<MovieItem>,
    },
    Shows(Vec<ShowItem>),
    Movies(Vec<MovieItem>),
    Collections(Vec<CollectionThumbnail>),
    Wishlist(Vec<WishThumbnail>),
    Movie {
        movie: Box<MovieItem>,
        subtitles: Vec<Subtitle>,
        audio: Vec<Audio>,
        videos: Vec<VideoInfo>,
        memberships: Vec<SimpleCollection>,
        siblings: HashSet<String>,
    },
    Show {
        show: Box<ShowItem>,
        memberships: Vec<SimpleCollection>,
        seasons: Vec<SeasonItem>,
        siblings: HashSet<String>,
    },
    Season {
        season: Box<SeasonItem>,
        memberships: Vec<SimpleCollection>,
        episodes: Vec<EpisodeItem>,
        dir: PathBuf,
        siblings: HashSet<String>,
    },
    Episode {
        episode: Box<EpisodeItem>,
        subtitles: Vec<Subtitle>,
        audio: Vec<Audio>,
        videos: Vec<VideoInfo>,
        memberships: Vec<SimpleCollection>,
        dir: PathBuf,
        siblings: HashSet<String>,
    },
    Collection {
        collection: Box<CollectionThumbnail>,
        itriggers: Vec<InsertTrigger>,
        dtriggers: Vec<DeleteTrigger>,
        shows: Vec<ShowItem>,
        movies: Vec<MovieItem>,
        seasons: Vec<SeasonItem>,
        episodes: Vec<EpisodeItem>,
    },
    Directory {
        dir: Directory,
        shows: Vec<ShowItem>,
        movies: Vec<MovieItem>,
    },
}

#[derive(Debug, Clone)]
pub enum HomeMessage {
    ToggleSort,
    ToggleFilter,
    Filter(FilterMessage),
    Sort(SortMessage),
    Movies(MoviesMessage),
    Shows(TvShowsMessage),
    Collection(CollectionMessage),
    Directory(DirectoryMessage),
    Collections(CollectionsMessage),
    Wishlist(WishlistMessage),
    MoviePage(MoviePageMessage),
    EpisodePage(EpisodePageMessage),
    ShowPage(ShowPageMessage),
    SeasonPage(SeasonPageMessage),
    Settings,
    Random,
    Back,
    Forward,
    CollectionConfig(ConfigMessage),
    WishViewMessage(WishViewMessage),
    RemoveCollection,
    RemoveCollectionItems(CollectionId, Items),
    SearchMessage(SearchMessage),
    CollectionAdd(CollectionAddMessage),
    Selection(SelectionMessage),
    RemoveMedia,
    Refetch { id: ItemId, source: SourceSet },
    OpenView(ViewMessage),
    AddCollection(ItemId, CollectionId),
    CloseModal,
    ModalToggled(bool),
    Play(ItemId),
    PlayCollection { id: CollectionId, items: Items },
    ToggleLayout,
    Goto(PageKind),
    NewCollection,
    None,
    Scroll(scrollable::Scroll),
    RefreshContent,
    Hovered(ItemId, bool),
    Shown(ItemId, bool),
    WishHovered(WishId, bool),
    WishCompletion(WishId),
    MovieEdit(MovieEditMessage),
    ShowEdit(ShowEditMessage),
    SeasonEdit(SeasonEditMessage),
    EpisodeEdit(EpisodeEditMessage),
    RemoveWish,
    CollectionTask(CollectionTask),
    Trigger(TriggerMessage),
    GotoEpisode(SeasonId, u16),
    GotoSeason(ShowId, u16),
    ScanShow(ShowId),
    ScanSeason(SeasonId),
    SortsPopover,
}

pub struct Home {
    forward: Vec<PageKind>,
    backward: Vec<PageKind>,
    current_page: Option<PageKind>,
    pages: HashMap<PageKind, Page>,

    state: State,

    collections: Vec<SimpleCollection>,

    directories: Vec<Directory>,

    layout: Layout,
    sort: Sort,
    filters: Filter,

    show_sorts: bool,
    show_filters: bool,
    sorts_popover: bool,

    modal: ModalState,

    scroll: Scroll,

    recent_limit: Option<i32>,

    scanning: bool,

    focused: Option<ItemId>,

    pub command: bool,
}

impl Home {
    pub fn boot(
        layout: Layout,
        filters: Filter,
        sort: Sort,
        recent_limit: Option<i32>,
    ) -> (Self, Task<Message>) {
        let recents = Task::done(Message::Fetch {
            id: FetchId::Recents,
            filters,
            sort: Sort::recents(),
            limit: recent_limit,
            offset: None,
        });

        let dirs = Task::done(Message::Fetch {
            id: FetchId::Directories,
            filters,
            sort,
            limit: None,
            offset: None,
        });

        let collections = Task::done(Message::Fetch {
            id: FetchId::CollectionsSimple,
            filters,
            sort,
            limit: None,
            offset: None,
        });

        let tasks = Task::batch([collections, recents, dirs]);

        (Self::new(layout, filters, sort, recent_limit), tasks)
    }

    fn new(layout: Layout, filters: Filter, sort: Sort, recent_limit: Option<i32>) -> Self {
        Self {
            forward: vec![],
            backward: vec![],
            current_page: Some(PageKind::Home),
            pages: [(PageKind::Home, Page::Home)].into(),

            layout,
            sort,
            filters,

            show_sorts: false,
            show_filters: false,
            sorts_popover: false,
            state: State::Loading,
            scroll: Scroll::new(),
            collections: Vec::default(),
            directories: Vec::default(),
            modal: ModalState::none(),
            recent_limit,
            scanning: false,
            focused: None,
            command: false,
        }
    }

    fn unfocus(&mut self, now: Instant) {
        let selection = self.modal.is_selection();
        match &mut self.state {
            State::Collection {
                shows,
                movies,
                seasons,
                episodes,
                ..
            } => {
                for show in shows {
                    show.go_mut(false, selection, now);
                }
                for movie in movies {
                    movie.go_mut(false, selection, now)
                }
                for episode in episodes {
                    episode.go_mut(false, selection, now)
                }
                for season in seasons {
                    season.go_mut(false, selection, now)
                }
            }
            State::Recent { shows, movies } => {
                for show in shows {
                    show.go_mut(false, selection, now);
                }
                for movie in movies {
                    movie.go_mut(false, selection, now)
                }
            }
            State::Shows(shows) => {
                for show in shows {
                    show.go_mut(false, selection, now);
                }
            }
            State::Movies(movies) => {
                for movie in movies {
                    movie.go_mut(false, selection, now)
                }
            }
            State::Show { seasons, .. } => {
                for season in seasons {
                    season.go_mut(false, selection, now)
                }
            }
            State::Season { episodes, .. } => {
                for episode in episodes {
                    episode.go_mut(false, selection, now)
                }
            }
            State::Wishlist(wishlist) => {
                for wish in wishlist {
                    wish.go_mut(false, now);
                }
            }
            _ => {}
        }
    }

    pub fn update(
        &mut self,
        message: HomeMessage,
        default_source: SourceSet,
        now: Instant,
    ) -> Task<Message> {
        match message {
            HomeMessage::None => Task::none(),
            HomeMessage::Settings => {
                self.unfocus(now);
                Task::done(Message::SettingsOpen)
            }
            HomeMessage::CollectionTask(task) => {
                match &mut self.state {
                    State::Collections(collections) => {
                        if let Some(collection) = collections
                            .iter_mut()
                            .find(|collection| collection.collection.id == task.id)
                        {
                            collection.task(task.kind, now)
                        }
                    }
                    State::Collection { collection, .. } if task.id == collection.collection.id => {
                        collection.task(task.kind, now)
                    }
                    _ => {}
                }
                Task::none()
            }
            HomeMessage::Goto(kind) => self.goto(kind, now),
            HomeMessage::Movies(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.movies_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::Shows(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.shows_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::Collections(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.collections_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::Wishlist(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.wishlist_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::MoviePage(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.movie_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::ShowPage(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.show_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::SeasonPage(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.season_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::EpisodePage(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.episode_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::Collection(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.collection_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::Directory(message) => {
                let Some(page) = self.current_page_mut() else {
                    return Task::none();
                };

                page.directory_update(message)
                    .map(|hsg| Task::done(Message::Home(hsg)))
                    .unwrap_or_default()
            }
            HomeMessage::OpenView(view) => {
                self.unfocus(now);
                let (modal, msg) = match view {
                    ViewMessage::CollectionConfig => {
                        let State::Collection { collection, .. } = &self.state else {
                            return Task::none();
                        };

                        let (config, name_input) =
                            CollectionConfig::from_collection(&collection.collection);

                        let view = Modal::CollectionConfig(config);
                        let focus = operation::focus(name_input);

                        (view, Task::batch([focus, self.update_page_scroll()]))
                    }
                    ViewMessage::CollectionTriggers => {
                        let State::Collection {
                            collection,
                            itriggers,
                            dtriggers,
                            ..
                        } = &self.state
                        else {
                            return Task::none();
                        };

                        let view = Modal::CollectionTriggers {
                            id: collection.collection.id,
                            view_inserts: true,
                            itriggers: itriggers
                                .clone()
                                .into_iter()
                                .map(|trigger| {
                                    let last = trigger
                                        .logic
                                        .last_watched
                                        .as_ref()
                                        .map(|(_, last)| last.format("%F %R").to_string())
                                        .unwrap_or_default();

                                    let release = trigger
                                        .logic
                                        .release
                                        .as_ref()
                                        .map(|(_, release)| release.format("%F").to_string())
                                        .unwrap_or_default();

                                    (false, trigger, false, last, release)
                                })
                                .collect(),
                            dtriggers: dtriggers
                                .clone()
                                .into_iter()
                                .map(|trigger| {
                                    let last = trigger
                                        .logic
                                        .last_watched
                                        .as_ref()
                                        .map(|(_, last)| last.format("%F %R").to_string())
                                        .unwrap_or_default();

                                    let release = trigger
                                        .logic
                                        .release
                                        .as_ref()
                                        .map(|(_, release)| release.format("%F").to_string())
                                        .unwrap_or_default();

                                    (false, trigger, false, last, release)
                                })
                                .collect(),
                            removed_inserts: vec![],
                            removed_deletes: vec![],
                        };

                        (view, self.update_page_scroll())
                    }
                    ViewMessage::Add(item) => {
                        let state = CollectionAddState {
                            item,
                            selected: HashSet::new(),
                            initial: HashSet::new(),
                        };
                        let view = Modal::CollectionAdd(state);

                        (view, Task::done(Message::FetchMembershipIds(item)))
                    }
                    ViewMessage::AddToCollection(id) => return self.toggle_search(Some(id), now),
                    ViewMessage::Search => return self.toggle_search(None, now),
                    ViewMessage::RemoveMedia { id, name } => {
                        let view = Modal::RemoveMedia { id, name };

                        (view, self.update_page_scroll())
                    }
                    ViewMessage::RemoveCollection { id, name } => {
                        let view = Modal::RemoveCollection { id, name };

                        (view, self.update_page_scroll())
                    }
                    ViewMessage::Selection => return self.selection(now),
                    ViewMessage::Wish(wish) => {
                        let (view, input) = match wish {
                            Some(id) => {
                                let State::Wishlist(wishlist) = &self.state else {
                                    return Task::none();
                                };

                                let Some(wish) = wishlist
                                    .iter()
                                    .find(|wish| wish.item.id == id)
                                    .map(|wish| wish.item.as_ref())
                                else {
                                    return Task::none();
                                };

                                WishNewState::edit(wish)
                            }
                            None => WishNewState::new(default_source),
                        };

                        let view = Modal::WishNew(view);

                        (
                            view,
                            Task::batch([self.update_page_scroll(), operation::focus(input)]),
                        )
                    }
                    ViewMessage::WishModal(id) => {
                        let view = Modal::WishDrawer(id);

                        (view, self.update_page_scroll())
                    }
                    ViewMessage::RemoveWish { id, name } => {
                        let view = Modal::RemoveWish { id, name };

                        (view, self.update_page_scroll())
                    }
                    ViewMessage::MovieEdit(id) => {
                        let State::Movie { movie, .. } = &self.state else {
                            return Task::none();
                        };

                        if movie.item.id != id {
                            return Task::none();
                        }

                        let state = MovieEditState::new(&movie.item);

                        (Modal::MovieEdit(Box::new(state)), self.update_page_scroll())
                    }
                    ViewMessage::ShowEdit(id) => {
                        let State::Show { show, .. } = &self.state else {
                            return Task::none();
                        };

                        if show.item.id != id {
                            return Task::none();
                        }

                        let state = ShowEditState::new(&show.item);

                        (Modal::ShowEdit(Box::new(state)), self.update_page_scroll())
                    }
                    ViewMessage::SeasonEdit(id) => {
                        let State::Season {
                            season, dir: show, ..
                        } = &self.state
                        else {
                            return Task::none();
                        };

                        if season.item.id != id {
                            return Task::none();
                        }

                        let state = SeasonEditState::new(&season.item, show.clone());

                        (
                            Modal::SeasonEdit(Box::new(state)),
                            self.update_page_scroll(),
                        )
                    }
                    ViewMessage::EpisodeEdit(id) => {
                        let State::Episode { episode, dir, .. } = &self.state else {
                            return Task::none();
                        };

                        if episode.item.id != id {
                            return Task::none();
                        }

                        let state = EpisodeEditState::new(&episode.item, dir.clone());

                        (
                            Modal::EpisodeEdit(Box::new(state)),
                            self.update_page_scroll(),
                        )
                    }
                };

                self.modal.open(modal);

                msg
            }
            HomeMessage::CollectionConfig(csg) => {
                let Some(Modal::CollectionConfig(config)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match csg {
                    ConfigMessage::Name(name) => {
                        config.empty_name = name.is_empty();
                        config.name = name;
                    }
                    ConfigMessage::Description(action) => {
                        config.description.perform(action);
                    }
                    ConfigMessage::View(view) => {
                        config.view = view;
                    }
                    ConfigMessage::Icon(icon) => {
                        config.icon = icon;
                    }
                    ConfigMessage::Save if config.id.is_some() => {
                        let State::Collection { collection, .. } = &mut self.state else {
                            return Task::none();
                        };

                        if config.empty_name {
                            let focus = operation::focus(config.name_input.clone());
                            return focus;
                        }

                        if let Some(collection) = self
                            .collections
                            .iter_mut()
                            .find(|own| own.id == collection.collection.id)
                        {
                            collection.name = config.name.clone();
                            collection.view = config.view;
                            collection.icon = Some(config.icon.to_u32());
                        }

                        config.update(&mut collection.collection);

                        sort_collections(&mut self.collections);

                        let query = collection.collection.save();
                        let close_modal = self.close_modal();

                        return Task::batch([Task::done(Message::Query(query)), close_modal]);
                    }
                    ConfigMessage::Save => {
                        if config.empty_name {
                            let focus = operation::focus(config.name_input.clone());
                            return focus;
                        }

                        let CollectionConfig {
                            name,
                            description,
                            icon,
                            view,
                            theme,
                            id: _unused1,
                            name_input: _unused2,
                            empty_name: _empty_name,
                        } = config.clone();

                        let description = description.text();
                        let description = if description.is_empty() {
                            None
                        } else {
                            Some(description)
                        };

                        let (new, query) =
                            Collection::new(name, description, view, Some(icon.to_u32()), theme);

                        let new_id = new.id;
                        let simple = SimpleCollection::from_collection(&new);
                        self.collections.push(simple);
                        sort_collections(&mut self.collections);

                        let close_view = self.close_view(true, now);

                        let collection = self.fetched_collection(
                            new,
                            vec![],
                            vec![],
                            vec![],
                            vec![],
                            vec![],
                            vec![],
                        );

                        if let Some(old) = self.current_page.replace(PageKind::Collection(new_id)) {
                            self.backward.push(old)
                        };
                        self.forward.clear();

                        let msg = {
                            let (collection, tasks) = CollectionPage::boot(new_id);

                            self.pages.insert(
                                PageKind::Collection(new_id),
                                Page::Collection {
                                    collection,
                                    id: new_id,
                                },
                            );

                            tasks.map(|csg| Message::Home(HomeMessage::Collection(csg)))
                        };

                        return Task::batch([
                            Task::done(Message::Query(query)),
                            msg,
                            close_view,
                            collection,
                        ]);
                    }
                }

                Task::none()
            }
            HomeMessage::WishViewMessage(wsg) => {
                let Some(Modal::WishNew(state)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match wsg {
                    WishViewMessage::Name(name) => {
                        state.name = name;
                        Task::none()
                    }
                    WishViewMessage::Kind(kind) => {
                        state.kind = kind;
                        Task::none()
                    }
                    WishViewMessage::Source(source) => {
                        state.source = source;
                        Task::none()
                    }
                    WishViewMessage::SourceId(id) => {
                        state.source_id = id;
                        Task::none()
                    }
                    WishViewMessage::Season(season) => {
                        state.season = season;
                        let value = state.season.trim();

                        match value.parse::<u16>() {
                            Ok(value) => {
                                state.season_num = Some(value);
                                Task::none()
                            }
                            Err(error) => {
                                state.season_num = None;
                                let focus = operation::focus(state.season_input.clone());
                                let msg = Message::error(error, true).tasked();

                                Task::batch([focus, msg])
                            }
                        }
                    }
                    WishViewMessage::Episode(episode) => {
                        state.episode = episode;
                        let value = state.episode.trim();

                        match value.parse::<u16>() {
                            Ok(value) => {
                                state.episode_num = Some(value);
                                Task::none()
                            }
                            Err(error) => {
                                state.episode_num = None;
                                let focus = operation::focus(state.episode_input.clone());
                                let msg = Message::error(error, true).tasked();

                                Task::batch([focus, msg])
                            }
                        }
                    }
                    WishViewMessage::Save => {
                        let wish_kind = || match state.kind {
                            WishKindSelection::Movie => Ok(WishKind::movie()),
                            WishKindSelection::Show => Ok(WishKind::show()),
                            WishKindSelection::Season => {
                                let Some(season) = state.season_num else {
                                    let msg =
                                        Message::error("Invalid season number", false).tasked();
                                    let focus = operation::focus(state.season_input.clone());

                                    return Err(Task::batch([focus, msg]));
                                };

                                Ok(WishKind::season(season))
                            }
                            WishKindSelection::Episode => {
                                let Some(season) = state.season_num else {
                                    let msg =
                                        Message::error("Invalid season number", false).tasked();
                                    let focus = operation::focus(state.season_input.clone());

                                    return Err(Task::batch([focus, msg]));
                                };

                                let Some(episode) = state.episode_num else {
                                    let msg =
                                        Message::error("Invalid episode number", false).tasked();
                                    let focus = operation::focus(state.episode_input.clone());

                                    return Err(Task::batch([focus, msg]));
                                };

                                Ok(WishKind::episode(season, episode))
                            }
                        };

                        match state.id {
                            Some(id) => {
                                let State::Wishlist(wishlist) = &self.state else {
                                    return Task::none();
                                };

                                let Some(wish) = wishlist
                                    .iter()
                                    .find(|wish| wish.item.id == id)
                                    .map(|wish| wish.item.as_ref())
                                else {
                                    return Task::none();
                                };

                                if state.invalid_name() {
                                    let msg = Message::error("Invalid name", false).tasked();
                                    let focus = operation::focus(state.name_input.clone());

                                    return Task::batch([focus, msg]);
                                }

                                let kind = match wish_kind() {
                                    Ok(kind) => kind,
                                    Err(error) => {
                                        return error;
                                    }
                                };

                                let prev_source = (state.source.to_str() != wish.source)
                                    .then(|| SourceSet::from_str(&wish.source));

                                let source_id = state.source.source_id(&state.source_id);

                                let msg = Message::Wish(WishMessage::Update {
                                    wish: id,
                                    name: state.name().to_owned(),
                                    kind,
                                    source: state.source,
                                    prev_source,
                                    source_id,
                                })
                                .tasked();

                                Task::batch([msg, self.close_modal()])
                            }
                            None => {
                                if state.invalid_name() {
                                    let msg = Message::error("Invalid name", false).tasked();
                                    let focus = operation::focus(state.name_input.clone());

                                    return Task::batch([focus, msg]);
                                }

                                let kind = match wish_kind() {
                                    Ok(kind) => kind,
                                    Err(error) => {
                                        return error;
                                    }
                                };

                                let source = state.source;
                                let source_id = state.source.source_id(&state.source_id);
                                let wish = Message::Wish(WishMessage::New {
                                    name: state.name.clone(),
                                    source,
                                    kind,
                                    source_id,
                                })
                                .tasked();
                                let close = self.close_modal();

                                Task::batch([close, wish])
                            }
                        }
                    }
                }
            }
            HomeMessage::MovieEdit(msg) => {
                let Some(Modal::MovieEdit(state)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match msg {
                    MovieEditMessage::Name(name) => {
                        state.name = name;
                    }
                    MovieEditMessage::Overview(action) => {
                        state.overview.perform(action);
                    }
                    MovieEditMessage::Video(id) => {
                        state.selected_video = Some(id);
                    }
                    MovieEditMessage::Audio(id) => {
                        state.selected_audio = Some(id);
                    }
                    MovieEditMessage::Subtitle(id) => {
                        state.selected_sub = Some(id);
                    }
                    MovieEditMessage::Directory(id) => {
                        state.dir = id;
                    }
                    MovieEditMessage::Source(source) => {
                        state.source = source;
                    }
                    MovieEditMessage::SourceId(id) => {
                        state.source_id = id;
                    }
                    MovieEditMessage::Rating(rating) => {
                        state.ratings = rating;
                    }
                    MovieEditMessage::MarkWatched(watched) => {
                        state.watched = watched;
                    }
                    MovieEditMessage::VideoExpanded(expanded) => {
                        state.video_expand(expanded);
                    }
                    MovieEditMessage::AudioExpanded(expanded) => {
                        state.audio_expand(expanded);
                    }
                    MovieEditMessage::SubsExpanded(expanded) => {
                        state.subs_expand(expanded);
                    }
                    MovieEditMessage::DirExpanded(expanded) => {
                        state.dirs_expand(expanded);
                    }
                    MovieEditMessage::Archive(archive) => {
                        state.archive = archive;
                    }
                    MovieEditMessage::Remove => {
                        let msg = HomeMessage::OpenView(ViewMessage::RemoveMedia {
                            id: state.id.into(),
                            name: state.name.clone(),
                        });

                        return self.update(msg, default_source, now);
                    }
                    MovieEditMessage::Refetch => {
                        let State::Movie { movie, .. } = &self.state else {
                            return Task::none();
                        };

                        let source = SourceSet::from_str(movie.item.source());

                        let msg = HomeMessage::Refetch {
                            id: state.id.into(),
                            source,
                        };

                        return self.update(msg, default_source, now);
                    }
                    MovieEditMessage::SubDelete(subtitle) => {
                        return Message::SubtitleDelete(subtitle).tasked();
                    }
                    MovieEditMessage::Poster(poster) => {
                        state.poster = poster;
                    }
                    MovieEditMessage::Backdrop(backdrop) => {
                        state.backdrop = backdrop;
                    }
                    MovieEditMessage::Path(path) => {
                        let Some(path) = path else {
                            return Task::none();
                        };

                        state.path = path;
                    }
                    MovieEditMessage::PickPoster => {
                        return Task::perform(pick_image(), |path| {
                            Message::Home(HomeMessage::MovieEdit(MovieEditMessage::Poster(path)))
                        });
                    }
                    MovieEditMessage::PickBackdrop => {
                        return Task::perform(pick_image(), |path| {
                            Message::Home(HomeMessage::MovieEdit(MovieEditMessage::Backdrop(path)))
                        });
                    }
                    MovieEditMessage::PickPath => {
                        let Some(dir) = self.directories.iter().find(|dir| dir.id == state.dir)
                        else {
                            return Task::none();
                        };

                        let dir = dir.path.clone();

                        return Task::perform(pick_video(dir), |path| {
                            Message::Home(HomeMessage::MovieEdit(MovieEditMessage::Path(path)))
                        });
                    }
                    MovieEditMessage::Save => {
                        let State::Movie {
                            movie, siblings, ..
                        } = &self.state
                        else {
                            return Task::none();
                        };

                        let Some(dir) = self.directories.iter().find(|dir| dir.id == state.dir)
                        else {
                            return Task::none();
                        };

                        let mut updates = vec![];

                        if state.dir != movie.item.directory {
                            updates.push(MediaUpdateKind::Dir(state.dir))
                        }

                        if state.path != movie.item.path {
                            let path = match validate_path(&dir.path, &state.path, siblings, false)
                            {
                                Ok(path) => path,
                                Err(msg) => return msg,
                            };

                            updates.push(MediaUpdateKind::Path(path.display().to_string()));
                        }

                        if !state.invalid_name() && movie.item.name() != state.name() {
                            updates.push(MediaUpdateKind::Name(state.name().to_owned()))
                        }

                        let overview = state.overview.text();
                        if movie.item.synopsis() != overview {
                            updates.push(MediaUpdateKind::Overview(overview))
                        }

                        if let Some(ratings) = state
                            .ratings
                            .trim()
                            .parse::<f32>()
                            .ok()
                            .map(|rating| rating.clamp(0.0, 5.0))
                            && ratings != movie.item.rating().unwrap_or_default()
                        {
                            updates.push(MediaUpdateKind::Rating(ratings));
                        };

                        if state.watched {
                            updates.push(MediaUpdateKind::MarkWatched(movie.item.watch_count() + 1))
                        }

                        if let Some(video_id) = state.selected_video
                            && movie.item.video_id != state.selected_video
                        {
                            updates.push(MediaUpdateKind::Video(video_id))
                        }

                        if let Some(audio_id) = state.selected_audio
                            && movie.item.audio_id != state.selected_audio
                        {
                            updates.push(MediaUpdateKind::Audio(audio_id))
                        }

                        if let Some(subtitle_id) = state.selected_sub
                            && movie.item.subtitle_id != state.selected_sub
                        {
                            updates.push(MediaUpdateKind::Subtitle(subtitle_id))
                        }

                        if let Some(source_id) = state.source.source_id(&state.source_id) {
                            updates.push(MediaUpdateKind::SourceId(source_id))
                        };

                        let status = if state.archive {
                            media::Status::Archived
                        } else {
                            media::Status::Normal
                        };
                        if movie.item.status != status {
                            updates.push(MediaUpdateKind::Status(status))
                        }

                        let prev_source = SourceSet::from_str(movie.item.source());

                        let prev_source = (prev_source != state.source)
                            .then_some((prev_source, state.name().to_owned()));

                        let update = MovieUpdate {
                            id: state.id,
                            prev_source,
                            source: state.source,
                            updates,
                        };

                        let poster = match &state.poster {
                            Some(poster) => Message::PosterUpdate {
                                id: state.id.into(),
                                path: poster.clone(),
                            }
                            .tasked(),
                            None => Task::none(),
                        };

                        let backdrop = match &state.backdrop {
                            Some(backdrop) => Message::BackdropUpdate {
                                id: state.id.into(),
                                path: backdrop.clone(),
                            }
                            .tasked(),
                            None => Task::none(),
                        };

                        let msg = Message::MovieUpdate(update).tasked();
                        let close = self.close_modal();

                        return Task::batch([msg, close, poster, backdrop]);
                    }
                }

                Task::none()
            }
            HomeMessage::ShowEdit(ssg) => {
                let Some(Modal::ShowEdit(state)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match ssg {
                    ShowEditMessage::Name(name) => {
                        state.name = name;
                    }
                    ShowEditMessage::Overview(action) => {
                        state.overview.perform(action);
                    }
                    ShowEditMessage::Source(source) => {
                        state.source = source;
                    }
                    ShowEditMessage::SourceId(id) => {
                        state.source_id = id;
                    }
                    ShowEditMessage::Rating(rating) => {
                        state.ratings = rating;
                    }
                    ShowEditMessage::Directory(id) => {
                        state.dir = id;
                    }
                    ShowEditMessage::MarkWatched(watched) => {
                        state.watched = watched;
                    }
                    ShowEditMessage::Archive(archive) => {
                        state.archive = archive;
                    }
                    ShowEditMessage::DirExpanded(expanded) => {
                        state.dirs_expanded = expanded;
                    }
                    ShowEditMessage::Remove => {
                        let msg = HomeMessage::OpenView(ViewMessage::RemoveMedia {
                            id: state.id.into(),
                            name: state.name.clone(),
                        });

                        return self.update(msg, default_source, now);
                    }
                    ShowEditMessage::Refetch => {
                        let State::Show { show, .. } = &self.state else {
                            return Task::none();
                        };

                        let source = SourceSet::from_str(show.item.source());

                        let msg = HomeMessage::Refetch {
                            id: state.id.into(),
                            source,
                        };

                        return self.update(msg, default_source, now);
                    }
                    ShowEditMessage::Poster(poster) => {
                        state.poster = poster;
                    }
                    ShowEditMessage::Backdrop(backdrop) => {
                        state.backdrop = backdrop;
                    }
                    ShowEditMessage::Path(path) => {
                        let Some(path) = path else {
                            return Task::none();
                        };

                        state.path = path;
                    }
                    ShowEditMessage::PickPoster => {
                        return Task::perform(pick_image(), |path| {
                            Message::Home(HomeMessage::ShowEdit(ShowEditMessage::Poster(path)))
                        });
                    }
                    ShowEditMessage::PickBackdrop => {
                        return Task::perform(pick_image(), |path| {
                            Message::Home(HomeMessage::ShowEdit(ShowEditMessage::Backdrop(path)))
                        });
                    }
                    ShowEditMessage::PickPath => {
                        let Some(dir) = self.directories.iter().find(|dir| dir.id == state.dir)
                        else {
                            return Task::none();
                        };

                        let dir = dir.path.clone();

                        return Task::perform(pick_folder(dir), |path| {
                            Message::Home(HomeMessage::ShowEdit(ShowEditMessage::Path(path)))
                        });
                    }
                    ShowEditMessage::Save => {
                        let State::Show { show, siblings, .. } = &self.state else {
                            return Task::none();
                        };

                        let mut updates = vec![];

                        let Some(dir) = self.directories.iter().find(|dir| dir.id == state.dir)
                        else {
                            return Task::none();
                        };

                        if state.dir != show.item.directory {
                            updates.push(MediaUpdateKind::Dir(state.dir))
                        }

                        if state.path != show.item.path {
                            let path = match validate_path(&dir.path, &state.path, siblings, true) {
                                Ok(path) => path,
                                Err(msg) => return msg,
                            };
                            updates.push(MediaUpdateKind::Path(path.display().to_string()))
                        }

                        if !state.invalid_name() && show.item.name() != state.name() {
                            updates.push(MediaUpdateKind::Name(state.name().to_owned()))
                        }

                        let overview = state.overview.text();
                        if show.item.synopsis() != overview {
                            updates.push(MediaUpdateKind::Overview(overview))
                        }

                        if let Some(ratings) = state
                            .ratings
                            .trim()
                            .parse::<f32>()
                            .ok()
                            .map(|rating| rating.clamp(0.0, 5.0))
                            && ratings != show.item.rating().unwrap_or_default()
                        {
                            updates.push(MediaUpdateKind::Rating(ratings));
                        };

                        if state.watched {
                            updates.push(MediaUpdateKind::MarkWatched(show.item.watch_count() + 1))
                        }

                        if let Some(source_id) = state.source.source_id(&state.source_id) {
                            updates.push(MediaUpdateKind::SourceId(source_id))
                        };

                        let status = if state.archive {
                            media::Status::Archived
                        } else {
                            media::Status::Normal
                        };
                        if show.item.status != status {
                            updates.push(MediaUpdateKind::Status(status))
                        }

                        let prev_source = SourceSet::from_str(show.item.source());

                        let prev_source = (prev_source != state.source)
                            .then_some((prev_source, state.name().to_owned()));

                        let update = ShowUpdate {
                            id: state.id,
                            prev_source,
                            source: state.source,
                            updates,
                        };

                        let poster = match &state.poster {
                            Some(poster) => Message::PosterUpdate {
                                id: state.id.into(),
                                path: poster.clone(),
                            }
                            .tasked(),
                            None => Task::none(),
                        };

                        let backdrop = match &state.backdrop {
                            Some(backdrop) => Message::BackdropUpdate {
                                id: state.id.into(),
                                path: backdrop.clone(),
                            }
                            .tasked(),
                            None => Task::none(),
                        };

                        let msg = Message::ShowUpdate(update).tasked();
                        let close = self.close_modal();

                        return Task::batch([msg, close, poster, backdrop]);
                    }
                }

                Task::none()
            }
            HomeMessage::SeasonEdit(ssg) => {
                let Some(Modal::SeasonEdit(state)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match ssg {
                    SeasonEditMessage::Name(name) => {
                        state.name = name;
                    }
                    SeasonEditMessage::Overview(action) => {
                        state.overview.perform(action);
                    }
                    SeasonEditMessage::SourceId(id) => {
                        state.source_id = id;
                    }
                    SeasonEditMessage::Rating(rating) => {
                        state.ratings = rating;
                    }
                    SeasonEditMessage::MarkWatched(watched) => {
                        state.watched = watched;
                    }
                    SeasonEditMessage::Archive(archive) => {
                        state.archive = archive;
                    }
                    SeasonEditMessage::Refetch => {
                        let State::Season { season, .. } = &self.state else {
                            return Task::none();
                        };

                        let source = SourceSet::from_str(season.item.source());

                        let msg = HomeMessage::Refetch {
                            id: state.id.into(),
                            source,
                        };

                        return self.update(msg, default_source, now);
                    }
                    SeasonEditMessage::Remove => {
                        let msg = HomeMessage::OpenView(ViewMessage::RemoveMedia {
                            id: state.id.into(),
                            name: state.name.clone(),
                        });

                        return self.update(msg, default_source, now);
                    }
                    SeasonEditMessage::Poster(poster) => {
                        state.poster = poster;
                    }
                    SeasonEditMessage::Path(path) => {
                        let Some(path) = path else {
                            return Task::none();
                        };

                        let State::Season { siblings, .. } = &self.state else {
                            return Task::none();
                        };

                        let path = match validate_path(&state.dir, &path, siblings, true) {
                            Ok(path) => path,
                            Err(msg) => return msg,
                        };
                        state.path = path;
                    }
                    SeasonEditMessage::PickPoster => {
                        return Task::perform(pick_image(), |path| {
                            Message::Home(HomeMessage::SeasonEdit(SeasonEditMessage::Poster(path)))
                        });
                    }
                    SeasonEditMessage::PickPath => {
                        let dir = state.dir.clone();
                        return Task::perform(pick_folder(dir), |path| {
                            Message::Home(HomeMessage::SeasonEdit(SeasonEditMessage::Path(path)))
                        });
                    }
                    SeasonEditMessage::Save => {
                        let State::Season { season, .. } = &self.state else {
                            return Task::none();
                        };

                        let mut updates = vec![];

                        if !state.invalid_name() && season.item.name() != state.name() {
                            updates.push(MediaUpdateKind::Name(state.name().to_owned()))
                        }

                        let overview = state.overview.text();
                        if season.item.synopsis() != overview {
                            updates.push(MediaUpdateKind::Overview(overview))
                        }

                        if let Some(ratings) = state
                            .ratings
                            .trim()
                            .parse::<f32>()
                            .ok()
                            .map(|rating| rating.clamp(0.0, 5.0))
                            && ratings != season.item.rating().unwrap_or_default()
                        {
                            updates.push(MediaUpdateKind::Rating(ratings));
                        };

                        if state.watched {
                            updates
                                .push(MediaUpdateKind::MarkWatched(season.item.watch_count() + 1))
                        }

                        if let Some(source_id) = state.source.source_id(&state.source_id) {
                            updates.push(MediaUpdateKind::SourceId(source_id))
                        };

                        let status = if state.archive {
                            media::Status::Archived
                        } else {
                            media::Status::Normal
                        };
                        if season.item.status != status {
                            updates.push(MediaUpdateKind::Status(status))
                        }

                        if state.path != season.item.path {
                            updates.push(MediaUpdateKind::Path(state.path.display().to_string()))
                        }

                        let update = SeasonUpdate {
                            id: state.id,
                            source: state.source,
                            updates,
                        };

                        let poster = match &state.poster {
                            Some(poster) => Message::PosterUpdate {
                                id: state.id.into(),
                                path: poster.clone(),
                            }
                            .tasked(),
                            None => Task::none(),
                        };

                        let msg = Message::SeasonUpdate(update).tasked();
                        let close = self.close_modal();

                        return Task::batch([msg, close, poster]);
                    }
                }

                Task::none()
            }
            HomeMessage::EpisodeEdit(msg) => {
                let Some(Modal::EpisodeEdit(state)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match msg {
                    EpisodeEditMessage::Name(name) => {
                        state.name = name;
                    }
                    EpisodeEditMessage::Overview(action) => {
                        state.overview.perform(action);
                    }
                    EpisodeEditMessage::Video(id) => {
                        state.selected_video = Some(id);
                    }
                    EpisodeEditMessage::Audio(id) => {
                        state.selected_audio = Some(id);
                    }
                    EpisodeEditMessage::Subtitle(id) => {
                        state.selected_sub = Some(id);
                    }
                    EpisodeEditMessage::SourceId(id) => {
                        state.source_id = id;
                    }
                    EpisodeEditMessage::Rating(rating) => {
                        state.ratings = rating;
                    }
                    EpisodeEditMessage::MarkWatched(watched) => {
                        state.watched = watched;
                    }
                    EpisodeEditMessage::Archive(archive) => {
                        state.archive = archive;
                    }
                    EpisodeEditMessage::VideoExpanded(expanded) => {
                        state.video_expand(expanded);
                    }
                    EpisodeEditMessage::AudioExpanded(expanded) => {
                        state.audio_expand(expanded);
                    }
                    EpisodeEditMessage::SubsExpanded(expanded) => {
                        state.subs_expand(expanded);
                    }
                    EpisodeEditMessage::Refetch => {
                        let State::Episode { episode, .. } = &self.state else {
                            return Task::none();
                        };

                        let source = SourceSet::from_str(episode.item.source());

                        let msg = HomeMessage::Refetch {
                            id: state.id.into(),
                            source,
                        };

                        return self.update(msg, default_source, now);
                    }
                    EpisodeEditMessage::Remove => {
                        let msg = HomeMessage::OpenView(ViewMessage::RemoveMedia {
                            id: state.id.into(),
                            name: state.name.clone(),
                        });

                        return self.update(msg, default_source, now);
                    }
                    EpisodeEditMessage::SubDelete(subtitle) => {
                        return Message::SubtitleDelete(subtitle).tasked();
                    }
                    EpisodeEditMessage::Poster(poster) => {
                        state.poster = poster;
                    }
                    EpisodeEditMessage::Path(path) => {
                        let Some(path) = path else {
                            return Task::none();
                        };

                        let State::Episode { siblings, .. } = &self.state else {
                            return Task::none();
                        };

                        let path = match validate_path(&state.dir, &path, siblings, true) {
                            Ok(path) => path,
                            Err(msg) => return msg,
                        };

                        state.path = path;
                    }
                    EpisodeEditMessage::PickPoster => {
                        return Task::perform(pick_image(), |path| {
                            Message::Home(HomeMessage::EpisodeEdit(EpisodeEditMessage::Poster(
                                path,
                            )))
                        });
                    }
                    EpisodeEditMessage::PickPath => {
                        let dir = state.dir.clone();

                        return Task::perform(pick_video(dir), |path| {
                            Message::Home(HomeMessage::EpisodeEdit(EpisodeEditMessage::Path(path)))
                        });
                    }
                    EpisodeEditMessage::Save => {
                        let State::Episode { episode, .. } = &self.state else {
                            return Task::none();
                        };

                        let mut updates = vec![];

                        if !state.invalid_name() && episode.item.name() != state.name() {
                            updates.push(MediaUpdateKind::Name(state.name().to_owned()))
                        }

                        let overview = state.overview.text();
                        if episode.item.synopsis() != overview {
                            updates.push(MediaUpdateKind::Overview(overview))
                        }

                        if let Some(ratings) = state
                            .ratings
                            .trim()
                            .parse::<f32>()
                            .ok()
                            .map(|rating| rating.clamp(0.0, 5.0))
                            && ratings != episode.item.rating().unwrap_or_default()
                        {
                            updates.push(MediaUpdateKind::Rating(ratings));
                        };

                        let status = if state.archive {
                            media::Status::Archived
                        } else {
                            media::Status::Normal
                        };
                        if episode.item.status != status {
                            updates.push(MediaUpdateKind::Status(status))
                        }

                        if state.watched {
                            updates
                                .push(MediaUpdateKind::MarkWatched(episode.item.watch_count() + 1))
                        }

                        if let Some(video_id) = state.selected_video
                            && episode.item.video_id != state.selected_video
                        {
                            updates.push(MediaUpdateKind::Video(video_id))
                        }

                        if let Some(audio_id) = state.selected_audio
                            && episode.item.audio_id != state.selected_audio
                        {
                            updates.push(MediaUpdateKind::Audio(audio_id))
                        }

                        if let Some(subtitle_id) = state.selected_sub
                            && episode.item.subtitle_id != state.selected_sub
                        {
                            updates.push(MediaUpdateKind::Subtitle(subtitle_id))
                        }

                        if let Some(source_id) = state.source.source_id(&state.source_id) {
                            updates.push(MediaUpdateKind::SourceId(source_id))
                        };

                        if state.path != episode.item.path {
                            updates.push(MediaUpdateKind::Path(state.path.display().to_string()))
                        }

                        let update = EpisodeUpdate {
                            id: state.id,
                            source: state.source,
                            updates,
                        };

                        let poster = match &state.poster {
                            Some(poster) => Message::PosterUpdate {
                                id: state.id.into(),
                                path: poster.clone(),
                            }
                            .tasked(),
                            None => Task::none(),
                        };

                        let msg = Message::EpisodeUpdate(update).tasked();
                        let close = self.close_modal();

                        return Task::batch([msg, close, poster]);
                    }
                }

                Task::none()
            }
            HomeMessage::RemoveCollection => {
                self.unfocus(now);
                let Some(Modal::RemoveCollection { id, .. }) = self.modal.as_ref() else {
                    return Task::none();
                };

                let Some((index, _)) = self
                    .collections
                    .iter()
                    .enumerate()
                    .find(|(_, collection)| collection.id == *id)
                else {
                    return Task::none();
                };

                let old = self.collections.remove(index);
                let remove = Message::RemoveCollection(old.id).tasked();

                self.command = false;

                Task::batch([remove, self.back(now, true), self.close_view(true, now)])
            }
            HomeMessage::RemoveCollectionItems(collection, items) => {
                self.unfocus(now);

                let remove = Message::RemoveCollectionItems { collection, items }.tasked();

                Task::batch([remove, self.content_refresh()])
            }
            HomeMessage::SearchMessage(ssg) => {
                let Some(Modal::Search(state, _)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match ssg {
                    SearchMessage::Search(mut search) => {
                        state.last_edit = Some(now);

                        let filter = search.find(":").and_then(|pos| {
                            SearchFilter::new(&search[0..pos]).map(|filter| (pos, filter))
                        });

                        match filter {
                            Some((pos, filter)) => {
                                search.replace_range(0..=pos, "");
                                state.filter = Some(filter);
                                state.search = search;

                                operation::focus(state.text_input.clone())
                            }
                            None => match state.filter {
                                Some(filter) if search.is_empty() && state.search.is_empty() => {
                                    state.filter = None;

                                    state.search = filter.to_str().to_owned();

                                    operation::focus(state.text_input.clone()).chain(
                                        operation::text_input::move_cursor_to_end(
                                            state.text_input.clone(),
                                        ),
                                    )
                                }
                                _ => {
                                    state.search = search;

                                    Task::none()
                                }
                            },
                        }
                    }
                    SearchMessage::ClearFilter => {
                        state.filter = None;

                        let focus = operation::focus(state.text_input.clone()).chain(
                            operation::text_input::move_cursor_to_end(state.text_input.clone()),
                        );

                        Task::batch([self.load(), focus])
                    }
                    SearchMessage::Load => self.load(),
                    SearchMessage::Searching => {
                        if state
                            .last_edit
                            .map(|last_edit| {
                                now.duration_since(last_edit) < Duration::from_millis(500)
                            })
                            .unwrap_or_default()
                        {
                            return Task::none();
                        }

                        if state.last_edit.is_none() {
                            return Task::none();
                        }

                        self.load()
                    }
                }
            }
            HomeMessage::CollectionAdd(csg) => {
                let Some(Modal::CollectionAdd(state)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match csg {
                    CollectionAddMessage::Toggle(selected, id) => {
                        if selected {
                            state.selected.remove(&id);
                        } else {
                            state.selected.insert(id);
                        }

                        Task::none()
                    }
                    CollectionAddMessage::Save => {
                        let mut new = state
                            .selected
                            .iter()
                            .filter_map(|collection| {
                                (!state.initial.contains(collection)).then_some((*collection, true))
                            })
                            .collect::<Vec<_>>();

                        let remove = state.initial.iter().filter_map(|init| {
                            let selected = state.selected.contains(init);
                            if !selected {
                                Some((*init, false))
                            } else {
                                None
                            }
                        });

                        new.extend(remove);

                        Task::batch([
                            Task::done(Message::ToggleMembership {
                                item: state.item,
                                collections: new,
                            }),
                            self.close_modal(),
                        ])
                    }
                }
            }
            HomeMessage::Selection(ssg) => {
                let Some(Modal::Selection(selected)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match ssg {
                    SelectionMessage::Select(item) => {
                        let new = !selected.contains(&item);

                        match (item, &mut self.state) {
                            (ItemId::Movie(id), State::Recent { movies, .. })
                            | (ItemId::Movie(id), State::Movies(movies))
                            | (ItemId::Movie(id), State::Collection { movies, .. })
                            | (ItemId::Movie(id), State::Directory { movies, .. }) => {
                                if let Some(media) =
                                    movies.iter_mut().find(|item| item.item.id == id)
                                {
                                    let archived =
                                        matches!(media.item.status, media::Status::Archived);

                                    if !archived {
                                        if new {
                                            selected.push(item);
                                        } else {
                                            selected.retain(|selected| *selected != item);
                                        }

                                        media.selected = new;
                                    }
                                }
                            }
                            (ItemId::Show(id), State::Recent { shows, .. })
                            | (ItemId::Show(id), State::Shows(shows))
                            | (ItemId::Show(id), State::Collection { shows, .. })
                            | (ItemId::Show(id), State::Directory { shows, .. }) => {
                                if let Some(media) =
                                    shows.iter_mut().find(|item| item.item.id == id)
                                {
                                    let archived =
                                        matches!(media.item.status, media::Status::Archived);

                                    if !archived {
                                        if new {
                                            selected.push(item);
                                        } else {
                                            selected.retain(|selected| *selected != item);
                                        }

                                        media.selected = new;
                                    }
                                }
                            }
                            (ItemId::Season(id), State::Show { seasons, .. })
                            | (ItemId::Season(id), State::Collection { seasons, .. }) => {
                                if let Some(media) =
                                    seasons.iter_mut().find(|item| item.item.id == id)
                                {
                                    let archived =
                                        matches!(media.item.status, media::Status::Archived);

                                    if !archived {
                                        if new {
                                            selected.push(item);
                                        } else {
                                            selected.retain(|selected| *selected != item);
                                        }

                                        media.selected = new;
                                    }
                                }
                            }
                            (ItemId::Episode(id), State::Season { episodes, .. })
                            | (ItemId::Episode(id), State::Collection { episodes, .. }) => {
                                if let Some(media) =
                                    episodes.iter_mut().find(|item| item.item.id == id)
                                {
                                    let archived =
                                        matches!(media.item.status, media::Status::Archived);

                                    if !archived {
                                        if new {
                                            selected.push(item);
                                        } else {
                                            selected.retain(|selected| *selected != item);
                                        }

                                        media.selected = new;
                                    }
                                }
                            }
                            (_, State::Loading)
                            | (_, State::Recent { .. })
                            | (_, State::Shows(_))
                            | (_, State::Movies(_))
                            | (_, State::Collections(_))
                            | (_, State::Wishlist(_))
                            | (_, State::Movie { .. })
                            | (_, State::Show { .. })
                            | (_, State::Season { .. })
                            | (_, State::Episode { .. })
                            | (_, State::Directory { .. }) => {}
                        }

                        self.update_page_scroll()
                    }
                    SelectionMessage::Cancel => {
                        match &mut self.state {
                            State::Loading
                            | State::Collections(_)
                            | State::Wishlist(_)
                            | State::Movie { .. }
                            | State::Episode { .. } => {}
                            State::Recent { movies, shows } => {
                                for media in movies {
                                    media.selected = false;
                                }
                                for media in shows {
                                    media.selected = false;
                                }
                            }
                            State::Movies(movies) => {
                                for media in movies {
                                    media.selected = false;
                                }
                            }
                            State::Shows(shows) => {
                                for media in shows {
                                    media.selected = false;
                                }
                            }
                            State::Show { seasons, .. } => {
                                for media in seasons {
                                    media.selected = false;
                                }
                            }
                            State::Season { episodes, .. } => {
                                for media in episodes {
                                    media.selected = false;
                                }
                            }
                            State::Collection {
                                movies,
                                shows,
                                seasons,
                                episodes,
                                ..
                            } => {
                                for media in movies {
                                    media.selected = false;
                                }
                                for media in shows {
                                    media.selected = false;
                                }
                                for media in seasons {
                                    media.selected = false;
                                }

                                for media in episodes {
                                    media.selected = false;
                                }
                            }
                            State::Directory { movies, shows, .. } => {
                                for media in movies {
                                    media.selected = false;
                                }
                                for media in shows {
                                    media.selected = false;
                                }
                            }
                        }

                        self.close_modal()
                    }
                    SelectionMessage::Play => {
                        let play = selected.to_vec();
                        let play = Message::PlayItems(play).tasked();
                        self.modal.close();

                        self.command = false;

                        Task::batch([play, self.close_view(true, now)])
                    }
                }
            }
            HomeMessage::Refetch { id, source } => {
                let msg = Message::RefetchMedia(id, source);

                Task::done(msg)
            }
            HomeMessage::RemoveMedia => {
                let Some(Modal::RemoveMedia { id, .. }) = self.modal.as_mut() else {
                    return Task::none();
                };

                let msg = Message::RemoveMedia(*id);

                let remove = Task::done(msg);

                self.command = false;

                Task::batch([self.back(now, true), remove, self.close_view(true, now)])
            }
            HomeMessage::RemoveWish => {
                let Some(Modal::RemoveWish { id, .. }) = self.modal.as_mut() else {
                    return Task::none();
                };

                let msg = Message::Wish(WishMessage::Delete(*id)).tasked();

                Task::batch([msg, self.close_view(true, now)])
            }
            HomeMessage::Trigger(tsg) => {
                let Some(Modal::CollectionTriggers {
                    id,
                    view_inserts,
                    itriggers,
                    dtriggers,
                    removed_inserts,
                    removed_deletes,
                }) = self.modal.as_mut()
                else {
                    return Task::none();
                };

                match tsg {
                    TriggerMessage::Tab => {
                        *view_inserts = !*view_inserts;
                        Task::none()
                    }
                    TriggerMessage::AddInsert => {
                        let new = InsertTrigger::new(
                            *id,
                            "Insert Rule",
                            Logic::default(),
                            triggers::Media::Movies,
                        );
                        itriggers.push((true, new, false, String::default(), String::default()));

                        Task::none()
                    }
                    TriggerMessage::AddDelete => {
                        let new = DeleteTrigger::new(
                            *id,
                            "Delete Rule",
                            Logic::default(),
                            triggers::Media::Movies,
                        );
                        dtriggers.push((true, new, false, String::default(), String::default()));

                        Task::none()
                    }
                    TriggerMessage::NameInsert(id, name) => {
                        if let Some((_, trigger, _, _, _)) = itriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            trigger.name = name;
                        }

                        Task::none()
                    }
                    TriggerMessage::NameDelete(id, name) => {
                        if let Some((_, trigger, _, _, _)) = dtriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            trigger.name = name;
                        }

                        Task::none()
                    }
                    TriggerMessage::MediaInsert(id, media) => {
                        if let Some((_, trigger, _, _, _)) = itriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            trigger.media = media;
                        }

                        Task::none()
                    }
                    TriggerMessage::MediaDelete(id, media) => {
                        if let Some((_, trigger, _, _, _)) = dtriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            trigger.media = media;
                        }

                        Task::none()
                    }
                    TriggerMessage::ROEInsert(id, checked) => {
                        if let Some((_, _, roe, _, _)) = itriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            *roe = checked;
                        }

                        Task::none()
                    }
                    TriggerMessage::ROEDelete(id, checked) => {
                        if let Some((_, _, roe, _, _)) = dtriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            *roe = checked;
                        }

                        Task::none()
                    }
                    TriggerMessage::ToggleROEInsert(id) => {
                        if let Some((_, _, roe, _, _)) = itriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            *roe = !*roe;
                        }

                        Task::none()
                    }
                    TriggerMessage::ToggleROEDelete(id) => {
                        if let Some((_, _, roe, _, _)) = dtriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            *roe = !*roe;
                        }

                        Task::none()
                    }
                    TriggerMessage::DuplicateInsert(id) => {
                        if let Some((idx, (open, trigger, roe, last, release))) = itriggers
                            .iter()
                            .enumerate()
                            .find(|(_, (_, trigger, _, _, _))| trigger.id == id)
                        {
                            let name = format!("{} - Copy", trigger.name);
                            let copy = InsertTrigger::new(
                                trigger.collection,
                                name,
                                trigger.logic.clone(),
                                trigger.media,
                            );

                            itriggers.insert(
                                idx + 1,
                                (*open, copy, *roe, last.clone(), release.clone()),
                            );
                        }

                        Task::none()
                    }
                    TriggerMessage::DuplicateDelete(id) => {
                        if let Some((idx, (open, trigger, roe, last, release))) = dtriggers
                            .iter()
                            .enumerate()
                            .find(|(_, (_, trigger, _, _, _))| trigger.id == id)
                        {
                            let name = format!("{} - Copy", trigger.name);
                            let copy = DeleteTrigger::new(
                                trigger.collection,
                                name,
                                trigger.logic.clone(),
                                trigger.media,
                            );

                            dtriggers.insert(
                                idx + 1,
                                (*open, copy, *roe, last.clone(), release.clone()),
                            );
                        }

                        Task::none()
                    }
                    TriggerMessage::RemoveInsert(id) => {
                        if let Some((idx, _)) = itriggers
                            .iter()
                            .enumerate()
                            .find(|(_, (_, trigger, _, _, _))| trigger.id == id)
                        {
                            let (_, trigger, _, _, _) = itriggers.remove(idx);
                            removed_inserts.push(trigger);
                        }

                        Task::none()
                    }
                    TriggerMessage::RemoveDelete(id) => {
                        if let Some((idx, _)) = dtriggers
                            .iter()
                            .enumerate()
                            .find(|(_, (_, trigger, _, _, _))| trigger.id == id)
                        {
                            let (_, trigger, _, _, _) = dtriggers.remove(idx);
                            removed_deletes.push(trigger);
                        }

                        Task::none()
                    }
                    TriggerMessage::ToggleExpandInsert(id, toggle) => {
                        if let Some((open, _, _, _, _)) = itriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            *open = toggle;
                        }

                        Task::none()
                    }
                    TriggerMessage::ToggleExpandDelete(id, toggle) => {
                        if let Some((open, _, _, _, _)) = dtriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        {
                            *open = toggle;
                        }

                        Task::none()
                    }
                    TriggerMessage::LogicInsert(id, lsg) => {
                        let Some((_, trigger, _, last, release)) = itriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        else {
                            return Task::none();
                        };

                        match lsg {
                            LogicMessage::Name(pattern) => {
                                if pattern.is_empty() {
                                    trigger.logic.name = None;
                                    return Task::none();
                                }

                                match trigger.logic.name.take() {
                                    Some((not, _)) => {
                                        trigger.logic.name = Some((not, pattern));
                                    }
                                    None => {
                                        trigger.logic.name = Some((false, pattern));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::NameComp(new) => {
                                if let Some((not, _)) = trigger.logic.name.as_mut() {
                                    *not = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Synopsis(pattern) => {
                                if pattern.is_empty() {
                                    trigger.logic.synopsis = None;
                                    return Task::none();
                                }

                                match trigger.logic.synopsis.take() {
                                    Some((not, _)) => {
                                        trigger.logic.synopsis = Some((not, pattern));
                                    }
                                    None => {
                                        trigger.logic.synopsis = Some((false, pattern));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::SynopsisComp(new) => {
                                if let Some((not, _)) = trigger.logic.synopsis.as_mut() {
                                    *not = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Tags(pattern) => {
                                if pattern.is_empty() {
                                    trigger.logic.tags = None;
                                    return Task::none();
                                }

                                match trigger.logic.tags.take() {
                                    Some((not, _)) => {
                                        trigger.logic.tags = Some((not, pattern));
                                    }
                                    None => {
                                        trigger.logic.tags = Some((false, pattern));
                                    }
                                };

                                if matches!(
                                    trigger.media,
                                    triggers::Media::Episodes | triggers::Media::Seasons
                                ) {
                                    trigger.media = triggers::Media::Shows;
                                }

                                Task::none()
                            }
                            LogicMessage::TagsComp(new) => {
                                if let Some((not, _)) = trigger.logic.tags.as_mut() {
                                    *not = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Dir(pattern) => {
                                if pattern.is_empty() {
                                    trigger.logic.dir = None;
                                    return Task::none();
                                }

                                match trigger.logic.dir.take() {
                                    Some((not, _)) => {
                                        trigger.logic.dir = Some((not, pattern));
                                    }
                                    None => {
                                        trigger.logic.dir = Some((false, pattern));
                                    }
                                };

                                if matches!(
                                    trigger.media,
                                    triggers::Media::Episodes | triggers::Media::Seasons
                                ) {
                                    trigger.media = triggers::Media::Shows;
                                }

                                Task::none()
                            }
                            LogicMessage::DirComp(new) => {
                                if let Some((not, _)) = trigger.logic.dir.as_mut() {
                                    *not = new;
                                }

                                Task::none()
                            }
                            LogicMessage::LastComp(new) => {
                                if let Some((comp, _)) = trigger.logic.last_watched.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Last(new) => {
                                *last = new.clone();
                                if new.is_empty() {
                                    trigger.logic.last_watched = None;
                                    last.clear();
                                    return Task::none();
                                }

                                let new = new.trim();

                                match humantime::parse_duration(new) {
                                    Ok(duration) => {
                                        if let Some(last_watched) = chrono::TimeDelta::from_std(
                                            duration,
                                        )
                                        .ok()
                                        .and_then(|duration| {
                                            chrono::Local::now().checked_sub_signed(duration)
                                        }) {
                                            *last = last_watched.format("%F %R").to_string();
                                            trigger.logic.last_watched =
                                                Some((Comparison::default(), last_watched))
                                        };

                                        Task::none()
                                    }
                                    Err(_) => {
                                        let Ok(last_watched) =
                                            chrono::NaiveDateTime::parse_from_str(new, "%F %R")
                                                .or_else(|_| {
                                                    chrono::NaiveDateTime::parse_from_str(new, "%F")
                                                })
                                        else {
                                            return Message::warn(format!("Invalid input: {new}"))
                                                .tasked();
                                        };

                                        let last_watched = last_watched.and_utc();

                                        *last = last_watched.format("%F %R").to_string();
                                        trigger.logic.last_watched =
                                            Some((Comparison::Equal, last_watched.into()));

                                        Task::none()
                                    }
                                }
                            }
                            LogicMessage::Duration(new) => {
                                if new.is_empty() {
                                    trigger.logic.duration = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<u64>() else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.duration.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.duration = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.duration = Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::DurationComp(new) => {
                                if let Some((comp, _)) = trigger.logic.duration.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Progress(new) => {
                                if new.is_empty() {
                                    trigger.logic.progress = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<f32>().map(|new| new.clamp(0.0, 1.0))
                                else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.progress.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.progress = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.progress = Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::ProgressComp(new) => {
                                if let Some((comp, _)) = trigger.logic.progress.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Watch(new) => {
                                if new.is_empty() {
                                    trigger.logic.watch_count = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<u32>() else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.watch_count.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.watch_count = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.watch_count =
                                            Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::WatchComp(new) => {
                                if let Some((comp, _)) = trigger.logic.watch_count.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Release(new) => {
                                *release = new.clone();
                                if new.is_empty() {
                                    trigger.logic.release = None;
                                    release.clear();
                                    return Task::none();
                                }

                                let new = new.trim();

                                match humantime::parse_duration(new) {
                                    Ok(duration) => {
                                        if let Some(new) = chrono::TimeDelta::from_std(duration)
                                            .ok()
                                            .and_then(|duration| {
                                                chrono::Local::now().checked_sub_signed(duration)
                                            })
                                        {
                                            *release = new.format("%F").to_string();
                                            trigger.logic.release =
                                                Some((Comparison::default(), new.date_naive()))
                                        };

                                        Task::none()
                                    }
                                    Err(_) => {
                                        let Ok(new) = chrono::DateTime::parse_from_str(new, "%F")
                                        else {
                                            return Message::warn(format!("Invalid input: {new}"))
                                                .tasked();
                                        };

                                        *release = new.format("%F").to_string();
                                        trigger.logic.release =
                                            Some((Comparison::Equal, new.date_naive()));

                                        Task::none()
                                    }
                                }
                            }
                            LogicMessage::ReleaseComp(new) => {
                                if let Some((comp, _)) = trigger.logic.release.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Rating(new) => {
                                if new.is_empty() {
                                    trigger.logic.rating = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<f32>().map(|value| value.clamp(0.0, 5.0))
                                else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.rating.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.rating = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.rating = Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::RatingComp(new) => {
                                if let Some((comp, _)) = trigger.logic.rating.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Comment(new) => {
                                if new.is_empty() {
                                    trigger.logic.comment = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<u32>() else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.comment.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.comment = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.comment = Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::CommentComp(new) => {
                                if let Some((comp, _)) = trigger.logic.comment.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                        }
                    }
                    TriggerMessage::LogicDelete(id, lsg) => {
                        let Some((_, trigger, _, last, release)) = dtriggers
                            .iter_mut()
                            .find(|(_, trigger, _, _, _)| trigger.id == id)
                        else {
                            return Task::none();
                        };

                        match lsg {
                            LogicMessage::Name(pattern) => {
                                if pattern.is_empty() {
                                    trigger.logic.name = None;
                                    return Task::none();
                                }

                                match trigger.logic.name.take() {
                                    Some((not, _)) => {
                                        trigger.logic.name = Some((not, pattern));
                                    }
                                    None => {
                                        trigger.logic.name = Some((false, pattern));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::NameComp(new) => {
                                if let Some((not, _)) = trigger.logic.name.as_mut() {
                                    *not = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Synopsis(pattern) => {
                                if pattern.is_empty() {
                                    trigger.logic.synopsis = None;
                                    return Task::none();
                                }

                                match trigger.logic.synopsis.take() {
                                    Some((not, _)) => {
                                        trigger.logic.synopsis = Some((not, pattern));
                                    }
                                    None => {
                                        trigger.logic.synopsis = Some((false, pattern));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::SynopsisComp(new) => {
                                if let Some((not, _)) = trigger.logic.synopsis.as_mut() {
                                    *not = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Tags(pattern) => {
                                if pattern.is_empty() {
                                    trigger.logic.tags = None;
                                    return Task::none();
                                }

                                match trigger.logic.tags.take() {
                                    Some((not, _)) => {
                                        trigger.logic.tags = Some((not, pattern));
                                    }
                                    None => {
                                        trigger.logic.tags = Some((false, pattern));
                                    }
                                };

                                if matches!(
                                    trigger.media,
                                    triggers::Media::Episodes | triggers::Media::Seasons
                                ) {
                                    trigger.media = triggers::Media::Shows;
                                }

                                Task::none()
                            }
                            LogicMessage::TagsComp(new) => {
                                if let Some((not, _)) = trigger.logic.tags.as_mut() {
                                    *not = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Dir(pattern) => {
                                if pattern.is_empty() {
                                    trigger.logic.dir = None;
                                    return Task::none();
                                }

                                match trigger.logic.dir.take() {
                                    Some((not, _)) => {
                                        trigger.logic.dir = Some((not, pattern));
                                    }
                                    None => {
                                        trigger.logic.dir = Some((false, pattern));
                                    }
                                };

                                if matches!(
                                    trigger.media,
                                    triggers::Media::Episodes | triggers::Media::Seasons
                                ) {
                                    trigger.media = triggers::Media::Shows;
                                }

                                Task::none()
                            }
                            LogicMessage::DirComp(new) => {
                                if let Some((not, _)) = trigger.logic.dir.as_mut() {
                                    *not = new;
                                }

                                Task::none()
                            }
                            LogicMessage::LastComp(new) => {
                                if let Some((comp, _)) = trigger.logic.last_watched.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Last(new) => {
                                *last = new.clone();
                                if new.is_empty() {
                                    trigger.logic.last_watched = None;
                                    last.clear();
                                    return Task::none();
                                }

                                let new = new.trim();

                                match humantime::parse_duration(new) {
                                    Ok(duration) => {
                                        if let Some(last_watched) = chrono::TimeDelta::from_std(
                                            duration,
                                        )
                                        .ok()
                                        .and_then(|duration| {
                                            chrono::Local::now().checked_sub_signed(duration)
                                        }) {
                                            *last = last_watched.format("%F %R").to_string();
                                            trigger.logic.last_watched =
                                                Some((Comparison::default(), last_watched))
                                        };

                                        Task::none()
                                    }
                                    Err(_) => {
                                        let Ok(last_watched) =
                                            chrono::NaiveDateTime::parse_from_str(new, "%F %R")
                                                .or_else(|_| {
                                                    chrono::NaiveDateTime::parse_from_str(new, "%F")
                                                })
                                        else {
                                            return Message::warn(format!("Invalid input: {new}"))
                                                .tasked();
                                        };

                                        let last_watched = last_watched.and_utc();
                                        *last = last_watched.format("%F %R").to_string();
                                        trigger.logic.last_watched =
                                            Some((Comparison::Equal, last_watched.into()));

                                        Task::none()
                                    }
                                }
                            }
                            LogicMessage::Duration(new) => {
                                if new.is_empty() {
                                    trigger.logic.duration = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<u64>() else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.duration.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.duration = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.duration = Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::DurationComp(new) => {
                                if let Some((comp, _)) = trigger.logic.duration.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Progress(new) => {
                                if new.is_empty() {
                                    trigger.logic.progress = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<f32>().map(|value| value.clamp(0.0, 1.0))
                                else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.progress.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.progress = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.progress = Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::ProgressComp(new) => {
                                if let Some((comp, _)) = trigger.logic.progress.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Watch(new) => {
                                if new.is_empty() {
                                    trigger.logic.watch_count = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<u32>() else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.watch_count.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.watch_count = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.watch_count =
                                            Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::WatchComp(new) => {
                                if let Some((comp, _)) = trigger.logic.watch_count.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Release(new) => {
                                *release = new.clone();
                                if new.is_empty() {
                                    trigger.logic.release = None;
                                    release.clear();
                                    return Task::none();
                                }

                                let new = new.trim();

                                match humantime::parse_duration(new) {
                                    Ok(duration) => {
                                        if let Some(new) = chrono::TimeDelta::from_std(duration)
                                            .ok()
                                            .and_then(|duration| {
                                                chrono::Local::now().checked_sub_signed(duration)
                                            })
                                        {
                                            *release = new.format("%F").to_string();
                                            trigger.logic.release =
                                                Some((Comparison::default(), new.date_naive()))
                                        };

                                        Task::none()
                                    }
                                    Err(_) => {
                                        let Ok(new) = chrono::DateTime::parse_from_str(new, "%F")
                                        else {
                                            return Message::warn(format!("Invalid input: {new}"))
                                                .tasked();
                                        };

                                        *release = new.format("%F").to_string();
                                        trigger.logic.release =
                                            Some((Comparison::Equal, new.date_naive()));

                                        Task::none()
                                    }
                                }
                            }
                            LogicMessage::ReleaseComp(new) => {
                                if let Some((comp, _)) = trigger.logic.release.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Rating(new) => {
                                if new.is_empty() {
                                    trigger.logic.rating = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<f32>().map(|value| value.clamp(0.0, 5.0))
                                else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.rating.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.rating = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.rating = Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::RatingComp(new) => {
                                if let Some((comp, _)) = trigger.logic.rating.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                            LogicMessage::Comment(new) => {
                                if new.is_empty() {
                                    trigger.logic.comment = None;
                                    return Task::none();
                                }

                                let new = new.trim();

                                let Ok(new) = new.parse::<u32>() else {
                                    let msg = Message::error(format!("Invalid input: {new}"), true);
                                    return Task::done(msg);
                                };

                                match trigger.logic.comment.take() {
                                    Some((comp, _)) => {
                                        trigger.logic.comment = Some((comp, new));
                                    }
                                    None => {
                                        trigger.logic.comment = Some((Comparison::default(), new));
                                    }
                                };

                                Task::none()
                            }
                            LogicMessage::CommentComp(new) => {
                                if let Some((comp, _)) = trigger.logic.comment.as_mut() {
                                    *comp = new;
                                }

                                Task::none()
                            }
                        }
                    }
                    TriggerMessage::GenerateDelete(id) => {
                        let Some((idx, (_, trigger, roe, last, release))) = itriggers
                            .iter()
                            .enumerate()
                            .find(|(_, (_, trigger, _, _, _))| trigger.id == id)
                        else {
                            return Task::none();
                        };

                        let name = format!("{} - Delete Rule", trigger.name);
                        let logic = trigger.logic.not();

                        let delete =
                            DeleteTrigger::new(trigger.collection, name, logic, trigger.media);

                        let idx = idx.min(dtriggers.len());

                        dtriggers.insert(idx, (true, delete, *roe, last.clone(), release.clone()));
                        *view_inserts = false;

                        Task::none()
                    }
                    TriggerMessage::Save => {
                        let inserts = itriggers
                            .iter()
                            .map(|(_, trigger, roe, _, _)| (trigger.clone(), *roe))
                            .collect();

                        let deletes = dtriggers
                            .iter()
                            .map(|(_, trigger, roe, _, _)| (trigger.clone(), *roe))
                            .collect();

                        let msg = Message::Triggers {
                            inserts,
                            deletes,
                            removed_inserts: removed_inserts.clone(),
                            removed_deletes: removed_deletes.clone(),
                        }
                        .tasked();

                        let close_modal = self.close_modal();

                        Task::batch([close_modal, msg])
                    }
                }
            }
            HomeMessage::CloseModal => self.close_modal(),
            HomeMessage::ModalToggled(open) => {
                if open {
                    self.update_page_scroll()
                } else {
                    self.close_view(true, now)
                }
            }
            HomeMessage::Back => self.back(now, false),
            HomeMessage::Forward => self.forward(now),
            HomeMessage::ToggleLayout => self.layout_toggle(),
            HomeMessage::Sort(ssg) => {
                match ssg {
                    SortMessage::AddSort(kind) => self.sort.push(kind),
                    SortMessage::RemoveSort(kind) => self.sort.remove(kind),
                    SortMessage::ReverseSort(kind) => self.sort.reverse_kind(kind),
                    SortMessage::Clear => self.sort.clear(),
                    SortMessage::ToggleReverse => self.sort.reverse(),
                }

                self.content_refresh()
            }
            HomeMessage::ToggleSort => {
                self.show_sorts = !self.show_sorts;
                if !self.show_sorts {
                    self.sorts_popover = false;
                }
                Task::none()
            }
            HomeMessage::ToggleFilter => {
                self.show_filters = !self.show_filters;
                Task::none()
            }
            HomeMessage::SortsPopover => {
                if self.show_sorts {
                    self.sorts_popover = !self.sorts_popover;
                }

                Task::none()
            }
            HomeMessage::Filter(fsg) => {
                match fsg {
                    FilterMessage::Mode => self.filters.mode.toggle(),
                    FilterMessage::ProgressKind(kind) => {
                        self.filters.progress.kind = kind;
                    }
                    FilterMessage::ProgressComp => {
                        self.filters.progress.comp.toggle();
                    }
                    FilterMessage::RatingKind(kind) => {
                        self.filters.rating.kind = kind;
                    }
                    FilterMessage::RatingComp => {
                        self.filters.rating.comp.toggle();
                    }
                    FilterMessage::CommentsNum(number) => {
                        let number = number.trim();
                        if number.is_empty() {
                            self.filters.comments = None;
                            return self.content_refresh();
                        }

                        let Ok(number) = number.parse::<u32>() else {
                            let msg = Message::error(format!("Invalid input: {number}"), true);
                            return Task::done(msg);
                        };

                        match self.filters.comments.as_mut() {
                            Some(comments) => {
                                comments.number = number;
                            }
                            None => {
                                self.filters.comments = Some(filter::Comments {
                                    number,
                                    comp: filter::Comp::default(),
                                })
                            }
                        }
                    }
                    FilterMessage::CommentsComp => {
                        if let Some(comments) = self.filters.comments.as_mut() {
                            comments.comp.toggle();
                        }
                    }
                    FilterMessage::DurationMinutes(minutes) => {
                        let minutes = minutes.trim();

                        if minutes.is_empty() {
                            if let Some(duration) = self.filters.duration.as_mut() {
                                duration.secs = (duration.secs / 3600) * 3600;
                                if duration.secs == 0 {
                                    self.filters.duration = None;
                                }
                            }

                            return self.content_refresh();
                        }

                        let Ok(minutes) = minutes.parse::<u64>() else {
                            let msg = Message::error(format!("Invalid input: {minutes}"), true);
                            return Task::done(msg);
                        };

                        let secs = minutes * 60;

                        match self.filters.duration.as_mut() {
                            Some(duration) => {
                                let hours = (duration.secs / 3600) * 3600;

                                duration.secs = hours + secs;
                            }
                            None => {
                                self.filters.duration = Some(filter::Duration {
                                    secs,
                                    comp: filter::Comp::default(),
                                });
                            }
                        }
                    }
                    FilterMessage::DurationHours(hours) => {
                        let hours = hours.trim();

                        if hours.is_empty() {
                            if let Some(duration) = self.filters.duration.as_mut() {
                                duration.secs %= 3600;
                                if duration.secs == 0 {
                                    self.filters.duration = None;
                                }
                            }

                            return self.content_refresh();
                        }

                        let Ok(hours) = hours.parse::<u64>() else {
                            let msg = Message::error(format!("Invalid input: {hours}"), true);
                            return Task::done(msg);
                        };

                        let secs = hours * 3600;

                        match self.filters.duration.as_mut() {
                            Some(duration) => {
                                let minutes = duration.secs % 3600;
                                duration.secs = secs + minutes;
                            }
                            None => {
                                self.filters.duration = Some(filter::Duration {
                                    secs,
                                    comp: filter::Comp::default(),
                                });
                            }
                        }
                    }
                    FilterMessage::DurationComp => {
                        if let Some(duration) = self.filters.duration.as_mut() {
                            duration.comp.toggle();
                        }
                    }
                    FilterMessage::ReleaseYear(year) => {
                        let year = year.trim();

                        if year.is_empty() {
                            self.filters.release = None;
                            return self.content_refresh();
                        }

                        let Ok(year) = year.parse::<i32>().map(|value| value.max(0)) else {
                            let msg = Message::error(format!("Invalid input: {year}"), true);
                            return Task::done(msg);
                        };

                        match self.filters.release.as_mut() {
                            Some(release) => release.year = year,
                            None => {
                                self.filters.release = Some(filter::Release {
                                    year,
                                    comp: filter::Comp::default(),
                                })
                            }
                        }
                    }
                    FilterMessage::ReleaseComp => {
                        if let Some(release) = self.filters.release.as_mut() {
                            release.comp.toggle();
                        }
                    }
                    FilterMessage::Clear => {
                        self.filters.clear();
                    }
                }

                self.content_refresh()
            }
            HomeMessage::NewCollection => {
                let (config, name_input) = CollectionConfig::new();

                let modal = Modal::CollectionConfig(config);
                self.modal.open(modal);
                let focus = operation::focus(name_input);

                Task::batch([focus, self.update_page_scroll()])
            }
            HomeMessage::Random => Task::done(Message::Random),
            HomeMessage::RefreshContent => self.content_refresh(),
            HomeMessage::Play(item) => {
                if self.modal.is_selection() {
                    Message::Home(HomeMessage::Selection(SelectionMessage::Select(item))).tasked()
                } else if self.command {
                    let selection =
                        Message::Home(HomeMessage::OpenView(ViewMessage::Selection)).tasked();

                    let selected =
                        Message::Home(HomeMessage::Selection(SelectionMessage::Select(item)))
                            .tasked();

                    selection.chain(selected)
                } else {
                    let close_view = self.close_view(true, now);
                    Task::batch([Task::done(Message::PlayItem(item)), close_view])
                }
            }
            HomeMessage::PlayCollection { id, items } => {
                Task::done(Message::PlayCollectionItems { id, items })
            }
            HomeMessage::WishHovered(id, is_hovered) => {
                let is_hovered = is_hovered && !self.modal.is_selection();

                let State::Wishlist(wishlist) = &mut self.state else {
                    return Task::none();
                };

                let Some(wish) = wishlist.iter_mut().find(|wish| wish.item.id == id) else {
                    return Task::none();
                };

                wish.go_mut(is_hovered, now);
                // todo
                self.focused.take();

                Task::none()
            }
            HomeMessage::Hovered(id, is_hovered) => {
                let selection = self.modal.is_selection();

                match (&mut self.state, id) {
                    (State::Loading, _)
                    | (State::Episode { .. }, _)
                    | (State::Movie { .. }, _)
                    | (State::Collections(_), _)
                    | (State::Directory { .. }, ItemId::Season(_))
                    | (State::Directory { .. }, ItemId::Episode(_)) => Task::none(),
                    (State::Wishlist(_), _) => Task::none(),
                    (State::Recent { shows, .. }, ItemId::Show(id)) => {
                        if let Some(show) = shows.iter_mut().find(|show| show.item.id == id) {
                            show.go_mut(is_hovered, selection, now);
                        };
                        self.focused = Some(ItemId::Show(id));
                        Task::none()
                    }
                    (State::Recent { movies, .. }, ItemId::Movie(id)) => {
                        if let Some(movie) = movies.iter_mut().find(|movie| movie.item.id == id) {
                            movie.go_mut(is_hovered, selection, now);
                        }

                        self.focused = Some(ItemId::Movie(id));
                        Task::none()
                    }
                    (State::Recent { .. }, _) => Task::none(),
                    (State::Shows(shows), ItemId::Show(id)) => {
                        if let Some(show) = shows.iter_mut().find(|show| show.item.id == id) {
                            show.go_mut(is_hovered, selection, now);
                        };

                        self.focused = Some(ItemId::Show(id));
                        Task::none()
                    }
                    (State::Shows(_), _) => Task::none(),
                    (State::Movies(movies), ItemId::Movie(id)) => {
                        if let Some(movie) = movies.iter_mut().find(|movie| movie.item.id == id) {
                            movie.go_mut(is_hovered, selection, now);
                        }

                        self.focused = Some(ItemId::Movie(id));
                        Task::none()
                    }
                    (State::Movies(_), _) => Task::none(),
                    (State::Show { seasons, .. }, ItemId::Season(id)) => {
                        if let Some(season) = seasons.iter_mut().find(|season| season.item.id == id)
                        {
                            season.go_mut(is_hovered, selection, now);
                        }
                        self.focused = Some(ItemId::Season(id));
                        Task::none()
                    }
                    (State::Show { .. }, _) => Task::none(),
                    (State::Season { episodes, .. }, ItemId::Episode(id)) => {
                        if let Some(episode) =
                            episodes.iter_mut().find(|episode| episode.item.id == id)
                        {
                            episode.go_mut(is_hovered, selection, now);
                        }

                        self.focused = Some(ItemId::Episode(id));
                        Task::none()
                    }
                    (State::Season { .. }, _) => Task::none(),
                    (State::Collection { shows, .. }, ItemId::Show(id)) => {
                        if let Some(show) = shows.iter_mut().find(|show| show.item.id == id) {
                            show.go_mut(is_hovered, selection, now);
                        };

                        self.focused = Some(ItemId::Show(id));
                        Task::none()
                    }
                    (State::Collection { movies, .. }, ItemId::Movie(id)) => {
                        if let Some(movie) = movies.iter_mut().find(|movie| movie.item.id == id) {
                            movie.go_mut(is_hovered, selection, now);
                        }

                        self.focused = Some(ItemId::Movie(id));
                        Task::none()
                    }
                    (State::Collection { seasons, .. }, ItemId::Season(id)) => {
                        if let Some(season) = seasons.iter_mut().find(|show| show.item.id == id) {
                            season.go_mut(is_hovered, selection, now);
                        };

                        self.focused = Some(ItemId::Season(id));
                        Task::none()
                    }
                    (State::Collection { episodes, .. }, ItemId::Episode(id)) => {
                        if let Some(episode) =
                            episodes.iter_mut().find(|episode| episode.item.id == id)
                        {
                            episode.go_mut(is_hovered, selection, now);
                        }

                        self.focused = Some(ItemId::Episode(id));
                        Task::none()
                    }
                    (State::Directory { shows, .. }, ItemId::Show(id)) => {
                        if let Some(show) = shows.iter_mut().find(|show| show.item.id == id) {
                            show.go_mut(is_hovered, selection, now);
                        };

                        self.focused = Some(ItemId::Show(id));
                        Task::none()
                    }
                    (State::Directory { movies, .. }, ItemId::Movie(id)) => {
                        if let Some(movie) = movies.iter_mut().find(|movie| movie.item.id == id) {
                            movie.go_mut(is_hovered, selection, now);
                        }

                        self.focused = Some(ItemId::Movie(id));
                        Task::none()
                    }
                }
            }
            HomeMessage::Shown(id, shown) => {
                //

                match (&mut self.state, id) {
                    (State::Loading, _)
                    | (State::Episode { .. }, _)
                    | (State::Movie { .. }, _)
                    | (State::Collections(_), _)
                    | (State::Directory { .. }, ItemId::Season(_))
                    | (State::Directory { .. }, ItemId::Episode(_)) => Task::none(),
                    (State::Wishlist(_), _) => Task::none(),
                    (State::Recent { shows, .. }, ItemId::Show(id)) => {
                        if let Some(show) = shows.iter_mut().find(|show| show.item.id == id) {
                            show.fade_in(shown, now);
                        };
                        Task::none()
                    }
                    (State::Recent { movies, .. }, ItemId::Movie(id)) => {
                        if let Some(movie) = movies.iter_mut().find(|movie| movie.item.id == id) {
                            movie.fade_in(shown, now);
                        }

                        Task::none()
                    }
                    (State::Recent { .. }, _) => Task::none(),
                    (State::Shows(shows), ItemId::Show(id)) => {
                        if let Some(show) = shows.iter_mut().find(|show| show.item.id == id) {
                            show.fade_in(shown, now);
                        };

                        Task::none()
                    }
                    (State::Shows(_), _) => Task::none(),
                    (State::Movies(movies), ItemId::Movie(id)) => {
                        if let Some(movie) = movies.iter_mut().find(|movie| movie.item.id == id) {
                            movie.fade_in(shown, now);
                        }

                        Task::none()
                    }
                    (State::Movies(_), _) => Task::none(),
                    (State::Show { seasons, .. }, ItemId::Season(id)) => {
                        if let Some(season) = seasons.iter_mut().find(|season| season.item.id == id)
                        {
                            season.fade_in(shown, now);
                        }
                        Task::none()
                    }
                    (State::Show { .. }, _) => Task::none(),
                    (State::Season { episodes, .. }, ItemId::Episode(id)) => {
                        if let Some(episode) =
                            episodes.iter_mut().find(|episode| episode.item.id == id)
                        {
                            episode.fade_in(shown, now);
                        }

                        Task::none()
                    }
                    (State::Season { .. }, _) => Task::none(),
                    (State::Collection { shows, .. }, ItemId::Show(id)) => {
                        if let Some(show) = shows.iter_mut().find(|show| show.item.id == id) {
                            show.fade_in(shown, now);
                        };

                        Task::none()
                    }
                    (State::Collection { movies, .. }, ItemId::Movie(id)) => {
                        if let Some(movie) = movies.iter_mut().find(|movie| movie.item.id == id) {
                            movie.fade_in(shown, now);
                        }

                        Task::none()
                    }
                    (State::Collection { seasons, .. }, ItemId::Season(id)) => {
                        if let Some(season) = seasons.iter_mut().find(|show| show.item.id == id) {
                            season.fade_in(shown, now);
                        };

                        Task::none()
                    }
                    (State::Collection { episodes, .. }, ItemId::Episode(id)) => {
                        if let Some(episode) =
                            episodes.iter_mut().find(|episode| episode.item.id == id)
                        {
                            episode.fade_in(shown, now);
                        }

                        Task::none()
                    }
                    (State::Directory { shows, .. }, ItemId::Show(id)) => {
                        if let Some(show) = shows.iter_mut().find(|show| show.item.id == id) {
                            show.fade_in(shown, now);
                        };

                        Task::none()
                    }
                    (State::Directory { movies, .. }, ItemId::Movie(id)) => {
                        if let Some(movie) = movies.iter_mut().find(|movie| movie.item.id == id) {
                            movie.fade_in(shown, now);
                        }

                        Task::none()
                    }
                }
            }
            HomeMessage::Scroll(scroll) => {
                self.scroll.offset = scroll.destination().absolute_offset();
                Task::none()
            }
            HomeMessage::AddCollection(item, collection) => {
                let close_modal = self.close_modal();
                let toggle = Task::done(Message::ToggleMembership {
                    item,
                    collections: vec![(collection, true)],
                });

                Task::batch([close_modal, toggle])
            }
            HomeMessage::WishCompletion(id) => {
                let State::Wishlist(wishlist) = &mut self.state else {
                    return Task::none();
                };

                let Some(wish) = wishlist
                    .iter_mut()
                    .find(|wish| wish.item.id == id)
                    .map(|wish| wish.item.as_mut())
                else {
                    return Task::none();
                };

                wish.completed = !wish.completed;

                Message::Wish(WishMessage::SetCompletion {
                    wish: id,
                    completed: wish.completed,
                })
                .tasked()
            }
            HomeMessage::GotoEpisode(season, number) => {
                Message::FetchEpisode(season, number).tasked()
            }
            HomeMessage::GotoSeason(show, number) => Message::FetchSeason(show, number).tasked(),
            HomeMessage::ScanShow(id) => Message::ScanShowDir(id).tasked(),
            HomeMessage::ScanSeason(id) => Message::ScanSeasonDir(id).tasked(),
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let searching = match self.modal.as_ref() {
            Some(Modal::Search(state, _)) => state.last_edit.is_some(),
            _ => false,
        };
        if searching {
            window::frames()
                .map(|_| Message::Home(HomeMessage::SearchMessage(SearchMessage::Searching)))
        } else {
            Subscription::none()
        }
    }

    pub fn layout(&mut self, layout: Layout) {
        self.layout = layout;
    }

    pub fn recents_limit(&mut self, recent_limit: Option<i32>) {
        self.recent_limit = recent_limit;
    }

    fn update_scroll(&mut self) -> Task<()> {
        scroll_to(self.scroll.id.clone(), self.scroll.offset)
    }

    pub fn update_page_scroll(&mut self) -> Task<Message> {
        match self.current_page_mut() {
            None | Some(Page::Home) => self.update_scroll().discard(),
            Some(page) => page.update_scroll().discard(),
        }
    }

    fn current_page(&self) -> Option<&Page> {
        self.current_page
            .as_ref()
            .and_then(|kind| self.pages.get(kind))
    }

    fn current_page_mut(&mut self) -> Option<&mut Page> {
        self.current_page
            .as_ref()
            .and_then(|kind| self.pages.get_mut(kind))
    }

    fn side_no_dirs(&self) -> impl Widget<HomeMessage> {
        let current = self.current_page().map(|page| page.kind());

        let collections = self
            .collections
            .iter()
            .filter_map(|collection| match collection.view {
                CollectionView::Pinned => {
                    let unicode = Icon::new(collection.icon).unicode();
                    let content = icon_button(
                        unicode,
                        &collection.name,
                        HomeMessage::Goto(PageKind::Collection(collection.id)),
                        current
                            .map(|kind| kind.is_collection(&collection.id))
                            .unwrap_or_default(),
                        Some(view_unicode(collection.view)),
                    )
                    .boxed();

                    Some(content)
                }
                CollectionView::Shown => {
                    let unicode = Icon::new(collection.icon).unicode();
                    let content = icon_button(
                        unicode,
                        &collection.name,
                        HomeMessage::Goto(PageKind::Collection(collection.id)),
                        current
                            .map(|kind| kind.is_collection(&collection.id))
                            .unwrap_or_default(),
                        None,
                    )
                    .boxed();

                    Some(content)
                }
                CollectionView::Hidden => None,
            });

        let collections = column!(
            icon_button(
                icons::HOME,
                "Home",
                HomeMessage::Goto(PageKind::Home),
                current.map(PageKind::is_home).unwrap_or_default(),
                None,
            ),
            icon_button(
                icons::MOVIE,
                "Movies",
                HomeMessage::Goto(Page::goto_movies()),
                current.map(PageKind::is_movies).unwrap_or_default(),
                None,
            ),
            icon_button(
                icons::SHOW,
                "Shows",
                HomeMessage::Goto(Page::goto_shows()),
                current.map(PageKind::is_shows).unwrap_or_default(),
                None,
            ),
        )
        .extend(collections)
        .push(
            icon_button(
                icons::ADD,
                "New collection",
                HomeMessage::NewCollection,
                false,
                None,
            )
            .boxed(),
        )
        .spacing(16.0)
        .width(Length::Fill);
        let collections = scrollable(collections)
            .width(Length::Fill)
            .height(Length::Fill);

        let bottom = column!(
            icon_button(
                icons::TODO,
                "Wishlist",
                HomeMessage::Goto(PageKind::Wishlist),
                self.current_page()
                    .map(Page::is_wishlist)
                    .unwrap_or_default(),
                None
            ),
            icon_button(
                icons::LIBRARY,
                "Collections",
                HomeMessage::Goto(PageKind::Collections),
                self.current_page()
                    .map(Page::is_collections)
                    .unwrap_or_default(),
                None
            ),
            icon_button(
                icons::SETTINGS,
                "Settings",
                HomeMessage::Settings,
                false,
                None
            )
        )
        .spacing(12.0);

        let content = column!(collections, rule::horizontal(1.0), bottom,)
            .spacing(4.0)
            .padding([0, 5])
            .height(Length::Fill);

        content
    }

    fn side_dirs(&self) -> impl Widget<HomeMessage> {
        let current = self.current_page().map(|page| page.kind());

        let collections = self
            .collections
            .iter()
            .filter_map(|collection| match collection.view {
                CollectionView::Pinned => {
                    let unicode = Icon::new(collection.icon).unicode();
                    let content = icon_button(
                        unicode,
                        &collection.name,
                        HomeMessage::Goto(PageKind::Collection(collection.id)),
                        current
                            .map(|kind| kind.is_collection(&collection.id))
                            .unwrap_or_default(),
                        Some(view_unicode(collection.view)),
                    );

                    Some(content)
                }
                CollectionView::Shown => {
                    let unicode = Icon::new(collection.icon).unicode();
                    let content = icon_button(
                        unicode,
                        &collection.name,
                        HomeMessage::Goto(PageKind::Collection(collection.id)),
                        current
                            .map(|kind| kind.is_collection(&collection.id))
                            .unwrap_or_default(),
                        None,
                    );

                    Some(content)
                }
                CollectionView::Hidden => None,
            });

        let directories = self.directories.iter().map(|dir| {
            let icon = if dir.is_movie() {
                icons::MOVIE
            } else {
                icons::SHOW
            };

            icon_button(
                icon,
                &dir.name,
                HomeMessage::Goto(PageKind::Directory(dir.id)),
                current
                    .map(|kind| kind.is_directory(&dir.id))
                    .unwrap_or_default(),
                None,
            )
        });

        let collections = column(directories)
            .extend(collections)
            .push(icon_button(
                icons::ADD,
                "New collection",
                HomeMessage::NewCollection,
                false,
                None,
            ))
            .spacing(12.0)
            .width(Length::Fill);

        let collections = scrollable(collections)
            .width(Length::Fill)
            .height(Length::Fill);

        let bottom = column!(
            icon_button(
                icons::MOVIE,
                "Movies",
                HomeMessage::Goto(Page::goto_movies()),
                current.map(PageKind::is_movies).unwrap_or_default(),
                None,
            ),
            icon_button(
                icons::SHOW,
                "Shows",
                HomeMessage::Goto(Page::goto_shows()),
                current.map(PageKind::is_shows).unwrap_or_default(),
                None,
            ),
            icon_button(
                icons::TODO,
                "Wishlist",
                HomeMessage::Goto(PageKind::Wishlist),
                current.map(PageKind::is_wishlist).unwrap_or_default(),
                None
            ),
            icon_button(
                icons::LIBRARY,
                "Collections",
                HomeMessage::Goto(PageKind::Collections),
                current.map(PageKind::is_collections).unwrap_or_default(),
                None
            ),
            icon_button(
                icons::SETTINGS,
                "Settings",
                HomeMessage::Settings,
                false,
                None
            )
        )
        .spacing(12.0);

        let content = column!(
            container(icon_button(
                icons::HOME,
                "Home",
                HomeMessage::Goto(PageKind::Home),
                current.map(PageKind::is_home).unwrap_or_default(),
                None,
            ))
            .padding(Padding::ZERO.bottom(12)),
            collections,
            rule::horizontal(1.0),
            bottom,
        )
        .spacing(4.0)
        .padding([0, 5])
        .height(Length::Fill);

        content
    }

    fn side(&self, show_dirs: bool) -> impl Widget<HomeMessage> {
        let header = {
            let color = |theme: &Theme| {
                let color = theme.schema().primary.base.color.scale_alpha(0.85);

                text::Style {
                    color: Some(color),
                    selection: None,
                }
            };

            let text = display("kino").style(color);

            container(
                row!(text)
                    .padding([5, 10])
                    .align_y(Vertical::Center)
                    .spacing(12.0),
            )
        };
        let content = if show_dirs {
            self.side_dirs().boxed()
        } else {
            self.side_no_dirs().boxed()
        };

        let content = column!(header, space::vertical().height(24.0), content,)
            .width(300.0)
            .height(Length::Fill);

        let content = container(content);

        content
    }

    fn empty_recents<'a>(&self) -> impl Widget<HomeMessage> + 'a {
        let comment = sized_medium("Nothing yet", P);

        let directive = sized_regular("Add a media directory to get started", H7);

        let action = button(sized_medium("Add Media", H7))
            .style(theme::button::weak_primary)
            .on_press(HomeMessage::Settings);

        let content = column!(comment, directive, action)
            .spacing(16)
            .align_x(Horizontal::Center);

        center(content)
    }

    fn recents<'a>(
        &self,
        now: Instant,
        movies: &'a [MovieItem],
        shows: &'a [ShowItem],
    ) -> impl Widget<HomeMessage> + 'a {
        if movies.is_empty() && shows.is_empty() {
            return self.empty_recents().boxed();
        }

        let movies = if movies.is_empty() {
            None
        } else {
            let label = h6("Recent Movies");

            let movies = movies.iter();

            let movies = match self.layout {
                Layout::Grid => {
                    let content = movies.map(|thumbnail| {
                        thumbnail.card(
                            now,
                            |id| HomeMessage::OpenView(ViewMessage::Add(ItemId::Movie(id))),
                            |id| HomeMessage::Goto(PageKind::Movie(id)),
                            |id, hovered| HomeMessage::Hovered(ItemId::Movie(id), hovered),
                            |id, shown| HomeMessage::Shown(ItemId::Movie(id), shown),
                            |id| HomeMessage::Play(ItemId::Movie(id)),
                        )
                    });

                    grid(content)
                        .spacing(16)
                        .fluid(MovieItem::WIDTH)
                        .height(grid::aspect_ratio(MovieItem::WIDTH, MovieItem::HEIGHT))
                        .boxed()
                }
                Layout::List => {
                    let content = movies.map(|thumbnail| {
                        thumbnail.list(
                            now,
                            |id| HomeMessage::OpenView(ViewMessage::Add(ItemId::Movie(id))),
                            |id| HomeMessage::Goto(PageKind::Movie(id)),
                            |id, hovered| HomeMessage::Hovered(ItemId::Movie(id), hovered),
                            |id, shown| HomeMessage::Shown(ItemId::Movie(id), shown),
                            |id| HomeMessage::Play(ItemId::Movie(id)),
                        )
                    });

                    column(content).spacing(16.0).boxed()
                }
                Layout::Compact => {
                    let content = movies.map(|thumbnail| {
                        thumbnail.compact(
                            now,
                            |id| HomeMessage::OpenView(ViewMessage::Add(ItemId::Movie(id))),
                            |id| HomeMessage::Goto(PageKind::Movie(id)),
                            |id, hovered| HomeMessage::Hovered(ItemId::Movie(id), hovered),
                            |id, shown| HomeMessage::Shown(ItemId::Movie(id), shown),
                            |id| HomeMessage::Play(ItemId::Movie(id)),
                        )
                    });

                    column(content).spacing(16.0).boxed()
                }
            };

            let content = column!(label, movies).spacing(10.0);

            Some(content)
        };

        let shows = if shows.is_empty() {
            None
        } else {
            let label = h6("Recent Shows");

            let shows = shows.iter();

            let shows: Element<'_, HomeMessage> = match self.layout {
                Layout::Grid => {
                    let shows = shows.map(|show| {
                        show.card(
                            now,
                            |id| HomeMessage::OpenView(ViewMessage::Add(ItemId::Show(id))),
                            |id| HomeMessage::Goto(PageKind::Show(id)),
                            |id, hovered| HomeMessage::Hovered(ItemId::Show(id), hovered),
                            |id, shown| HomeMessage::Shown(ItemId::Show(id), shown),
                            |id| HomeMessage::Play(ItemId::Show(id)),
                        )
                    });

                    grid(shows)
                        .spacing(16)
                        .fluid(ShowItem::WIDTH)
                        .height(grid::aspect_ratio(ShowItem::WIDTH, ShowItem::HEIGHT))
                        .boxed()
                }
                Layout::List => {
                    let content = shows.map(|thumbnail| {
                        thumbnail.list(
                            now,
                            |id| HomeMessage::OpenView(ViewMessage::Add(ItemId::Show(id))),
                            |id| HomeMessage::Goto(PageKind::Show(id)),
                            |id, hovered| HomeMessage::Hovered(ItemId::Show(id), hovered),
                            |id, shown| HomeMessage::Shown(ItemId::Show(id), shown),
                            |id| HomeMessage::Play(ItemId::Show(id)),
                        )
                    });

                    column(content).spacing(16.0).boxed()
                }
                Layout::Compact => {
                    let content = shows.map(|thumbnail| {
                        thumbnail.compact(
                            now,
                            |id| HomeMessage::OpenView(ViewMessage::Add(ItemId::Show(id))),
                            |id| HomeMessage::Goto(PageKind::Show(id)),
                            |id, hovered| HomeMessage::Hovered(ItemId::Show(id), hovered),
                            |id, shown| HomeMessage::Shown(ItemId::Show(id), shown),
                            |id| HomeMessage::Play(ItemId::Show(id)),
                        )
                    });

                    column(content).spacing(16.0).boxed()
                }
            };

            let content = column!(label, shows).spacing(10.0);

            Some(content)
        };

        let content = if matches!(self.layout, Layout::Grid) {
            scrollable(
                column!(movies, space::vertical(), shows)
                    .height(Length::Fill)
                    .spacing(40.0)
                    .padding(iced::Padding::new(16.0)),
            )
            .auto_scroll(true)
            .id(self.scroll.id.clone())
            .on_scroll(HomeMessage::Scroll)
        } else {
            scrollable(
                column!(movies, space::vertical(), shows)
                    .spacing(40.0)
                    .padding(Padding::new(10.0).bottom(0)),
            )
            .auto_scroll(true)
            .spacing(0.5)
            .id(self.scroll.id.clone())
            .on_scroll(HomeMessage::Scroll)
        };

        content.boxed()
    }

    fn navigation(&self) -> impl Widget<HomeMessage> {
        let can_back = !self.backward.is_empty();

        let can_forward = !self.forward.is_empty();

        let navigation = row!(
            icons::text_button(icons::BACK).on_press_maybe(can_back.then_some(HomeMessage::Back)),
            icons::text_button(icons::FORWARD)
                .on_press_maybe(can_forward.then_some(HomeMessage::Forward))
        )
        .spacing(5.0);

        navigation
    }

    fn filters_view(&self) -> impl Widget<HomeMessage> {
        let size = H8;
        let padding = Padding::new(3.0).horizontal(7.0);
        let spacing = 3.0;
        let picklist_font = medium_font();
        let input_font = mono_font();

        let vertical_rule = || container(rule::vertical(2.0)).height(20.0);
        let comp = |icon: char, msg: FilterMessage| {
            icons::sized_button(icon, size * RATIO)
                .padding([2, 5])
                .style(theme::button::accent)
                .on_press(HomeMessage::Filter(msg))
        };

        let progress = {
            let text = sized_medium("Progress", H8);
            let progress = pick_list(
                Some(self.filters.progress.kind),
                filter::ProgressKind::ALL,
                ToString::to_string,
            )
            .padding(padding)
            .on_select(|selected| HomeMessage::Filter(FilterMessage::ProgressKind(selected)))
            .width(60.0)
            .handle(picklist_handle(size))
            .font(picklist_font)
            .text_size(size);

            let comp = comp(
                comp_icon(self.filters.progress.comp),
                FilterMessage::ProgressComp,
            );

            row!(text, comp, progress)
                .spacing(spacing)
                .align_y(Vertical::Center)
        };

        let rating = {
            let text = sized_medium("Rating", H8);
            let rating = pick_list(
                Some(self.filters.rating.kind),
                filter::RatingKind::ALL,
                ToString::to_string,
            )
            .padding(padding)
            .font(picklist_font)
            .on_select(|selected| HomeMessage::Filter(FilterMessage::RatingKind(selected)))
            .width(52.0)
            .handle(picklist_handle(size))
            .text_size(size);

            let comp = comp(
                comp_icon(self.filters.rating.comp),
                FilterMessage::RatingComp,
            );

            row!(text, comp, rating)
                .spacing(spacing)
                .align_y(Vertical::Center)
        };

        let comments = {
            let text = sized_medium("Comments", H8);
            let icon = self
                .filters
                .comments
                .map(|comments| comp_icon(comments.comp))
                .unwrap_or(comp_icon(filter::Comp::default()));
            let comp = comp(icon, FilterMessage::CommentsComp);

            let content = self
                .filters
                .comments
                .map(|comments| comments.number.to_string())
                .unwrap_or_default();
            let input = text_input("", content)
                .width(44.0)
                .align_x(Horizontal::Right)
                .size(size)
                .font(input_font)
                .padding(padding)
                .on_input(|input| HomeMessage::Filter(FilterMessage::CommentsNum(input)));

            row!(text, comp, input)
                .spacing(spacing)
                .align_y(Vertical::Center)
        };

        let release = {
            let text = sized_medium("Release", H8);
            let icon = self
                .filters
                .release
                .map(|release| comp_icon(release.comp))
                .unwrap_or(comp_icon(filter::Comp::default()));
            let comp = comp(icon, FilterMessage::ReleaseComp);

            let content = self
                .filters
                .release
                .map(|release| release.year.to_string())
                .unwrap_or_default();
            let input = text_input("", content)
                .width(48.0)
                .align_x(Horizontal::Right)
                .font(input_font)
                .size(size)
                .padding(padding)
                .on_input(|input| HomeMessage::Filter(FilterMessage::ReleaseYear(input)));

            row!(text, comp, input)
                .spacing(spacing)
                .align_y(Vertical::Center)
        };

        let duration = {
            let hr = sized_regular("hrs", size);
            let min = sized_regular("mins", size);
            let text = sized_medium("Duration", H8);
            let icon = self
                .filters
                .duration
                .map(|duration| comp_icon(duration.comp))
                .unwrap_or(comp_icon(filter::Comp::default()));
            let comp = comp(icon, FilterMessage::DurationComp);

            let hours = self
                .filters
                .duration
                .map(|duration| format!("{}", duration.secs / 3600))
                .unwrap_or_default();
            let hours = text_input("", hours)
                .width(32.0)
                .size(size)
                .align_x(Horizontal::Right)
                .font(input_font)
                .padding(padding)
                .on_input(|input| HomeMessage::Filter(FilterMessage::DurationHours(input)));

            let minutes = self
                .filters
                .duration
                .map(|duration| format!("{}", (duration.secs % 3600) / 60))
                .unwrap_or_default();
            let minutes = text_input("", minutes)
                .width(32.0)
                .align_x(Horizontal::Right)
                .size(size)
                .font(input_font)
                .padding(padding)
                .on_input(|input| HomeMessage::Filter(FilterMessage::DurationMinutes(input)));

            let duration = row!(hours, hr, minutes, min)
                .spacing(4.0)
                .align_y(Vertical::Center);

            row!(text, comp, duration)
                .spacing(spacing)
                .align_y(Vertical::Center)
        };

        let mode = {
            let mode = sized_medium(self.filters.mode.to_string(), H8);

            let button = button(mode)
                .style(theme::button::background)
                .padding(padding)
                .on_press(HomeMessage::Filter(FilterMessage::Mode));

            tooltip(button, "Filter combination mode")
        };

        let clear = button(sized_medium("Clear", H8))
            .padding(padding)
            .style(theme::button::text)
            .on_press(HomeMessage::Filter(FilterMessage::Clear));

        let content = row!(
            progress,
            vertical_rule(),
            rating,
            vertical_rule(),
            comments,
            vertical_rule(),
            release,
            vertical_rule(),
            duration,
            vertical_rule(),
            mode,
            vertical_rule(),
            clear,
        )
        .spacing(8.0)
        .align_y(Vertical::Center)
        .wrap();

        content
    }

    #[allow(clippy::const_is_empty)]
    fn sort_view(&self) -> impl Widget<HomeMessage> {
        let size = H8;
        let vertical_rule = || container(rule::vertical(2.0)).height(20.0);
        let view_sort = |sort: SortKind, position: Option<(usize, bool)>| {
            let enable = position.is_none();
            let msg = if enable {
                HomeMessage::Sort(SortMessage::AddSort(sort))
            } else {
                HomeMessage::Sort(SortMessage::RemoveSort(sort))
            };

            let content = match position {
                Some((order, asc)) => {
                    let label = format!("{sort} {}", order + 1);
                    let content = sized_medium(label, H8);

                    let unicode = if asc { UPS } else { DOWNS };
                    let icon = icon(unicode).size(12.0);

                    let icon = button(icon)
                        .padding(0)
                        .on_press(HomeMessage::Sort(SortMessage::ReverseSort(sort)))
                        .style(theme::button::text_primary);

                    let content = row!(content, icon)
                        .spacing(2.0)
                        .align_y(Vertical::Center)
                        .boxed();

                    button(content)
                }
                None => {
                    let label = format!("{sort}");
                    let content = sized_regular(label, size).boxed();

                    button(content)
                }
            }
            .on_press(msg)
            .style(move |theme, status| {
                let default = if enable {
                    theme::button::background(theme, status)
                } else if SortKind::HIDDEN.is_empty() {
                    theme::button::neutral(theme, status)
                } else {
                    theme::button::subtle_primary(theme, status)
                };
                let border = default.border.width(2.0);

                button::Style { border, ..default }
            });

            content
        };

        let clear = button(h8("Clear"))
            .padding([2, 5])
            .style(theme::button::text)
            .on_press(HomeMessage::Sort(SortMessage::Clear));

        let reverse = button(h8("Reverse"))
            .padding([2, 5])
            .style(theme::button::text)
            .on_press(HomeMessage::Sort(SortMessage::ToggleReverse));

        let base = button(icon(ELLIPSIS_HOR).size(size))
            .on_press(HomeMessage::SortsPopover)
            .style(theme::button::text);

        let more = if SortKind::HIDDEN.is_empty() {
            empty()
        } else {
            popover(
                base,
                self.sorts_popover.then(|| {
                    container(
                        column(SortKind::HIDDEN.iter().map(|sort| {
                            let position = self.sort.position(*sort);

                            view_sort(*sort, position)
                        }))
                        .spacing(8),
                    )
                    .style(theme::container::nb)
                    .padding([3, 6])
                }),
            )
            .on_close(HomeMessage::SortsPopover)
            .boxed()
        };

        row!(
            h8("Sort by: "),
            row(SortKind::VISIBLE.iter().map(|sort| {
                let order = self.sort.position(*sort);
                view_sort(*sort, order)
            }))
            .spacing(5.0),
            if !SortKind::HIDDEN.is_empty() {
                vertical_rule().boxed()
            } else {
                empty()
            },
            if !SortKind::HIDDEN.is_empty() {
                more
            } else {
                empty()
            },
            vertical_rule(),
            reverse,
            clear,
        )
        .align_y(Vertical::Center)
        .spacing(8.0)
    }

    fn toolbar(&self) -> impl Widget<HomeMessage> {
        let size = P;

        let filter = {
            let icon = if self.show_filters {
                icons::CHEV_UP
            } else {
                icons::CHEV_DOWN
            };
            let icon = icons::icon(icon).size(size).line_height(0.5);
            let text = icons::icon(icons::FILTER).size(size);

            let content = row!(text, icon).spacing(2.0).align_y(Vertical::Center);

            tooltip(
                button(content)
                    .style(if self.filters.is_any() {
                        theme::button::background
                    } else {
                        theme::button::text_primary
                    })
                    .on_press(HomeMessage::ToggleFilter)
                    .padding([5, 5]),
                "Filter",
            )
        };

        let sort = {
            let icon = if self.show_sorts {
                icons::CHEV_UP
            } else {
                icons::CHEV_DOWN
            };
            let icon = icons::icon(icon).size(size).line_height(0.5);
            let text = icons::icon(icons::SORT).size(size);

            let content = row!(text, icon).spacing(2.0).align_y(Vertical::Center);

            tooltip(
                button(content)
                    .style(if self.sort.is_empty() {
                        theme::button::background
                    } else {
                        theme::button::text_primary
                    })
                    .on_press(HomeMessage::ToggleSort)
                    .padding([5, 5]),
                "Sort",
            )
        };

        let curr_filters = if !self.show_filters {
            empty()
        } else {
            self.filters_view().boxed()
        };

        let curr_sorts = if !self.show_sorts {
            empty()
        } else {
            self.sort_view().boxed()
        };

        let left = row!(filter, sort).align_y(Vertical::Center).spacing(10.0);

        let right = row!(
            tooltip(
                icons::sized_button(icons::REFRESH, size).on_press(HomeMessage::RefreshContent),
                "Refresh",
            ),
            tooltip(
                icons::sized_button(icons::RAND, size).on_press(HomeMessage::Random),
                "Random media",
            ),
            tooltip(
                icons::sized_button(self.layout.icon(), size).on_press(HomeMessage::ToggleLayout),
                self.layout.to_string(),
            ),
        )
        .align_y(Vertical::Center)
        .spacing(5.0);

        let tools = row!(left, space::horizontal(), right).width(Length::Fill);

        let sorts_rule = if self.show_sorts {
            rule::horizontal(0.75).boxed()
        } else {
            empty()
        };

        let filters_rule = if self.show_filters {
            rule::horizontal(0.75).boxed()
        } else {
            empty()
        };

        let tools = column!(tools, sorts_rule, curr_sorts, filters_rule, curr_filters)
            .width(Length::Fill)
            .spacing(2.0)
            .padding([2, 5]);

        let tools = column!(tools, rule::horizontal(1.0));

        let content = container(tools).width(Length::Fill);

        content
    }

    fn content_area(&self, now: Instant) -> impl Widget<HomeMessage> {
        let (title, items, item_name) = match &self.state {
            State::Recent { shows, movies } => {
                ("Recents".to_owned(), shows.len() + movies.len(), None)
            }
            State::Shows(shows) => {
                let shows = shows.len();
                let name = if shows > 1 { "shows" } else { "show" };

                ("Shows".to_owned(), shows, Some(name))
            }
            State::Movies(movies) => {
                let movies = movies.len();
                let name = if movies > 1 { "movies" } else { "movie" };

                ("Movies".to_owned(), movies, Some(name))
            }
            State::Show { show, seasons, .. } => {
                let seasons = seasons.len();
                let items = if seasons > 1 { "seasons" } else { "season" };
                let name = if matches!(show.item.status, media::Status::Archived) {
                    format!("{} - Archived", show.item.name())
                } else {
                    show.item.name().to_owned()
                };

                (name, seasons, Some(items))
            }
            State::Movie { movie, .. } => {
                let name = if matches!(movie.item.status, media::Status::Archived) {
                    format!("{} - Archived", movie.item.name())
                } else {
                    movie.item.name().to_owned()
                };

                (name, 0, Some("movie"))
            }
            State::Season {
                season, episodes, ..
            } => {
                let episodes = episodes.len();
                let items = if episodes > 1 { "episodes" } else { "episode" };
                let name = if matches!(season.item.status, media::Status::Archived) {
                    format!("{} - Archived", season.item.name())
                } else {
                    season.item.name().to_owned()
                };

                (name, episodes, Some(items))
            }
            State::Episode { episode, .. } => {
                let name = if matches!(episode.item.status, media::Status::Archived) {
                    format!("{} - Archived", episode.item.name())
                } else {
                    episode.item.name().to_owned()
                };

                (name, 0, Some("episode"))
            }
            State::Loading => ("Loading".to_owned(), 0, None),
            State::Collections(collections) => {
                let collections = collections.len();
                let name = if collections > 1 {
                    "collections"
                } else {
                    "collection"
                };

                ("Collections".to_owned(), collections, Some(name))
            }
            State::Wishlist(wishlist) => {
                let wishes = wishlist.len();
                let name = if wishes > 1 { "wishes" } else { "wish" };

                ("Wishlist".to_owned(), wishes, Some(name))
            }
            State::Collection {
                collection,
                itriggers: _itriggers,
                dtriggers: _dtriggers,
                movies,
                shows,
                seasons,
                episodes,
            } => (
                collection.collection.name.clone(),
                movies.len() + shows.len() + seasons.len() + episodes.len(),
                None,
            ),
            State::Directory { dir, shows, movies } => {
                let items = shows.len() + movies.len();
                let name = if dir.is_movie() {
                    if items > 1 { "movie" } else { "movies" }
                } else {
                    if items > 1 { "show" } else { "shows" }
                };

                (dir.name.clone(), items, Some(name))
            }
        };

        let item_name = match item_name {
            Some(name) => name,
            None => {
                if items > 1 {
                    "items"
                } else {
                    "item"
                }
            }
        };

        let title = container(sized_bold(title, H4).ellipsis(text::Ellipsis::End))
            .center_x(Length::FillPortion(7))
            .center_y(40);

        let search =
            sized_button(icons::SEARCH, H6).on_press(HomeMessage::OpenView(ViewMessage::Search));

        let top = row!(
            self.navigation(),
            space::horizontal(),
            title,
            space::horizontal(),
            search,
        )
        .spacing(5.0)
        .padding(Padding::ZERO.right(5))
        .align_y(Vertical::Center)
        .width(Length::Fill);

        let top = container(column!(top, rule::horizontal(1.0),));

        let content_area = container(self.content(now))
            .height(Length::Fill)
            .width(Length::Fill);

        let show_tools = self
            .current_page()
            .map(|page| page.show_tools())
            .unwrap_or(true);

        let status = if items > 0 || self.scanning {
            let size = H8;
            let padding = Padding::new(3.0).right(10);

            let items = sized_medium(format!("{items} {item_name}"), size);

            let scanning = if self.scanning {
                let label = sized_medium("Scanning Directories", size);

                let throbber = throbber::circular().radius(20.0).bar_height(2.0);

                Some(row!(throbber, label).spacing(4.0).align_y(Vertical::Center))
            } else {
                None
            };

            let content = row!(scanning, space::horizontal(), items).align_y(Vertical::Center);

            Some(
                container(content)
                    .width(Length::Fill)
                    .align_y(Vertical::Center)
                    .align_x(Horizontal::Right)
                    .padding(padding)
                    .style(|theme| {
                        let default = theme::container::bb(theme);
                        let border = default.border.rounded(0);
                        let background = default.background.map(|back| back.scale_alpha(0.5));

                        container::Style {
                            background,
                            border,
                            ..default
                        }
                    }),
            )
        } else {
            None
        };

        let content_area = stack![content_area, bottom(status)];

        let content = container(column!(
            top,
            if show_tools {
                self.toolbar().boxed()
            } else {
                empty()
            },
            content_area,
        ))
        .clip(true)
        .height(Length::Fill)
        .width(Length::Fill);

        content
    }

    pub fn content(&self, now: Instant) -> impl Widget<HomeMessage> {
        match (&self.state, self.current_page()) {
            (State::Loading, _) => {
                center(throbber::circular().radius(60.0).bar_height(5.0)).boxed()
            }
            (State::Recent { shows, movies }, Some(Page::Home)) => {
                self.recents(now, movies, shows).boxed()
            }
            (State::Shows(shows), Some(Page::Shows(page))) => page
                .view(now, self.layout, shows.iter())
                .map(HomeMessage::Shows)
                .boxed(),
            (State::Movies(movies), Some(Page::Movies(page))) => page
                .view(now, self.layout, movies.iter())
                .map(HomeMessage::Movies)
                .boxed(),
            (State::Collections(collections), Some(Page::Collections(page))) => page
                .view(collections.iter(), now)
                .map(HomeMessage::Collections)
                .boxed(),
            // todo: Needed?
            (State::Collections(_), None) => center("Loading").boxed(),
            (State::Wishlist(_), None) => center("Loading").boxed(),
            (State::Wishlist(wishlist), Some(Page::Wishlist(page))) => page
                .view(wishlist.iter(), now)
                .map(HomeMessage::Wishlist)
                .boxed(),
            (
                State::Episode {
                    episode,
                    memberships,
                    videos,
                    audio,
                    subtitles,
                    dir: _dir,
                    siblings: _unused,
                },
                Some(Page::Episode { page, .. }),
            ) => {
                let video = videos
                    .iter()
                    .find(|video| Some(video.id) == episode.item.video_id);
                let audio = audio
                    .iter()
                    .find(|audio| Some(audio.id) == episode.item.audio_id);
                let subtitle = subtitles
                    .iter()
                    .find(|subtitle| Some(subtitle.id) == episode.item.subtitle_id);

                page.view(
                    episode,
                    memberships.iter().peekable(),
                    video,
                    audio,
                    subtitle,
                )
                .map(HomeMessage::EpisodePage)
                .boxed()
            }
            (
                State::Movie {
                    movie,
                    memberships,
                    videos,
                    audio,
                    subtitles,
                    siblings: _unused,
                },
                Some(Page::Movie { page, .. }),
            ) => {
                let video = videos
                    .iter()
                    .find(|video| Some(video.id) == movie.item.video_id);
                let audio = audio
                    .iter()
                    .find(|audio| Some(audio.id) == movie.item.audio_id);
                let subtitle = subtitles
                    .iter()
                    .find(|subtitle| Some(subtitle.id) == movie.item.subtitle_id);

                page.view(movie, memberships.iter().peekable(), video, audio, subtitle)
                    .map(HomeMessage::MoviePage)
                    .boxed()
            }
            (
                State::Season {
                    season,
                    episodes,
                    memberships,
                    dir: _show,
                    siblings: _unused,
                },
                Some(Page::Season { page, .. }),
            ) => page
                .view(
                    now,
                    self.layout,
                    season,
                    episodes.iter(),
                    memberships.iter().peekable(),
                )
                .map(HomeMessage::SeasonPage)
                .boxed(),
            (
                State::Show {
                    show,
                    seasons,
                    memberships,
                    siblings: _unused,
                },
                Some(Page::Show { page, .. }),
            ) => page
                .view(
                    now,
                    self.layout,
                    show,
                    seasons.iter(),
                    memberships.iter().peekable(),
                )
                .map(HomeMessage::ShowPage)
                .boxed(),
            (
                State::Collection {
                    collection,
                    itriggers: _itriggers,
                    dtriggers: _dtriggers,
                    shows,
                    movies,
                    seasons,
                    episodes,
                },
                Some(Page::Collection {
                    collection: page, ..
                }),
            ) => page
                .view(
                    now,
                    self.layout,
                    collection,
                    movies.iter().peekable(),
                    shows.iter().peekable(),
                    seasons.iter().peekable(),
                    episodes.iter().peekable(),
                )
                .map(HomeMessage::Collection)
                .boxed(),
            (State::Directory { dir, shows, movies }, Some(Page::Directory { dir: page, .. })) => {
                page.view(
                    now,
                    self.layout,
                    dir,
                    movies.iter().peekable(),
                    shows.iter().peekable(),
                )
                .map(HomeMessage::Directory)
                .boxed()
            }
            unreached => {
                todo!("{unreached:?}")
            }
        }
    }

    pub fn view(&self, theme: &Theme, now: Instant, show_dirs: bool) -> Element<'_, HomeMessage> {
        let content = container(
            row!(self.side(show_dirs), self.content_area(now))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(0),
        )
        .style(theme::container::bb);

        fn modalize<'a>(
            content: impl Widget<HomeMessage> + 'a,
            overlay: impl Widget<HomeMessage> + 'a,
            toggle: bool,
        ) -> modal::Modal<'a, HomeMessage, Theme> {
            modal(content, overlay)
                .toggle(toggle)
                .on_complete(HomeMessage::ModalToggled)
                .position(modal::Position::Center)
                .on_blur(HomeMessage::CloseModal)
        }

        fn default<'a>(content: impl Widget<HomeMessage> + 'a) -> Element<'a, HomeMessage> {
            modalize(content, empty(), false).passthrough(true).boxed()
        }

        match self.modal.view() {
            None => default(content),
            Some((view, toggle)) => match view {
                Modal::CollectionConfig(config) => modalize(content, draw_config(config), toggle),
                Modal::Search(state, collection) => modalize(
                    content,
                    draw_search(state, *collection, theme, collection.is_none()),
                    toggle,
                ),
                Modal::CollectionAdd(state) => modalize(
                    content,
                    draw_collection_add(
                        state,
                        self.collections.iter(),
                        self.collections.is_empty(),
                    ),
                    toggle,
                ),
                Modal::RemoveMedia { name, .. } => modalize(
                    content,
                    draw_delete_confirm(name, HomeMessage::RemoveMedia),
                    toggle,
                ),
                Modal::RemoveCollection { name, .. } => modalize(
                    content,
                    draw_delete_confirm(name, HomeMessage::RemoveCollection),
                    toggle,
                ),
                Modal::CollectionTriggers {
                    itriggers,
                    dtriggers,
                    view_inserts,
                    id: _id,
                    removed_inserts: _removed_inserts,
                    removed_deletes: _removed_deletes,
                } => modalize(
                    content,
                    draw_collection_triggers(*view_inserts, itriggers, dtriggers),
                    toggle,
                ),
                Modal::Selection(selected) => {
                    let selection =
                        container(draw_selection(selected.len())).style(theme::container::dark);

                    modalize(content, selection, toggle)
                        .passthrough(true)
                        .on_blur_maybe(None)
                        .style(|theme| {
                            let default = theme::modal::default(theme);
                            let blur = default.blur.scale_alpha(0.2);

                            modal::Style { blur }
                        })
                        .right()
                }
                Modal::WishNew(state) => modalize(content, draw_wishlist(state), toggle),
                Modal::WishDrawer(id) => {
                    let State::Wishlist(wishlist) = &self.state else {
                        return default(content);
                    };

                    let Some(wish) = wishlist.iter().find(|wish| wish.item.id == *id) else {
                        return default(content);
                    };

                    let overlay = draw_wish(wish, now);

                    modalize(content, overlay, toggle)
                }
                Modal::RemoveWish { name, .. } => modalize(
                    content,
                    draw_delete_confirm(name, HomeMessage::RemoveWish),
                    toggle,
                ),
                Modal::MovieEdit(state) => {
                    let State::Movie {
                        movie,
                        subtitles,
                        audio,
                        videos,
                        ..
                    } = &self.state
                    else {
                        return default(content);
                    };

                    if movie.item.id != state.id {
                        return default(content);
                    }

                    let dirs = self
                        .directories
                        .iter()
                        .filter(|dir| matches!(dir.media_type, MediaType::Movies));

                    modalize(
                        content,
                        draw_movie_edit(state, videos, audio, subtitles, dirs),
                        toggle,
                    )
                    .right()
                }
                Modal::ShowEdit(state) => {
                    let State::Show { show, .. } = &self.state else {
                        return default(content);
                    };

                    if show.item.id != state.id {
                        return default(content);
                    }

                    let dirs = self
                        .directories
                        .iter()
                        .filter(|dir| matches!(dir.media_type, MediaType::Shows));

                    modalize(content, draw_show_edit(state, dirs), toggle).right()
                }
                Modal::SeasonEdit(state) => {
                    let State::Season { season, .. } = &self.state else {
                        return default(content);
                    };

                    if season.item.id != state.id {
                        return default(content);
                    }

                    modalize(content, draw_season_edit(state), toggle).right()
                }
                Modal::EpisodeEdit(state) => {
                    let State::Episode {
                        episode,
                        subtitles,
                        audio,
                        videos,
                        ..
                    } = &self.state
                    else {
                        return default(content);
                    };

                    if episode.item.id != state.id {
                        return default(content);
                    }

                    modalize(
                        content,
                        draw_episode_edit(state, videos, audio, subtitles),
                        toggle,
                    )
                    .right()
                }
            }
            .boxed(),
        }
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        match &self.state {
            State::Loading => false,
            State::Recent { shows, movies } => {
                let shows = shows.iter().any(|show| show.is_animating(now));
                let movies = movies.iter().any(|movie| movie.is_animating(now));

                shows || movies
            }
            State::Shows(shows) => shows.iter().any(|show| show.is_animating(now)),
            State::Movies(movies) => movies.iter().any(|movie| movie.is_animating(now)),
            State::Show { seasons, .. } => seasons.iter().any(|season| season.is_animating(now)),
            State::Season { episodes, .. } => {
                episodes.iter().any(|episode| episode.is_animating(now))
            }
            State::Collections(collections) => collections
                .iter()
                .any(|collection| collection.is_animating(now)),
            State::Wishlist(wishlist) => wishlist.iter().any(|wish| wish.is_animating(now)),
            State::Movie { movie, .. } => movie.is_animating(now),
            State::Episode { episode, .. } => episode.is_animating(now),
            State::Collection {
                collection,
                shows,
                movies,
                seasons,
                episodes,
                ..
            } => {
                collection.is_animating(now)
                    || shows.iter().any(|show| show.is_animating(now))
                    || movies.iter().any(|movie| movie.is_animating(now))
                    || seasons.iter().any(|season| season.is_animating(now))
                    || episodes.iter().any(|episode| episode.is_animating(now))
            }
            State::Directory { shows, movies, .. } => {
                shows.iter().any(|show| show.is_animating(now))
                    || movies.iter().any(|movie| movie.is_animating(now))
            }
        }
    }

    pub fn back(&mut self, now: Instant, clear: bool) -> Task<Message> {
        self.unfocus(now);

        let close_modal = if self.modal.is_selection() {
            Task::none()
        } else {
            self.close_view(true, now)
        };

        let Some(new) = self.backward.pop() else {
            return close_modal;
        };

        let (task, msg) = match self.current_page.take() {
            Some(current) => {
                self.state = State::Loading;
                if clear {
                    self.forward.clear();
                } else {
                    self.forward.push(current);
                }

                let page = self
                    .pages
                    .get_mut(&new)
                    .expect("Page cannot be in back without being recorded first");
                self.current_page = Some(new);
                let task = page.update_scroll().map(|_| Message::None);
                let limit = if matches!(new, PageKind::Home) {
                    self.recent_limit
                } else {
                    None
                };

                (task, fetch_kind(new, self.filters, self.sort, limit, None))
            }
            None => {
                unreachable!("current page is always non-empty");
            }
        };

        Task::batch([msg.tasked(), task, close_modal])
    }

    pub fn forward(&mut self, now: Instant) -> Task<Message> {
        self.unfocus(now);

        let close_modal = if self.modal.is_selection() {
            Task::none()
        } else {
            self.close_view(true, now)
        };

        let Some(new) = self.forward.pop() else {
            return close_modal;
        };

        let (task, msg) = match self.current_page.take() {
            Some(current) => {
                self.backward.push(current);

                self.state = State::Loading;
                let page = self
                    .pages
                    .get_mut(&new)
                    .expect("Page cannot be in forward without being recorded");

                self.current_page = Some(new);
                let task = page.update_scroll().map(|_| Message::None);
                let limit = if matches!(new, PageKind::Home) {
                    self.recent_limit
                } else {
                    None
                };

                (task, fetch_kind(new, self.filters, self.sort, limit, None))
            }
            None => {
                unreachable!("current page is always non-empty");
            }
        };

        Task::batch([msg.tasked(), task, close_modal])
    }

    pub fn content_refresh(&mut self) -> Task<Message> {
        let (id, limit) = match &self.state {
            State::Loading => return Task::none(),
            State::Recent { .. } => (FetchId::Recents, self.recent_limit),
            State::Movies(_) => (FetchId::Movies, None),
            State::Shows(_) => (FetchId::Shows, None),
            State::Show { show, .. } => (FetchId::Show(show.item.id), None),
            State::Season { season, .. } => (FetchId::Season(season.item.id), None),
            State::Episode { episode, .. } => (FetchId::Episode(episode.item.id), None),
            State::Movie { movie, .. } => (FetchId::Movie(movie.item.id), None),
            State::Collections(_) => (FetchId::Collections, None),
            State::Wishlist(_) => (FetchId::Wishlist, None),
            State::Collection { collection, .. } => {
                (FetchId::Collection(collection.collection.id), None)
            }
            State::Directory { dir, .. } => (FetchId::Directory(dir.id), None),
        };

        self.state = State::Loading;

        let msg = fetch_kind_aux(id, self.filters, self.sort, limit, None);

        Task::done(msg)
    }

    pub fn refresh(&mut self) -> Task<Message> {
        let rsg = Message::Fetch {
            id: FetchId::CollectionsSimple,
            filters: self.filters,
            sort: self.sort,
            limit: None,
            offset: None,
        };
        let rsg = Task::done(rsg);

        let dsg = Message::Fetch {
            id: FetchId::Directories,
            filters: self.filters,
            sort: self.sort,
            limit: None,
            offset: None,
        }
        .tasked();

        Task::batch([dsg, rsg, self.content_refresh()])
    }

    fn layout_toggle(&mut self) -> Task<Message> {
        self.layout = match self.layout {
            Layout::Grid => Layout::List,
            Layout::List => Layout::Compact,
            Layout::Compact => Layout::Grid,
        };

        Task::done(Message::Layout(self.layout))
    }

    fn close_modal(&mut self) -> Task<Message> {
        self.modal.close();

        Task::none()
    }

    fn close_view(&mut self, clear_selection: bool, now: Instant) -> Task<Message> {
        let scroll = self.update_page_scroll();
        self.unfocus(now);

        if !clear_selection && self.modal.is_selection() {
            self.command = true;
            return scroll;
        }

        self.command = false;
        self.modal.take();

        scroll
    }

    pub fn goto(&mut self, kind: PageKind, now: Instant) -> Task<Message> {
        self.unfocus(now);
        if let Some(current) = self.current_page
            && current == kind
        {
            return self.close_view(false, now);
        }

        let close_view = self.close_view(false, now);

        if let Some(old) = self.current_page.replace(kind) {
            self.backward.push(old)
        };
        self.forward.clear();
        self.state = State::Loading;

        let limit = if matches!(kind, PageKind::Home) {
            self.recent_limit
        } else {
            None
        };
        let msg = fetch_kind(kind, self.filters, self.sort, limit, None).tasked();

        if let Some(page) = self.pages.get_mut(&kind) {
            let scroll = page.update_scroll().discard();

            let tsk = msg.chain(scroll);

            return Task::batch([tsk, close_view]);
        }

        let task = match kind {
            PageKind::Home => self.update_scroll().discard(),
            PageKind::Movies => {
                let (movies, task) = Movies::boot();

                self.pages.insert(kind, Page::Movies(movies));

                task.map(|msg| Message::Home(HomeMessage::Movies(msg)))
            }
            PageKind::Shows => {
                let (shows, tasks) = TvShows::boot();

                self.pages.insert(kind, Page::Shows(shows));

                tasks.map(|ssg| Message::Home(HomeMessage::Shows(ssg)))
            }
            PageKind::Movie(id) => {
                let (movie, task) = MoviePage::boot(id);

                self.pages.insert(kind, Page::Movie { page: movie, id });

                task.map(|msg| Message::Home(HomeMessage::MoviePage(msg)))
            }
            PageKind::Episode(id) => {
                let (episode, task) = EpisodePage::boot(id);

                self.pages.insert(kind, Page::Episode { page: episode, id });

                task.map(|esg| Message::Home(HomeMessage::EpisodePage(esg)))
            }
            PageKind::Show(id) => {
                let (show, task) = ShowPage::boot(id);

                self.pages.insert(kind, Page::Show { id, page: show });

                task.map(|ssg| Message::Home(HomeMessage::ShowPage(ssg)))
            }
            PageKind::Season(id) => {
                let (season, task) = SeasonPage::boot(id);

                self.pages.insert(kind, Page::Season { id, page: season });

                task.map(|ssg| Message::Home(HomeMessage::SeasonPage(ssg)))
            }
            PageKind::Collection(id) => {
                let (collection, tasks) = CollectionPage::boot(id);

                self.pages.insert(kind, Page::Collection { collection, id });

                tasks.map(|csg| Message::Home(HomeMessage::Collection(csg)))
            }
            PageKind::Directory(id) => {
                let (dir, tasks) = DirectoryPage::boot(id);

                self.pages.insert(kind, Page::Directory { dir, id });

                tasks.map(|dsg| Message::Home(HomeMessage::Directory(dsg)))
            }
            PageKind::Collections => {
                let (collections, task) = Collections::boot();

                self.pages.insert(kind, Page::Collections(collections));

                task.map(|csg| Message::Home(HomeMessage::Collections(csg)))
            }

            PageKind::Wishlist => {
                let (wishlist, tasks) = Wishlist::boot();
                self.pages.insert(kind, Page::Wishlist(wishlist));

                tasks.map(|wsg| Message::Home(HomeMessage::Wishlist(wsg)))
            }
        };

        Task::batch([msg, close_view, task])
    }

    fn selection(&mut self, now: Instant) -> Task<Message> {
        self.modal.open(Modal::Selection(vec![]));
        self.unfocus(now);

        self.update_page_scroll()
    }

    pub fn action(&mut self, action: HomeAction, now: Instant) -> Task<Message> {
        match action {
            HomeAction::SettingsOpen => Task::done(Message::SettingsOpen),
            HomeAction::LayoutToggle => self.layout_toggle(),
            HomeAction::RefreshContent => self.content_refresh(),
            HomeAction::Refresh => self.refresh(),
            HomeAction::SearchToggle => self.toggle_search(None, now),
            HomeAction::CloseModal => self.close_modal(),
            HomeAction::Back => self.back(now, false),
            HomeAction::Forward => self.forward(now),
            HomeAction::SelectionStart => self.selection(now),
            HomeAction::WishNew => {
                let new = Message::Home(HomeMessage::OpenView(ViewMessage::Wish(None))).tasked();

                self.goto(PageKind::Wishlist, now).chain(new)
            }
        }
    }

    pub fn fetched_recents(
        &mut self,
        mut movies: Vec<MovieItem>,
        mut shows: Vec<ShowItem>,
    ) -> Task<Message> {
        if let Some(Modal::Selection(selected)) = self.modal.as_ref() {
            for media in &mut movies {
                media.selected = selected.contains(&media.item.id.into());
            }
            for media in &mut shows {
                media.selected = selected.contains(&media.item.id.into());
            }
        }

        let state = State::Recent { shows, movies };

        self.state = state;

        self.update_page_scroll()
    }

    pub fn fetched_directories(&mut self, mut directories: Vec<Directory>) -> Task<Message> {
        directories.sort_by(|x, y| {
            alphanumeric_sort::compare_str(x.name.to_lowercase(), y.name.to_lowercase())
        });

        self.directories = directories;
        self.update_page_scroll()
    }

    pub fn fetched_directory(
        &mut self,
        dir: Directory,
        mut movies: Vec<MovieItem>,
        mut shows: Vec<ShowItem>,
    ) -> Task<Message> {
        let scroll = self.update_page_scroll();

        if let Some(Modal::Selection(selected)) = self.modal.as_ref() {
            for media in &mut movies {
                media.selected = selected.contains(&media.item.id.into());
            }
            for media in &mut shows {
                media.selected = selected.contains(&media.item.id.into());
            }
        }

        self.state = State::Directory { dir, shows, movies };

        scroll
    }

    pub fn fetch_collections_simple(
        &mut self,
        mut collections: Vec<SimpleCollection>,
    ) -> Task<Message> {
        sort_collections(&mut collections);

        self.collections = collections;
        self.update_page_scroll()
    }

    pub fn fetched_shows(&mut self, mut shows: Vec<ShowItem>) -> Task<Message> {
        if let Some(Modal::Selection(selected)) = self.modal.as_ref() {
            for media in &mut shows {
                media.selected = selected.contains(&media.item.id.into());
            }
        }
        self.state = State::Shows(shows);

        self.update_page_scroll()
    }

    pub fn fetched_movies(&mut self, mut movies: Vec<MovieItem>) -> Task<Message> {
        if let Some(Modal::Selection(selected)) = self.modal.as_ref() {
            for media in &mut movies {
                media.selected = selected.contains(&media.item.id.into());
            }
        }
        self.state = State::Movies(movies);
        self.update_page_scroll()
    }

    pub fn fetched_show(&mut self, show: ShowItem, mut seasons: Vec<SeasonItem>) -> Task<Message> {
        if let Some(Modal::Selection(selected)) = self.modal.as_ref() {
            for media in &mut seasons {
                media.selected = selected.contains(&media.item.id.into());
            }
        }

        let memberships = Message::FetchMemberships(show.item.id.into());
        let paths = Message::FetchPaths(FetchPath::Show {
            id: show.item.id,
            dir: show.item.directory,
        })
        .tasked();

        self.state = State::Show {
            show: Box::new(show),
            seasons,
            memberships: vec![],
            siblings: HashSet::default(),
        };

        Task::batch([self.update_page_scroll(), Task::done(memberships), paths])
    }

    pub fn fetched_movie(&mut self, movie: MovieItem) -> Task<Message> {
        let memberships = Message::FetchMemberships(movie.item.id.into()).tasked();
        let videos = Message::FetchVideoInfo(movie.item.id.into()).tasked();
        let audio = Message::FetchAudio(movie.item.id.into()).tasked();
        let subtitles = Message::FetchSubtitles(movie.item.id.into()).tasked();
        let paths = Message::FetchPaths(FetchPath::Movie {
            id: movie.item.id,
            dir: movie.item.directory,
        })
        .tasked();

        self.state = State::Movie {
            movie: Box::new(movie),
            memberships: vec![],
            videos: vec![],
            audio: vec![],
            subtitles: vec![],
            siblings: HashSet::default(),
        };

        Task::batch([
            self.update_page_scroll(),
            memberships,
            videos,
            audio,
            subtitles,
            paths,
        ])
    }

    pub fn fetched_season(
        &mut self,
        season: SeasonItem,
        mut episodes: Vec<EpisodeItem>,
    ) -> Task<Message> {
        if let Some(Modal::Selection(selected)) = self.modal.as_ref() {
            for media in &mut episodes {
                media.selected = selected.contains(&media.item.id.into());
            }
        }
        let memberships = Message::FetchMemberships(season.item.id.into());
        let paths = Message::FetchPaths(FetchPath::Season {
            id: season.item.id,
            show: season.item.show,
        })
        .tasked();

        self.state = State::Season {
            season: Box::new(season),
            episodes,
            memberships: vec![],
            siblings: HashSet::default(),
            dir: PathBuf::default(),
        };

        Task::batch([self.update_page_scroll(), Task::done(memberships), paths])
    }

    pub fn fetched_episode(&mut self, episode: EpisodeItem) -> Task<Message> {
        let memberships = Message::FetchMemberships(episode.item.id.into()).tasked();
        let videos = Message::FetchVideoInfo(episode.item.id.into()).tasked();
        let audio = Message::FetchAudio(episode.item.id.into()).tasked();
        let subtitles = Message::FetchSubtitles(episode.item.id.into()).tasked();
        let paths = Message::FetchPaths(FetchPath::Episode {
            id: episode.item.id,
            season: episode.item.season,
        })
        .tasked();

        self.state = State::Episode {
            episode: Box::new(episode),
            memberships: vec![],
            videos: vec![],
            audio: vec![],
            subtitles: vec![],
            siblings: HashSet::default(),
            dir: PathBuf::default(),
        };

        Task::batch([
            self.update_page_scroll(),
            memberships,
            videos,
            audio,
            subtitles,
            paths,
        ])
    }

    pub fn fetched_collections(&mut self, collections: Vec<Collection>) -> Task<Message> {
        let (collections, tasks): (Vec<_>, Vec<_>) = collections
            .into_iter()
            .map(CollectionThumbnail::new)
            .unzip();

        self.state = State::Collections(collections);

        let task = Task::batch(tasks).map(|task| Message::Home(HomeMessage::CollectionTask(task)));
        let scroll = self.update_page_scroll();

        Task::batch([task, scroll])
    }

    pub fn fetched_wishlist(&mut self, wishlist: Vec<Wish>) -> Task<Message> {
        let (wishlist, tasks): (Vec<_>, Vec<_>) =
            wishlist.into_iter().map(WishThumbnail::new).unzip();

        self.state = State::Wishlist(wishlist);

        let task = Task::batch(tasks).map(Message::WishTask);

        let scroll = self.update_page_scroll();

        Task::batch([task, scroll])
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fetched_collection(
        &mut self,
        collection: Collection,
        itriggers: Vec<InsertTrigger>,
        dtriggers: Vec<DeleteTrigger>,
        mut movies: Vec<MovieItem>,
        mut shows: Vec<ShowItem>,
        mut seasons: Vec<SeasonItem>,
        mut episodes: Vec<EpisodeItem>,
    ) -> Task<Message> {
        let (collection, task) = CollectionThumbnail::new(collection);
        let task = task.map(|task| Message::Home(HomeMessage::CollectionTask(task)));
        let scroll = self.update_page_scroll();

        if let Some(Modal::Selection(selected)) = self.modal.as_ref() {
            for media in &mut movies {
                media.selected = selected.contains(&media.item.id.into());
            }
            for media in &mut shows {
                media.selected = selected.contains(&media.item.id.into());
            }
            for media in &mut seasons {
                media.selected = selected.contains(&media.item.id.into());
            }
            for media in &mut episodes {
                media.selected = selected.contains(&media.item.id.into());
            }
        }

        self.state = State::Collection {
            collection: Box::new(collection),
            itriggers,
            dtriggers,
            shows,
            movies,
            seasons,
            episodes,
        };

        Task::batch([task, scroll])
    }

    pub fn fetched_memberships_ids(&mut self, memberships: Vec<CollectionId>) -> Task<Message> {
        if let Some(Modal::CollectionAdd(CollectionAddState {
            selected, initial, ..
        })) = self.modal.as_mut()
        {
            for collection in memberships {
                initial.insert(collection);
                selected.insert(collection);
            }
        }

        self.update_page_scroll()
    }

    pub fn fetched_memberships(&mut self, mut fetched: Vec<SimpleCollection>) -> Task<Message> {
        sort_collections(&mut fetched);

        match &mut self.state {
            State::Movie { memberships, .. } => {
                *memberships = fetched;
                self.update_page_scroll()
            }
            State::Show { memberships, .. } => {
                *memberships = fetched;
                self.update_page_scroll()
            }
            State::Season { memberships, .. } => {
                *memberships = fetched;
                self.update_page_scroll()
            }
            State::Episode { memberships, .. } => {
                *memberships = fetched;
                self.update_page_scroll()
            }
            _ => Task::none(),
        }
    }

    pub fn fetched_video_info(&mut self, fetched: Vec<VideoInfo>) -> Task<Message> {
        match &mut self.state {
            State::Movie { videos: video, .. } => {
                *video = fetched;
                self.update_page_scroll()
            }
            State::Episode { videos: video, .. } => {
                *video = fetched;
                self.update_page_scroll()
            }
            _ => Task::none(),
        }
    }

    pub fn fetched_audio(&mut self, fetched: Vec<Audio>) -> Task<Message> {
        match &mut self.state {
            State::Movie { audio, .. } => {
                *audio = fetched;
                self.update_page_scroll()
            }
            State::Episode { audio, .. } => {
                *audio = fetched;
                self.update_page_scroll()
            }
            _ => Task::none(),
        }
    }

    pub fn fetched_subs(&mut self, fetched: Vec<Subtitle>) -> Task<Message> {
        match &mut self.state {
            State::Movie { subtitles, .. } => {
                *subtitles = fetched;
                self.update_page_scroll()
            }
            State::Episode { subtitles, .. } => {
                *subtitles = fetched;
                self.update_page_scroll()
            }
            _ => Task::none(),
        }
    }

    pub fn fetched_paths(
        &mut self,
        fetched_dir: PathBuf,
        fetched: HashSet<String>,
    ) -> Task<Message> {
        match &mut self.state {
            State::Movie { siblings, .. } => {
                *siblings = fetched;
                self.update_page_scroll()
            }
            State::Show { siblings, .. } => {
                *siblings = fetched;
                self.update_page_scroll()
            }
            State::Season {
                siblings: paths,
                dir,
                ..
            } => {
                *paths = fetched;
                *dir = fetched_dir;
                self.update_page_scroll()
            }
            State::Episode {
                siblings: paths,
                dir,
                ..
            } => {
                *paths = fetched;
                *dir = fetched_dir;
                self.update_page_scroll()
            }

            _ => Task::none(),
        }
    }

    pub fn movie_task(
        &mut self,
        id: MovieId,
        task: ThumbnailTaskKind,
        now: Instant,
    ) -> Task<Message> {
        match &mut self.state {
            State::Movies(movies)
            | State::Recent { movies, .. }
            | State::Collection { movies, .. }
            | State::Directory { movies, .. } => {
                if let Some(movie) = movies.iter_mut().find(|thumbnail| thumbnail.item.id == id) {
                    movie.task(task, now);
                }
            }
            State::Movie { movie, .. } if movie.item.id == id => {
                movie.task(task, now);
            }
            _ => {}
        }

        Task::none()
    }

    pub fn show_task(
        &mut self,
        id: ShowId,
        task: ThumbnailTaskKind,
        now: Instant,
    ) -> Task<Message> {
        match &mut self.state {
            State::Shows(shows)
            | State::Recent { shows, .. }
            | State::Collection { shows, .. }
            | State::Directory { shows, .. } => {
                if let Some(show) = shows.iter_mut().find(|thumbnail| thumbnail.item.id == id) {
                    show.task(task, now);
                }
            }
            State::Show { show, .. } if show.item.id == id => {
                show.task(task, now);
            }
            _ => {}
        }

        Task::none()
    }

    pub fn season_task(
        &mut self,
        id: SeasonId,
        task: ThumbnailTaskKind,
        now: Instant,
    ) -> Task<Message> {
        match &mut self.state {
            State::Show { seasons, .. } | State::Collection { seasons, .. } => {
                if let Some(season) = seasons.iter_mut().find(|thumbnail| thumbnail.item.id == id) {
                    season.task(task, now);
                }
            }
            State::Season { season, .. } if season.item.id == id => {
                season.task(task, now);
            }
            _ => {}
        }

        Task::none()
    }

    pub fn episode_task(
        &mut self,
        id: EpisodeId,
        task: ThumbnailTaskKind,
        now: Instant,
    ) -> Task<Message> {
        match &mut self.state {
            State::Season { episodes, .. } | State::Collection { episodes, .. } => {
                if let Some(episode) = episodes
                    .iter_mut()
                    .find(|thumbnail| thumbnail.item.id == id)
                {
                    episode.task(task, now);
                }
            }
            State::Episode { episode, .. } if episode.item.id == id => {
                episode.task(task, now);
            }
            _ => {}
        }

        Task::none()
    }

    pub fn wish_task(&mut self, task: WishThumbnailTask, now: Instant) -> Task<Message> {
        if let State::Wishlist(wishlist) = &mut self.state
            && let Some(wish) = wishlist.iter_mut().find(|wish| wish.item.id == task.id)
        {
            wish.task(task.kind, now)
        }

        Task::none()
    }

    pub fn goto_episode(&mut self, episode: EpisodeId, now: Instant) -> Task<Message> {
        self.goto(PageKind::Episode(episode), now)
    }

    pub fn goto_season(&mut self, season: SeasonId, now: Instant) -> Task<Message> {
        self.goto(PageKind::Season(season), now)
    }

    pub fn load(&mut self) -> Task<Message> {
        let Some(Modal::Search(state, _)) = self.modal.as_mut() else {
            return Task::none();
        };

        state.last_edit = None;

        if state.search.trim().is_empty() {
            state.items.clear();
            return Task::none();
        }

        Task::done(Message::LoadSearch(state.search.clone(), state.filter))
    }

    pub fn loaded_search(&mut self, items: Vec<SearchView>) -> Task<Message> {
        let Some(Modal::Search(state, _)) = self.modal.as_mut() else {
            return self.update_page_scroll();
        };

        state.items = items;

        self.update_page_scroll()
    }

    pub fn toggle_search(
        &mut self,
        collection: Option<CollectionId>,
        now: Instant,
    ) -> Task<Message> {
        self.unfocus(now);
        let text_input = widget::Id::unique();
        let state = SearchState {
            items: vec![],
            search: String::default(),
            last_edit: None,
            filter: None,
            text_input: text_input.clone(),
        };

        self.modal.open(Modal::Search(state, collection));

        let focus = operation::focus(text_input);

        Task::batch([focus, self.update_page_scroll()])
    }

    pub fn scanning(&mut self, scanning: bool) -> Task<Message> {
        self.scanning = scanning;

        if scanning {
            Task::none()
        } else {
            self.content_refresh()
        }
    }
}

fn icon_button<'a>(
    left_icon: char,
    value: &'a str,
    message: HomeMessage,
    current: bool,
    right_icon: Option<char>,
) -> impl Widget<HomeMessage> + 'a {
    let size = H6;
    let icon = icons::icon(left_icon).size(size);
    let text = if current {
        marquee(value).size(H6).font(bold_font())
    } else {
        marquee(value).size(H6).font(medium_font())
    }
    .width(Length::Fill);

    let content = row!(icon, text)
        .align_y(Vertical::Center)
        .width(Length::Fill)
        .spacing(SIDE_ICON_SPACING);

    let content = match right_icon {
        Some(icon) => {
            let icon = icons::icon(icon).size(size);

            content.push(icon.boxed())
        }
        None => content,
    };

    container(
        button(content)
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
    .height(Length::Fit.max(56.0))
}

pub fn view_unicode(view: CollectionView) -> char {
    match view {
        CollectionView::Shown => EYE,
        CollectionView::Pinned => PIN,
        CollectionView::Hidden => HIDE,
    }
}

fn fetch_kind(
    kind: PageKind,
    filters: Filter,
    sort: Sort,
    limit: Option<i32>,
    offset: Option<i32>,
) -> Message {
    let id = match kind {
        PageKind::Home => FetchId::Recents,
        PageKind::Shows => FetchId::Shows,
        PageKind::Movies => FetchId::Movies,
        PageKind::Collections => FetchId::Collections,
        PageKind::Wishlist => FetchId::Wishlist,
        PageKind::Show(id) => FetchId::Show(id),
        PageKind::Season(id) => FetchId::Season(id),
        PageKind::Episode(id) => FetchId::Episode(id),
        PageKind::Movie(id) => FetchId::Movie(id),
        PageKind::Collection(id) => FetchId::Collection(id),
        PageKind::Directory(id) => FetchId::Directory(id),
    };

    fetch_kind_aux(id, filters, sort, limit, offset)
}

fn fetch_kind_aux(
    id: FetchId,
    filters: Filter,
    sort: Sort,
    limit: Option<i32>,
    offset: Option<i32>,
) -> Message {
    Message::Fetch {
        id,
        filters,
        // sort,
        sort: if matches!(id, FetchId::Recents) {
            Sort::recents()
        } else {
            sort
        },
        limit,
        offset,
    }
}

fn sort_collections(collections: &mut [SimpleCollection]) {
    collections.sort_by(|x, y| {
        x.view.cmp(&y.view).then(alphanumeric_sort::compare_str(
            x.name.to_lowercase(),
            y.name.to_lowercase(),
        ))
    });
}

fn comp_icon(comp: filter::Comp) -> char {
    use filter::Comp;

    match comp {
        Comp::Equal => EQUALS,
        Comp::Greater => CHEV_LEFT,
        Comp::Less => CHEV_RIGHT,
    }
}

async fn pick_image() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("image", &["png", "jpeg", "jpg"])
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn pick_folder(parent: PathBuf) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .set_directory(parent)
        .pick_folder()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn pick_video(parent: PathBuf) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("", devutils::scan::VIDEO_EXT)
        .set_directory(parent)
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

fn validate_path(
    dir: &Path,
    path: &Path,
    siblings: &HashSet<String>,
    show: bool,
) -> Result<PathBuf, Task<Message>> {
    let mut dir = dir.components().peekable();
    let mut path = path.components().peekable();
    let msg = "Media must remain in the same parent directory";

    loop {
        match (dir.peek(), path.peek()) {
            (Some(d), Some(p)) if d == p => {
                dir.next();
                path.next();
                continue;
            }
            (Some(_), Some(_)) => {
                let msg = Message::error(msg, false);
                return Err(msg.tasked());
            }
            (None, Some(_)) => {
                break;
            }
            (_, None) => {
                let msg = Message::error(msg, false);
                return Err(msg.tasked());
            }
        }
    }

    let path = if show {
        let folder = path.next().expect("match case above caught this");

        if path.peek().is_some() {
            let msg = Message::error("Selected folder too deeply nested", false);
            return Err(msg.tasked());
        }

        let path: &Path = folder.as_ref();
        path.to_path_buf()
    } else {
        path.collect::<PathBuf>()
    };

    let check = path.display().to_string();

    if siblings.contains(&check) {
        return Err(Message::error("Media path already exists", false).tasked());
    }

    Ok(path)
}
