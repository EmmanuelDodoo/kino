use chrono::Local;
use iced::{
    Subscription, Task, event,
    font::Family,
    keyboard::{self, Key, Modifiers},
    mouse,
    time::{self, Instant},
    window,
};
use tokio::sync::mpsc;

use crate::Widget;
use crate::config::{Action, Config, Layout, Screen};
use crate::home::{self, Home, HomeMessage, WishThumbnailTask};
use crate::player::{Comment, Manager as Player, ManagerMessage as PlayerMessage, Playlist};
use crate::settings::{Settings, SettingsMessage};
use crate::theme::Theme;
use crate::utils::{icons, typo};
use core::{Context, ContextLog, Error, Log, anyhow, error};
use registry::db::{self, Query};
use registry::{
    filter::{self, FilterMode, SearchFilter},
    sort::{self, Sort, SortKind},
};

use devutils::{
    scan,
    source::{self, SourceId, SourceSet},
};
use registry::models::{
    self, AudioId, Collection, CollectionId, CollectionView, Directory, DirectoryId, Episode,
    EpisodeId, ItemId, Media, Movie, MovieId, Season, SeasonId, Show, ShowId, SimpleCollection,
    Subtitle, SubtitleId, Video, VideoId, VideoInfoId, Wish, WishId, WishKind, collection,
    collection::{
        Items,
        triggers::{DeleteTrigger, InsertTrigger},
    },
    media,
};
use std::fs;
use std::path::PathBuf;
use widgets::{key::KeyPress, toast};

#[derive(Debug, Clone, Copy)]
pub enum FetchId {
    Recents,
    Shows,
    Movies,
    CollectionsSimple,
    Wishlist,
    Collections,
    Directories,
    Movie(MovieId),
    Show(ShowId),
    Season(SeasonId),
    Episode(EpisodeId),
    Collection(CollectionId),
    Directory(DirectoryId),
}

#[derive(Clone, Debug)]
pub enum MediaUpdateKind {
    Name(String),
    Overview(String),
    Rating(f32),
    Video(VideoInfoId),
    Audio(AudioId),
    Subtitle(SubtitleId),
    SourceId(SourceId),
    MarkWatched(u32),
    Status(media::Status),
    Path(String),
    Dir(DirectoryId),
}

#[derive(Clone, Debug)]
pub struct MovieUpdate {
    pub id: MovieId,
    /// Is some if the source was updated
    pub prev_source: Option<(SourceSet, String)>,
    pub source: SourceSet,
    pub updates: Vec<MediaUpdateKind>,
}

#[derive(Clone, Debug)]
pub struct ShowUpdate {
    pub id: ShowId,
    /// Is some if the source was updated
    pub prev_source: Option<(SourceSet, String)>,
    pub source: SourceSet,
    pub updates: Vec<MediaUpdateKind>,
}

#[derive(Clone, Debug)]
pub struct SeasonUpdate {
    pub id: SeasonId,
    pub source: SourceSet,
    pub updates: Vec<MediaUpdateKind>,
}

#[derive(Clone, Debug)]
pub struct EpisodeUpdate {
    pub id: EpisodeId,
    pub source: SourceSet,
    pub updates: Vec<MediaUpdateKind>,
}

#[derive(Debug, Clone, Copy)]
pub enum FetchPath {
    Movie { id: MovieId, dir: DirectoryId },
    Show { id: ShowId, dir: DirectoryId },
    Season { id: SeasonId, show: ShowId },
    Episode { id: EpisodeId, season: SeasonId },
}

#[derive(Clone, Debug)]
pub enum WishMessage {
    New {
        name: String,
        kind: WishKind,
        source: SourceSet,
        source_id: Option<SourceId>,
    },
    Update {
        wish: WishId,
        name: String,
        kind: WishKind,
        source: SourceSet,
        prev_source: Option<SourceSet>,
        source_id: Option<SourceId>,
    },
    SetCompletion {
        wish: WishId,
        completed: bool,
    },

    Delete(WishId),
}

#[derive(Clone, Debug)]
pub enum Message {
    ExitRequested(window::Id),
    Exit(window::Id),
    WindowId(Option<window::Id>),
    CloseToast(usize),
    PushToast(String, toast::Status, bool),
    PushToasts(Vec<(String, toast::Status, bool)>),
    Home(HomeMessage),
    Player(PlayerMessage),
    Settings(SettingsMessage),
    PlayItem(ItemId),
    PlayItems(Vec<ItemId>),
    PlayCollectionItems {
        id: CollectionId,
        items: Items,
    },
    SubtitleDelete(SubtitleId),
    RemoveMedia(ItemId),
    RefetchMedia(ItemId, SourceSet),
    MovieUpdate(MovieUpdate),
    ShowUpdate(ShowUpdate),
    EpisodeUpdate(EpisodeUpdate),
    SeasonUpdate(SeasonUpdate),
    PosterUpdate {
        id: ItemId,
        path: PathBuf,
    },
    BackdropUpdate {
        id: ItemId,
        path: PathBuf,
    },
    //todo
    Query(Query<'static>),
    FetchMembershipIds(ItemId),
    FetchMemberships(ItemId),
    FetchVideoInfo(VideoId),
    FetchAudio(VideoId),
    FetchSubtitles(VideoId),
    FetchPaths(FetchPath),
    ToggleMembership {
        item: ItemId,
        collections: Vec<(CollectionId, bool)>,
    },
    LoadSearch(String, Option<SearchFilter>),
    FetchEpisode(SeasonId, u16),
    FetchSeason(ShowId, u16),
    Animate,
    Fetch {
        id: FetchId,
        filters: filter::Filter,
        sort: Sort,
        limit: Option<i32>,
        offset: Option<i32>,
    },
    FetchDirectories,
    FetchComments(VideoId),
    SaveComments(Vec<models::Comment>),
    Refresh(Instant, bool),
    LastWatched(VideoId),
    VideoStats(Box<Video>),
    KeyPress {
        key: Key,
        modifiers: Modifiers,
    },
    KeyRelease {
        key: Key,
        modifiers: Modifiers,
    },
    Back,
    Forward,
    Random,
    SettingsOpen,
    SaveSettings,
    Layout(Layout),
    Scan,
    ScanComplete(Vec<DirectoryId>),
    ScanCompleteMini,
    MovieTask(home::MovieItemTask),
    EpisodeTask(home::EpisodeItemTask),
    ShowTask(home::ShowItemTask),
    SeasonTask(home::SeasonItemTask),
    WishTask(WishThumbnailTask),
    Triggers {
        inserts: Vec<(InsertTrigger, bool)>,
        deletes: Vec<(DeleteTrigger, bool)>,
        removed_inserts: Vec<InsertTrigger>,
        removed_deletes: Vec<DeleteTrigger>,
    },
    RemoveCollectionItems {
        collection: CollectionId,
        items: Items,
    },
    RemoveCollection(CollectionId),
    PlaylistSave(Playlist),
    GeneratedPoster {
        id: VideoId,
        img: devutils::Image,
    },
    AvailableFonts(Result<Vec<Family>, iced::font::Error>),
    Wish(WishMessage),
    ScanShowDir(ShowId),
    ScanSeasonDir(SeasonId),
    None,
}

impl Message {
    pub fn fetch_simple_collections() -> Self {
        Message::Fetch {
            id: FetchId::CollectionsSimple,
            filters: filter::Filter::none(),
            sort: Sort::new(),
            limit: None,
            offset: None,
        }
    }

    pub fn error(error: impl std::fmt::Display, log: bool) -> Self {
        Message::PushToast(error.to_string(), toast::Status::Error, log)
    }

    pub fn anyhow(error: Error) -> Self {
        let msg = Message::error(error.to_string(), false);
        error.log_err();
        msg
    }

    pub fn warn(warning: impl std::fmt::Display) -> Self {
        Message::PushToast(warning.to_string(), toast::Status::Warn, true)
    }

    pub fn success(message: impl std::fmt::Display) -> Self {
        Message::PushToast(message.to_string(), toast::Status::Success, true)
    }

    pub fn tasked(self) -> Task<Self> {
        match self {
            Message::None => Task::none(),
            other => Task::done(other),
        }
    }
}

pub struct App {
    now: Instant,
    toasts: Vec<toast::Toast>,
    window: Option<window::Id>,

    screen: Screen,
    home: Home,
    settings: Option<Settings>,
    player: Option<Player>,

    last_refresh: Instant,

    available_fonts: Vec<Family>,
    config: Config,

    db: db::Database,

    auth_tx: mpsc::Sender<String>,
    rating_tx: mpsc::Sender<bool>,
}

impl App {
    pub fn boot(
        config: Config,
        db: db::Database,
        errors: impl IntoIterator<Item = String>,
    ) -> (Self, Task<Message>) {
        let load_errors = Task::done(Message::PushToasts(
            errors
                .into_iter()
                .map(|error| (error, toast::Status::Error, true))
                .collect(),
        ));

        let load_id = window::oldest().map(Message::WindowId);

        let fonts = iced::font::list().map(Message::AvailableFonts);

        let (tmdb_auth_tx, tmdb_auth_rx) = mpsc::channel(2);
        let tmdb_auth = config.tmdb_auth();

        let (rating_tx, rating_rx) = mpsc::channel(2);
        let rating = config.general.tmdb_rating;

        let img_proc =
            Task::future(devutils::image_ops::image_processor(config.db_path())).discard();

        let sources = {
            let tmdb = Task::future(source::tmdb::run(
                config.db_path(),
                tmdb_auth_rx,
                tmdb_auth,
                rating_rx,
                rating,
                config.images_path(),
                config.fetching_interval(),
            ))
            .discard();

            Task::batch([tmdb])
        };

        let (home, home_tasks) = Home::boot(
            config.layout(),
            filter::Filter::new(FilterMode::default()),
            Sort::name(),
            config.general.recents_limit,
        );

        let new = Self::new(config, db, home, tmdb_auth_tx, rating_tx);

        let tasks = Task::batch([load_errors, load_id, home_tasks, sources, img_proc, fonts]);

        (new, tasks)
    }

    fn new(
        config: Config,
        db: db::Database,
        home: Home,
        auth_tx: mpsc::Sender<String>,
        rating_tx: mpsc::Sender<bool>,
    ) -> Self {
        Self {
            screen: Screen::Home,
            now: Instant::now(),
            last_refresh: Instant::now(),
            toasts: vec![],
            window: None,
            player: None,
            settings: None,
            available_fonts: vec![],
            config,
            home,
            db,
            auth_tx,
            rating_tx,
        }
    }

    pub fn update(&mut self, message: Message, now: Instant) -> Task<Message> {
        self.now = now;

        match message {
            Message::None => Task::none(),
            Message::Animate => Task::none(),
            Message::WindowId(window) => {
                tracing::debug!("Window id obtained");
                self.window = window;
                Task::none()
            }
            Message::Refresh(refresh, force) => {
                tracing::debug!("Refreshing");
                if force
                    || refresh.duration_since(self.last_refresh) >= self.config.refresh_interval()
                {
                    self.last_refresh = refresh;
                    self.home.refresh().chain(self.home.update_page_scroll())
                } else {
                    Task::none()
                }
            }
            Message::ExitRequested(id) => {
                let Some(own) = &self.window else {
                    return Task::none();
                };
                tracing::debug!("Initiating App Exit sequence");

                if id != *own {
                    return Task::none();
                }

                self.screen = Screen::Home;
                let stats = match self.player.take() {
                    Some(mut player) => {
                        tracing::debug!("Exiting player");
                        let stats = player.stats();

                        self.config.video = player.settings;

                        stats
                    }
                    None => Task::none(),
                };

                match self.config.save() {
                    Ok(_) => stats.chain(Task::done(Message::Exit(id))),
                    Err(error) => stats.chain(Task::done(Message::error(error, true))),
                }
            }
            Message::Exit(id) => {
                tracing::debug!("Exiting App");
                window::close::<Message>(id).discard()
            }
            Message::AvailableFonts(Ok(fonts)) => {
                tracing::debug!("Acquired available fonts");
                self.available_fonts = fonts;

                Task::none()
            }
            Message::AvailableFonts(Err(error)) => {
                tracing::debug!("Failed to get available fonts. \n{error:?}");
                Task::none()
            }
            Message::PushToast(message, status, log) => {
                self.push_toast(toast::Toast::new(message, status), log);
                Task::none()
            }
            Message::PushToasts(toasts) => {
                let toasts = toasts
                    .into_iter()
                    .map(|(message, status, log)| (toast::Toast::new(message, status), log));

                self.push_toasts(toasts);

                Task::none()
            }
            Message::CloseToast(idx) => {
                tracing::debug!("Closed toast {idx}");
                self.toasts
                    .remove(idx.min(self.toasts.len().saturating_sub(1)));

                Task::none()
            }
            Message::Home(hsg) => self
                .home
                .update(hsg, self.config.general.default_source, now),
            Message::Player(psg) => {
                let Some(player) = self.player.as_mut() else {
                    return Task::none();
                };

                player.update(psg, now)
            }
            Message::Settings(ssg) => {
                let Some(settings) = self.settings.as_mut() else {
                    return Task::none();
                };

                settings.update(ssg)
            }
            Message::Query(query) => {
                match query.execute(&self.db).context("Query Message") {
                    Ok(suc) => suc.log(),
                    Err(error) => {
                        let msg = Message::anyhow(error);

                        return Task::done(msg);
                    }
                };

                Task::none()
            }
            Message::RefetchMedia(id, source) => match source.refetch(id) {
                Some(query) => {
                    match query.execute(&self.db).with_context(|| {
                        format!("Refetch media {id:?} with source {}", source.to_str())
                    }) {
                        Ok(succ) => {
                            succ.log();
                            let msg = Message::success("Refetch queued").tasked();
                            Task::batch([self.home.content_refresh(), msg])
                        }
                        Err(error) => {
                            let msg = Message::anyhow(error);

                            Task::done(msg)
                        }
                    }
                }
                None => Task::none(),
            },
            Message::RemoveMedia(id) => {
                let query = match id {
                    ItemId::Show(id) => Show::remove(id),
                    ItemId::Movie(id) => Movie::remove(id),
                    ItemId::Season(id) => Season::remove(id),
                    ItemId::Episode(id) => Episode::remove(id),
                };

                match query
                    .execute(&self.db)
                    .with_context(|| format!("Deleting media {id:?} Failed"))
                    .context("Delete media failed")
                {
                    Ok(succ) => {
                        succ.log();
                        self.home.content_refresh()
                    }
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        Task::done(msg)
                    }
                }
            }
            Message::SubtitleDelete(subtitle) => {
                let query = Subtitle::remove(subtitle);
                match query
                    .execute(&self.db)
                    .with_context(|| format!("Deleting subtitle {subtitle}"))
                    .context("Failed to delete subtitle")
                {
                    Ok(succ) => {
                        succ.log();
                        Task::batch([
                            Message::success("Subtitle deleted").tasked(),
                            self.home.content_refresh(),
                        ])
                    }
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            Message::PosterUpdate { id, path } => {
                let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
                    return Message::error("Invalid poster file", true).tasked();
                };

                let poster = source::poster(&self.config.images_path(), &id, extension);

                if let Err(error) = fs::copy(&path, &poster)
                    .with_context(|| format!("Copying media {id:?} poster from {}", path.display()))
                    .context("Copying poster file failed")
                {
                    return Message::anyhow(error).tasked();
                }

                if let Err(error) = source::insert_media_image(
                    &self.db,
                    id,
                    Some(poster.display().to_string()),
                    None,
                )
                .with_context(|| format!("Media {id:?} poster {}", poster.display()))
                .context("Inserting media poster failed")
                {
                    return Message::anyhow(error).tasked();
                };

                Task::batch([
                    self.home.content_refresh(),
                    Message::success("Poster updated!").tasked(),
                ])
            }
            Message::BackdropUpdate { id, path } => {
                let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
                    return Message::error("Invalid backdrop file", true).tasked();
                };

                let backdrop = source::backdrop(&self.config.images_path(), &id, extension);

                if let Err(error) = fs::copy(&path, &backdrop)
                    .with_context(|| {
                        format!("Copying media {id:?} backdrop from {}", path.display())
                    })
                    .context("Copying backdrop file failed")
                {
                    return Message::anyhow(error).tasked();
                }

                if let Err(error) = source::insert_media_image(
                    &self.db,
                    id,
                    None,
                    Some(backdrop.display().to_string()),
                )
                .with_context(|| format!("Media {id:?} backdrop {}", backdrop.display()))
                .context("Inserting media backdrop failed")
                {
                    return Message::anyhow(error).tasked();
                };

                Task::batch([
                    self.home.content_refresh(),
                    Message::success("backdrop updated!").tasked(),
                ])
            }
            Message::MovieUpdate(MovieUpdate {
                id,
                prev_source,
                source,
                updates,
            }) => {
                let trans = match self
                    .db
                    .transaction()
                    .context("Movie update failed")
                    .with_context(|| format!("Failed to start transaction for movie {id} update"))
                {
                    Ok(trans) => trans,
                    Err(error) => {
                        return Message::anyhow(error).tasked();
                    }
                };

                let mut name = None;
                let mut source_id = None;
                let mut count = 0;

                for update in updates {
                    let query = match update {
                        MediaUpdateKind::Name(new) => {
                            name.replace(new.clone());
                            Movie::set_name(id, new)
                        }
                        MediaUpdateKind::Overview(overview) => Movie::set_synopsis(id, overview),
                        MediaUpdateKind::Rating(rating) => Movie::set_rating(id, rating),
                        MediaUpdateKind::Video(video) => Movie::set_video(id, video),
                        MediaUpdateKind::Audio(audio) => Movie::set_audio(id, audio),
                        MediaUpdateKind::Subtitle(subtitle) => Movie::set_subtitle(id, subtitle),
                        MediaUpdateKind::SourceId(id) => {
                            source_id = Some(id);
                            continue;
                        }
                        MediaUpdateKind::Path(path) => Movie::set_path(id, path),
                        MediaUpdateKind::MarkWatched(count) => Movie::mark_watched(id, count),
                        MediaUpdateKind::Status(status) => Movie::set_status(id, status),
                        MediaUpdateKind::Dir(dir) => Movie::set_dir(id, dir),
                    };

                    if let Some(succ) = query
                        .execute(&trans)
                        .with_ctx_log(|| format!("Updating movie {id} update kind"))
                    {
                        count += 1;
                        succ.log()
                    }
                }

                if let Some((prev, prev_name)) = prev_source {
                    if let Some(delete) = prev.delete(id)
                        && let Some(succ) = delete.execute(&trans).with_ctx_log(|| {
                            format!(
                                "Failed to delete movie {id} source {} request",
                                prev.to_str()
                            )
                        })
                    {
                        count += 1;
                        succ.log();
                    }

                    let name = name.unwrap_or(prev_name);
                    if let Some((query, request)) = source.movie_request(id, name)
                        && let Some(succ) = query.execute(&trans).with_ctx_log(|| {
                            format!("Update movie {id} source {}", source.to_str())
                        })
                    {
                        use rusqlite::types::ToSqlOutput;

                        count += 1;
                        succ.log();
                        let _ = trans
                            .execute(
                                "UPDATE movie SET source=:source, request=:request WHERE id=:id",
                                &[
                                    (":id", &ToSqlOutput::from(id)),
                                    (":source", &ToSqlOutput::from(source)),
                                    (":request", &ToSqlOutput::from(request.as_str())),
                                ],
                            )
                            .with_ctx_log(|| {
                                format!("Update movie {id} failed to update request on {request}")
                            });
                    }
                }

                if let Some(source_id) = source_id
                    && let Some(query) = source.set_source_id(id, source_id, true)
                    && let Some(succ) = query.execute(&trans).with_ctx_log(|| {
                        format!(
                            "Update movie {id} source {} source id {source_id:?}",
                            source.to_str(),
                        )
                    })
                {
                    count += 1;
                    succ.log();
                }

                match trans
                    .commit()
                    .context("Movie update failed")
                    .with_context(|| format!("Update movie {id} transaction failed"))
                {
                    Ok(_) => {
                        let succ = if count > 0 {
                            Message::success("Movie Updated").tasked()
                        } else {
                            Task::none()
                        };

                        Task::batch([succ, self.home.content_refresh()])
                    }
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            Message::ShowUpdate(ShowUpdate {
                id,
                prev_source,
                source,
                updates,
            }) => {
                let trans = match self
                    .db
                    .transaction()
                    .context("Show update failed")
                    .with_context(|| format!("Failed to start transaction for show {id} update"))
                {
                    Ok(trans) => trans,
                    Err(error) => {
                        return Message::anyhow(error).tasked();
                    }
                };

                let mut name = None;
                let mut source_id = None;
                let mut count = 0;

                for update in updates {
                    let query = match update {
                        MediaUpdateKind::Name(new) => {
                            name.replace(new.clone());
                            Show::set_name(id, new)
                        }
                        MediaUpdateKind::Overview(overview) => Show::set_synopsis(id, overview),
                        MediaUpdateKind::Rating(rating) => Show::set_rating(id, rating),
                        MediaUpdateKind::Video(_)
                        | MediaUpdateKind::Audio(_)
                        | MediaUpdateKind::Subtitle(_) => continue,
                        MediaUpdateKind::SourceId(id) => {
                            source_id = Some(id);
                            continue;
                        }
                        MediaUpdateKind::Path(path) => Show::set_path(id, path),
                        MediaUpdateKind::MarkWatched(count) => Show::mark_watched(id, count),
                        MediaUpdateKind::Status(status) => Show::set_status(id, status),
                        MediaUpdateKind::Dir(dir) => Show::set_dir(id, dir),
                    };

                    if let Some(succ) = query
                        .execute(&trans)
                        .with_ctx_log(|| format!("Updating show {id} update kind"))
                    {
                        count += 1;
                        succ.log()
                    }
                }

                if let Some((prev, prev_name)) = prev_source {
                    if let Some(delete) = prev.delete(id)
                        && let Some(succ) = delete.execute(&trans).with_ctx_log(|| {
                            format!(
                                "Failed to delete show {id} source {} request",
                                prev.to_str()
                            )
                        })
                    {
                        count += 1;
                        succ.log();
                    }

                    let name = name.unwrap_or(prev_name);
                    if let Some((query, show_request)) = source.show_request(id, name)
                        && let Some(succ) = query
                            .execute(&trans)
                            .with_ctx_log(|| format!("Update show {id} source {}", source.to_str()))
                    {
                        use rusqlite::types::ToSqlOutput;

                        count += 1;
                        succ.log();
                        let _ = trans
                            .execute(
                                "UPDATE tv_show SET source=:source, request=:request WHERE id=:id",
                                &[
                                    (":id", &ToSqlOutput::from(id)),
                                    (":source", &ToSqlOutput::from(source)),
                                    (":request", &ToSqlOutput::from(show_request.as_str())),
                                ],
                            )
                            .with_ctx_log(|| {
                                format!(
                                    "Update show {id} failed to update request on {show_request}"
                                )
                            });

                        let _ = update_show_requests(&trans, id, source, show_request)
                            .with_ctx_log(|| format!("Update show {id} child requests"));
                    }
                }

                if let Some(source_id) = source_id
                    && let Some(query) = source.set_source_id(id, source_id, true)
                    && let Some(succ) = query.execute(&trans).with_ctx_log(|| {
                        format!(
                            "Update show {id} source {} source id {source_id:?}",
                            source.to_str(),
                        )
                    })
                {
                    count += 1;
                    succ.log();
                }

                match trans
                    .commit()
                    .context("Show update failed")
                    .with_context(|| format!("Update show {id} transaction failed"))
                {
                    Ok(_) => {
                        let succ = if count > 0 {
                            Message::success("Show Updated").tasked()
                        } else {
                            Task::none()
                        };

                        Task::batch([succ, self.home.content_refresh()])
                    }
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            Message::SeasonUpdate(SeasonUpdate {
                id,
                source,
                updates,
            }) => {
                let trans = match self
                    .db
                    .transaction()
                    .context("Season update failed")
                    .with_context(|| format!("Failed to start transaction for season {id} update"))
                {
                    Ok(trans) => trans,
                    Err(error) => {
                        return Message::anyhow(error).tasked();
                    }
                };

                let mut source_id = None;
                let mut count = 0;

                for update in updates {
                    let query = match update {
                        MediaUpdateKind::Name(new) => Season::set_name(id, new),
                        MediaUpdateKind::Overview(overview) => Season::set_synopsis(id, overview),
                        MediaUpdateKind::Rating(rating) => Season::set_rating(id, rating),
                        MediaUpdateKind::SourceId(id) => {
                            source_id = Some(id);
                            continue;
                        }
                        MediaUpdateKind::MarkWatched(count) => Season::mark_watched(id, count),
                        MediaUpdateKind::Status(status) => Season::set_status(id, status),
                        MediaUpdateKind::Path(path) => Season::set_path(id, path),
                        MediaUpdateKind::Video(_)
                        | MediaUpdateKind::Audio(_)
                        | MediaUpdateKind::Subtitle(_)
                        | MediaUpdateKind::Dir(_) => {
                            continue;
                        }
                    };

                    if let Some(succ) = query
                        .execute(&trans)
                        .with_ctx_log(|| format!("Updating season {id} update kind"))
                    {
                        count += 1;
                        succ.log()
                    }
                }

                if let Some(source_id) = source_id
                    && let Some(query) = source.set_source_id(id, source_id, false)
                    && let Some(succ) = query.execute(&trans).with_ctx_log(|| {
                        format!(
                            "Update season {id} source {} source id {source_id:?}",
                            source.to_str(),
                        )
                    })
                {
                    count += 1;
                    succ.log();
                }

                match trans
                    .commit()
                    .context("Season update failed")
                    .with_context(|| format!("Update season {id} transaction failed"))
                {
                    Ok(_) => {
                        let succ = if count > 0 {
                            Message::success("Season Updated").tasked()
                        } else {
                            Task::none()
                        };

                        Task::batch([succ, self.home.content_refresh()])
                    }
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            Message::EpisodeUpdate(EpisodeUpdate {
                id,
                source,
                updates,
            }) => {
                let trans = match self
                    .db
                    .transaction()
                    .context("Episode update failed")
                    .with_context(|| format!("Failed to start transaction for episode {id} update"))
                {
                    Ok(trans) => trans,
                    Err(error) => {
                        return Message::anyhow(error).tasked();
                    }
                };

                let mut source_id = None;
                let mut count = 0;

                for update in updates {
                    let query = match update {
                        MediaUpdateKind::Name(new) => Episode::set_name(id, new),
                        MediaUpdateKind::Overview(overview) => Episode::set_synopsis(id, overview),
                        MediaUpdateKind::Rating(rating) => Episode::set_rating(id, rating),
                        MediaUpdateKind::Video(video) => Episode::set_video(id, video),
                        MediaUpdateKind::Audio(audio) => Episode::set_audio(id, audio),
                        MediaUpdateKind::Subtitle(subtitle) => Episode::set_subtitle(id, subtitle),
                        MediaUpdateKind::SourceId(id) => {
                            source_id = Some(id);
                            continue;
                        }
                        MediaUpdateKind::Path(path) => Episode::set_path(id, path),
                        MediaUpdateKind::MarkWatched(count) => Episode::mark_watched(id, count),
                        MediaUpdateKind::Status(status) => Episode::set_status(id, status),
                        MediaUpdateKind::Dir(_) => continue,
                    };

                    if let Some(succ) = query
                        .execute(&trans)
                        .with_ctx_log(|| format!("Updating episode {id} update kind"))
                    {
                        count += 1;
                        succ.log()
                    }
                }

                if let Some(source_id) = source_id
                    && let Some(query) = source.set_source_id(id, source_id, false)
                    && let Some(succ) = query.execute(&trans).with_ctx_log(|| {
                        format!(
                            "Update episode {id} source {} source id {source_id:?}",
                            source.to_str(),
                        )
                    })
                {
                    count += 1;
                    succ.log();
                }

                match trans
                    .commit()
                    .context("Episode update failed")
                    .with_context(|| format!("Update episode {id} transaction failed"))
                {
                    Ok(_) => {
                        let succ = if count > 0 {
                            Message::success("Episode Updated").tasked()
                        } else {
                            Task::none()
                        };

                        Task::batch([succ, self.home.content_refresh()])
                    }
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            Message::PlayItem(item) => self.play_items(std::iter::once(item), true),
            Message::PlayItems(items) => self.play_items(items.into_iter(), false),
            Message::PlayCollectionItems { id, items } => {
                let items = match self
                    .db
                    .get_collection_items(id)
                    .context("Error playing collection Items")
                {
                    Ok(items) => items,
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        return Task::done(msg);
                    }
                }
                .into_iter()
                .filter(|item| {
                    matches!(
                        (item, items),
                        (_, Items::All)
                            | (ItemId::Movie(_), Items::Movies)
                            | (ItemId::Show(_), Items::Shows)
                            | (ItemId::Season(_), Items::Seasons)
                            | (ItemId::Episode(_), Items::Episodes)
                    )
                });

                self.play_items(items, false)
            }
            Message::KeyPress { key, modifiers } => {
                let keypress = KeyPress::with_modifiers(key, modifiers);

                let capturing_key = self
                    .settings
                    .as_mut()
                    .map(|settings| settings.capturing_key())
                    .unwrap_or_default();

                if capturing_key {
                    return Task::none();
                }

                match self
                    .config
                    .keystore
                    .action(keypress, self.screen)
                    .map(|action| self.action(action, now))
                {
                    Some(action) => action,
                    None if matches!(self.screen, Screen::Home) => {
                        self.home.set_command(modifiers.command());
                        Task::none()
                    }
                    _ => Task::none(),
                }
            }
            Message::KeyRelease { modifiers, .. } => {
                self.home.set_command(modifiers.command());

                Task::none()
            }
            Message::Back => match self.screen {
                Screen::Home => self.home.back(now, false),
                Screen::Player => {
                    self.screen = Screen::Home;
                    let task = match self.player.take() {
                        Some(mut player) => {
                            tracing::debug!("Exiting player");
                            let tasks = player.back();

                            self.config.video = player.settings;

                            tasks
                        }
                        None => Task::none(),
                    };

                    task.chain(Message::Refresh(now, true).tasked())
                }
                Screen::Settings => {
                    self.settings.take();
                    self.player.take();

                    self.screen = Screen::Home;

                    Message::Refresh(now, true).tasked()
                }
            },
            Message::Forward => {
                if !matches!(self.screen, Screen::Home) {
                    Task::none()
                } else {
                    self.home.forward(now)
                }
            }
            Message::Fetch {
                id,
                filters: filter,
                sort,
                limit,
                offset,
            } => {
                self.last_refresh = now;

                match id {
                    FetchId::Directories => {
                        let dirs = match self
                            .db
                            .get_directories()
                            .context("Failed fetching directories")
                        {
                            Ok(dirs) => dirs,
                            Err(error) => {
                                return Message::anyhow(error).tasked();
                            }
                        };

                        match &mut self.settings {
                            Some(settings) => {
                                settings.fetched_directories(dirs);
                                Task::none()
                            }
                            None => self.home.fetched_directories(dirs),
                        }
                    }
                    FetchId::Directory(id) => {
                        let dir = match self
                            .db
                            .get_directory(id)
                            .with_context(|| format!("Fetching directory {id}"))
                            .context("Missing directory")
                        {
                            Ok(dir) => dir,
                            Err(error) => return Message::anyhow(error).tasked(),
                        };

                        let dir_movies = match self
                            .db
                            .get_dir_movies_filtered(id, limit, offset, filter, sort, movie_map)
                            .with_context(|| format!("Getting directory {id} movies"))
                        {
                            Ok(movies) => movies,
                            Err(error) => return Message::anyhow(error).tasked(),
                        };

                        let dir_shows = match self
                            .db
                            .get_dir_shows_filtered(id, limit, offset, filter, sort, show_map)
                            .with_context(|| format!("Getting directory {id} shows"))
                        {
                            Ok(shows) => shows,
                            Err(error) => return Message::anyhow(error).tasked(),
                        };

                        let mut tasks = vec![];
                        let mut movies = vec![];
                        let mut shows = vec![];

                        for (show, task) in dir_shows {
                            shows.push(show);
                            tasks.push(task.map(Message::ShowTask));
                        }

                        for (movie, task) in dir_movies {
                            movies.push(movie);
                            tasks.push(task.map(Message::MovieTask));
                        }

                        let home_tasks = self.home.fetched_directory(dir, movies, shows);
                        let samples = Task::batch(tasks);

                        Task::batch([home_tasks, samples])
                    }
                    FetchId::CollectionsSimple => {
                        let collections = match self
                            .db
                            .get_collections(collection::Sort::View, SimpleCollection::from_row)
                            .context("Fetching simple collections")
                        {
                            Ok(collections) => {
                                tracing::debug!("Fetched {} Simple Collections", collections.len());
                                collections
                            }
                            Err(error) => {
                                return Message::anyhow(error).tasked();
                            }
                        };
                        self.home.fetch_collections_simple(collections)
                    }
                    FetchId::Shows => {
                        let thumbnails = match self
                            .db
                            .get_shows(limit, offset, filter, sort, show_map)
                            .context("Failed to fetch shows")
                        {
                            Ok(shows) => {
                                tracing::debug!("Fetched {} Shows", shows.len());
                                shows
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        let mut shows = Vec::with_capacity(thumbnails.len());
                        let mut tasks = Vec::with_capacity(thumbnails.len());

                        for (show, task) in thumbnails {
                            shows.push(show);
                            tasks.push(task.map(Message::ShowTask));
                        }

                        let home_tasks = self.home.fetched_shows(shows);
                        let samples = Task::batch(tasks);

                        Task::batch([home_tasks, samples])
                    }
                    FetchId::Movies => {
                        let thumbnails = match self
                            .db
                            .get_movies(limit, offset, filter, sort, movie_map)
                            .context("Failed to fetch movies")
                        {
                            Ok(movies) => {
                                tracing::debug!("Fetched {} Movies", movies.len());
                                movies
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        let mut movies = Vec::with_capacity(thumbnails.len());
                        let mut tasks = Vec::with_capacity(thumbnails.len());

                        for (movie, task) in thumbnails {
                            movies.push(movie);
                            tasks.push(task.map(Message::MovieTask));
                        }

                        let home_tasks = self.home.fetched_movies(movies);
                        let samples = Task::batch(tasks);

                        Task::batch([home_tasks, samples])
                    }
                    FetchId::Recents => {
                        let thumbnails_movies = match self
                            .db
                            .get_movies(limit, offset, filter, sort, movie_map)
                            .context("Failed to fetch recent movies")
                        {
                            Ok(movies) => {
                                tracing::debug!("Fetched {} Recent Movies", movies.len());
                                movies
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        let thumbnails_shows = match self
                            .db
                            .get_shows(limit, offset, filter, sort, show_map)
                            .context("Failed to fetch recent shows")
                        {
                            Ok(shows) => {
                                tracing::debug!("Fetched {} Recent Shows", shows.len());
                                shows
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };
                        let mut shows = Vec::with_capacity(thumbnails_shows.len());
                        let mut movies = Vec::with_capacity(thumbnails_movies.len());
                        let mut tasks =
                            Vec::with_capacity(thumbnails_shows.len() + thumbnails_movies.len());

                        for (show, task) in thumbnails_shows {
                            shows.push(show);
                            tasks.push(task.map(Message::ShowTask));
                        }

                        for (movie, task) in thumbnails_movies {
                            movies.push(movie);
                            tasks.push(task.map(Message::MovieTask));
                        }

                        let samples = Task::batch(tasks);
                        let home_tasks = self.home.fetched_recents(movies, shows);

                        Task::batch([home_tasks, samples])
                    }
                    FetchId::Show(id) => {
                        let (show, show_task) = match self
                            .db
                            .get_show(id, show_map)
                            .context("Failed to fetch show")
                        {
                            Ok(show) => {
                                tracing::debug!("Fetched Show {}", show.0.item.name());
                                show
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        let name = show.item.name().to_owned();

                        let thumbnail_seasons = match self
                            .db
                            .get_show_seasons(id, limit, offset, filter, sort, season_map)
                            .with_context(|| format!("Failed to fetch show: {name} seasons"))
                        {
                            Ok(seasons) => {
                                tracing::debug!("Fetched {} show Seasons", seasons.len());
                                seasons
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        let mut seasons = Vec::with_capacity(thumbnail_seasons.len());
                        let mut tasks = Vec::with_capacity(1 + thumbnail_seasons.len());

                        tasks.push(show_task.map(Message::ShowTask));

                        for (season, task) in thumbnail_seasons {
                            seasons.push(season);
                            tasks.push(task.map(Message::SeasonTask));
                        }

                        let home_task = self.home.fetched_show(show, seasons);
                        let samples = Task::batch(tasks);

                        Task::batch([home_task, samples])
                    }
                    FetchId::Season(id) => {
                        let (season, season_task) = match self
                            .db
                            .get_season(id, season_map)
                            .context("Failed to fetch season")
                        {
                            Ok(season) => {
                                tracing::debug!("Fetched season {}", season.0.item.name());
                                season
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        let thumbnail_episodes = match self
                            .db
                            .get_season_episodes(id, limit, offset, filter, sort, episode_map)
                            .context("Failed to fetch season episodes")
                        {
                            Ok(episodes) => {
                                tracing::debug!("Fetched {} season episodes", episodes.len());
                                episodes
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        let mut episodes = Vec::with_capacity(thumbnail_episodes.len());
                        let mut tasks = Vec::with_capacity(1 + thumbnail_episodes.len());
                        tasks.push(season_task.map(Message::SeasonTask));

                        for (episode, task) in thumbnail_episodes {
                            episodes.push(episode);
                            tasks.push(task.map(Message::EpisodeTask))
                        }

                        let samples = Task::batch(tasks);
                        let home_task = self.home.fetched_season(season, episodes);

                        Task::batch([home_task, samples])
                    }
                    FetchId::Episode(id) => {
                        let (episode, sample) = match self
                            .db
                            .get_episode(id, episode_map)
                            .context("Failed to fetch episode")
                        {
                            Ok(episode) => {
                                tracing::debug!("Fetched Episode {}", episode.0.item.name());
                                episode
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        Task::batch([
                            self.home.fetched_episode(episode),
                            sample.map(Message::EpisodeTask),
                        ])
                    }
                    FetchId::Movie(id) => {
                        let (movie, task) = match self
                            .db
                            .get_movie(id, movie_map)
                            .context("Failed to fetch movie")
                        {
                            Ok(movie) => {
                                tracing::debug!("Fetched Movie {}", movie.0.item.name());
                                movie
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        Task::batch([self.home.fetched_movie(movie), task.map(Message::MovieTask)])
                    }
                    FetchId::Collections => {
                        //todo: collection sorts
                        let collections = match self
                            .db
                            .get_collections(collection::Sort::default(), Collection::from_row)
                            .context("Failed to fetch collections")
                        {
                            Ok(collections) => {
                                tracing::debug!("Fetched {} Collections", collections.len());
                                collections
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        self.home.fetched_collections(collections)
                    }
                    FetchId::Collection(id) => {
                        let collection = match self
                            .db
                            .get_collection(id, Collection::from_row)
                            .context("Failed to fetch collection")
                        {
                            Ok(collection) => {
                                tracing::debug!("Fetched Collection {}", collection.name);
                                collection
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        let itriggers = match self
                            .db
                            .get_collection_inserts(id, InsertTrigger::from_row)
                            .context("Failed to fetch collection rules")
                        {
                            Ok(triggers) => {
                                tracing::debug!(
                                    "Fetched {} collection insert triggers",
                                    triggers.len()
                                );
                                triggers
                            }
                            Err(error) => {
                                return Message::anyhow(error).tasked();
                            }
                        };

                        let dtriggers = match self
                            .db
                            .get_collection_deletes(id, DeleteTrigger::from_row)
                            .context("Failed to fetch collection rules")
                        {
                            Ok(triggers) => {
                                tracing::debug!(
                                    "Fetched {} collection delete triggers",
                                    triggers.len()
                                );
                                triggers
                            }
                            Err(error) => {
                                return Message::anyhow(error).tasked();
                            }
                        };

                        let (
                            thumbnail_movies,
                            thumbnail_shows,
                            thumbnail_seasons,
                            thumbnail_episodes,
                        ) = match self
                            .db
                            .get_collection_members(
                                id,
                                limit,
                                offset,
                                filter,
                                sort,
                                movie_map,
                                show_map,
                                season_map,
                                episode_map,
                            )
                            .context("Failed to fetch collection members")
                        {
                            Ok(items) => {
                                tracing::debug!("Fetched Collection items");
                                items
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        let mut movies = Vec::with_capacity(thumbnail_movies.len());
                        let mut shows = Vec::with_capacity(thumbnail_shows.len());
                        let mut seasons = Vec::with_capacity(thumbnail_seasons.len());
                        let mut episodes = Vec::with_capacity(thumbnail_episodes.len());
                        let mut tasks = Vec::with_capacity(
                            thumbnail_movies.len()
                                + thumbnail_shows.len()
                                + thumbnail_seasons.len()
                                + thumbnail_episodes.len(),
                        );

                        for (movie, task) in thumbnail_movies {
                            movies.push(movie);
                            tasks.push(task.map(Message::MovieTask));
                        }

                        for (show, task) in thumbnail_shows {
                            shows.push(show);
                            tasks.push(task.map(Message::ShowTask));
                        }

                        for (season, task) in thumbnail_seasons {
                            seasons.push(season);
                            tasks.push(task.map(Message::SeasonTask));
                        }

                        for (episode, task) in thumbnail_episodes {
                            episodes.push(episode);
                            tasks.push(task.map(Message::EpisodeTask));
                        }

                        let home_task = self.home.fetched_collection(
                            collection, itriggers, dtriggers, movies, shows, seasons, episodes,
                        );
                        let samples = Task::batch(tasks);

                        Task::batch([home_task, samples])
                    }
                    FetchId::Wishlist => {
                        let wishlist = match self
                            .db
                            .get_wishlist(Wish::from_row)
                            .context("Failed to fetch wishlist")
                        {
                            Ok(wish) => {
                                tracing::debug!("Fetched {} Wish items", wish.len());
                                wish
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);
                                return Task::done(msg);
                            }
                        };

                        self.home.fetched_wishlist(wishlist)
                    }
                }
            }
            Message::FetchDirectories => {
                let msg = Message::Fetch {
                    id: FetchId::Directories,
                    filters: filter::Filter::none(),
                    sort: Sort::new(),
                    limit: None,
                    offset: None,
                };

                self.update(msg, now)
            }
            Message::FetchComments(id) => {
                if matches!(self.screen, Screen::Settings) {
                    return Task::none();
                }

                let comments = match self
                    .db
                    .get_video_comments(
                        id,
                        None,
                        None,
                        filter::comments::Filter::default(),
                        sort::comments::Sort::default(),
                        |comment| Comment::load(comment, None),
                    )
                    .context("Failed to fetch video comments")
                {
                    Ok(comments) => {
                        tracing::debug!("Fetched {} comments for {id}", comments.len());
                        comments
                    }
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        return Task::done(msg);
                    }
                };

                match self.screen {
                    Screen::Player => match self.player.as_mut() {
                        Some(player) => player.fetched_comments(id, comments),
                        None => Task::none(),
                    },
                    Screen::Settings => unreachable!(),
                    _ => todo!(),
                }
            }
            Message::ScanShowDir(id) => {
                let discoverer = self.config.general.scan_discoverer;
                let db_path = self.config.db_path();
                let restore = self.config.general.restore_deleted;
                let preferred_sub = self.config.general.preferred_subtitle_codec.clone();
                let preferred_audio = self.config.general.preferred_audio_codec.clone();

                async fn scan_task(
                    db_path: PathBuf,
                    discoverer: bool,
                    id: ShowId,
                    restore: bool,
                    preferred_sub: Option<String>,
                    preferred_audio: Option<String>,
                ) -> Message {
                    let discoverer = scan::discoverer_init(discoverer);
                    let db = match db::Database::open(db_path)
                        .with_context(|| format!("Failed to open database connection"))
                        .context("Show scan failed")
                    {
                        Ok(db) => db,
                        Err(error) => {
                            return Message::anyhow(error);
                        }
                    };

                    let items = || {
                        let sql = "SELECT directory.path AS dir_path, tv_show.path, tv_show.request, tv_show.source FROM tv_show JOIN directory ON tv_show.directory=directory.id WHERE tv_show.id=:id";
                        let mut statement = db.prepare_cached(sql)?;

                        statement.query_row(
                            &[(":id", &rusqlite::types::ToSqlOutput::from(id))],
                            |row| {
                                let path = {
                                    let dir = row.get::<_, String>("dir_path")?;
                                    let path = row.get::<_, String>("path")?;
                                    [dir, path].into_iter().collect::<PathBuf>()
                                };

                                let request = row.get::<_, Option<String>>("request")?;
                                let source = SourceSet::from_row(row, "source")?;

                                Ok((path, request, source))
                            },
                        )
                    };

                    let (path, request, source) = match items()
                        .with_context(|| format!("Failed to retrieve show {id} items"))
                        .context("Show scan failed")
                    {
                        Ok(items) => items,
                        Err(error) => {
                            return Message::anyhow(error);
                        }
                    };

                    let res = scan::scan_show(
                        db.into(),
                        discoverer.as_ref(),
                        path,
                        source,
                        id,
                        request.as_deref(),
                        restore,
                        false,
                        preferred_sub.as_deref(),
                        preferred_audio.as_deref(),
                    )
                    .context("Show scan Failed");

                    if let Err(error) = res {
                        return Message::anyhow(error);
                    }

                    Message::None
                }

                let scanning = self.home.scanning(true);
                let scan = Task::future(scan_task(
                    db_path,
                    discoverer,
                    id,
                    restore,
                    preferred_sub,
                    preferred_audio,
                ))
                .chain(Message::ScanCompleteMini.tasked());

                Task::batch([scanning, scan])
            }
            Message::ScanSeasonDir(id) => {
                let discoverer = self.config.general.scan_discoverer;
                let db_path = self.config.db_path();
                let restore = self.config.general.restore_deleted;
                let preferred_sub = self.config.general.preferred_subtitle_codec.clone();
                let preferred_audio = self.config.general.preferred_audio_codec.clone();

                async fn scan_task(
                    db_path: PathBuf,
                    discoverer: bool,
                    id: SeasonId,
                    restore: bool,
                    preferred_sub: Option<String>,
                    preferred_audio: Option<String>,
                ) -> Message {
                    let discoverer = scan::discoverer_init(discoverer);
                    let db = match db::Database::open(db_path)
                        .with_context(|| format!("Failed to open database connection"))
                        .context("Season scan failed")
                    {
                        Ok(db) => db,
                        Err(error) => {
                            return Message::anyhow(error);
                        }
                    };

                    let items = || {
                        let sql = "SELECT directory.path AS dir_path, tv_show.path AS show_path, season.path, season.show_id, season.season_number, season.request, season.source FROM season JOIN tv_show ON tv_show.id=season.show_id JOIN directory ON tv_show.directory=directory.id WHERE season.id=:id";

                        let mut statement = db.prepare_cached(sql)?;

                        statement.query_row(
                            &[(":id", &rusqlite::types::ToSqlOutput::from(id))],
                            |row| {
                                let path = {
                                    let dir = row.get::<_, String>("dir_path")?;
                                    let show = row.get::<_, String>("show_path")?;
                                    let path = row.get::<_, String>("path")?;
                                    [dir, show, path].into_iter().collect::<PathBuf>()
                                };

                                let request = row.get::<_, Option<String>>("request")?;
                                let source = SourceSet::from_row(row, "source")?;
                                let number = row.get::<_, u16>("season_number")?;
                                let show = ShowId::from_child(row)?;

                                Ok((path, request, source, show, number))
                            },
                        )
                    };

                    let (path, request, source, show, number) = match items()
                        .with_context(|| format!("Failed to retrieve season {id} items"))
                        .context("Season scan failed")
                    {
                        Ok(items) => items,
                        Err(error) => {
                            return Message::anyhow(error);
                        }
                    };

                    let res = scan::scan_season(
                        db.into(),
                        discoverer.as_ref(),
                        path,
                        source,
                        show,
                        id,
                        number,
                        request.as_deref(),
                        restore,
                        false,
                        preferred_sub.as_deref(),
                        preferred_audio.as_deref(),
                    )
                    .context("Season scan Failed");

                    if let Err(error) = res {
                        return Message::anyhow(error);
                    }

                    Message::None
                }

                let scanning = self.home.scanning(true);
                let scan = Task::future(scan_task(
                    db_path,
                    discoverer,
                    id,
                    restore,
                    preferred_sub,
                    preferred_audio,
                ))
                .chain(Message::ScanCompleteMini.tasked());

                Task::batch([scanning, scan])
            }
            Message::SaveComments(comments) => {
                for comment in comments {
                    let query = comment.insert();
                    if let Some(succ) = query
                        .execute(&self.db)
                        .with_ctx_log(|| format!("Video Comment {} saving ", comment.id))
                    {
                        succ.log()
                    }
                }

                Task::none()
            }
            Message::LoadSearch(search, filter) => {
                let items = match self
                    .db
                    .search(
                        search.clone(),
                        filter,
                        self.config.search_limit(),
                        home::SearchView::new,
                    )
                    .context("Failed to fetch search results")
                {
                    Ok(items) => {
                        tracing::debug!("Fetched Search {search} items");
                        items
                    }
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        return Task::done(msg);
                    }
                };

                self.home.loaded_search(items)
            }
            Message::FetchMembershipIds(item) => {
                let collections = match self
                    .db
                    .get_collections(collection::Sort::View, SimpleCollection::from_row)
                    .context("Fetching simple collections")
                {
                    Ok(collections) => {
                        tracing::debug!("Fetched {} Simple Collections", collections.len());
                        collections
                    }
                    Err(error) => {
                        return Message::anyhow(error).tasked();
                    }
                };
                let memberships = match self
                    .db
                    .get_item_membership_ids(item)
                    .context("Failed to fetch media collection memberships")
                {
                    Ok(memberships) => {
                        tracing::debug!("Fetched Item {item:?} memberships ids");
                        memberships
                    }
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        return Task::done(msg);
                    }
                };

                match self.player.as_mut() {
                    Some(player) => player.fetched_collections(collections, memberships),

                    None => self.home.fetched_memberships_ids(memberships),
                }
            }
            Message::FetchMemberships(item) => {
                let memberships = match self
                    .db
                    .get_item_membership_ids(item)
                    .and_then(|collections| {
                        self.db.get_memberships(
                            collections,
                            None,
                            None,
                            collection::Sort::default(),
                            SimpleCollection::from_row,
                        )
                    })
                    .context("Failed to fetch collections")
                {
                    Ok(memberships) => {
                        tracing::debug!("Fetched Item {item:?} memberships ids");
                        memberships
                    }
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        return Task::done(msg);
                    }
                };

                self.home.fetched_memberships(memberships)
            }
            Message::FetchVideoInfo(video) => {
                let info = match self
                    .db
                    .get_video_info(video)
                    .context("Failed to get video info")
                {
                    Ok(info) => {
                        tracing::debug!("Fetched {} video info for Video {video}", info.len());
                        info
                    }
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        return Task::done(msg);
                    }
                };

                self.home.fetched_video_info(info)
            }
            Message::FetchAudio(video) => {
                let audio = match self
                    .db
                    .get_video_audios(video)
                    .context("Failed to fetch video audio data")
                {
                    Ok(audio) => {
                        tracing::debug!("Fetched {} audio for Video {video}", audio.len());
                        audio
                    }
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        return Task::done(msg);
                    }
                };

                self.home.fetched_audio(audio)
            }
            Message::FetchSubtitles(video) => {
                let subtitles = match self
                    .db
                    .get_video_subtitles(video)
                    .context("Failed to fetch video subtitle data")
                {
                    Ok(subtitles) => {
                        tracing::debug!("Fetched {} subtitles for Video {video}", subtitles.len());
                        subtitles
                    }
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        return Task::done(msg);
                    }
                };

                self.home.fetched_subs(subtitles)
            }
            Message::FetchPaths(fetch) => {
                let paths = match fetch {
                    FetchPath::Movie { id, dir } => {
                        self.db.get_movie_paths(id, dir).with_context(|| {
                            format!("Failed to retrieve movie paths on id {id}, dir {dir}")
                        })
                    }
                    FetchPath::Show { id, dir } => {
                        self.db.get_show_paths(id, dir).with_context(|| {
                            format!("Failed to retrieve show paths on id {id}, dir {dir}")
                        })
                    }
                    FetchPath::Season { id, show } => {
                        self.db.get_season_paths(id, show).with_context(|| {
                            format!("Failed to retrieve season paths on id {id}, show {show}")
                        })
                    }
                    FetchPath::Episode { id, season } => {
                        self.db.get_episode_paths(id, season).with_context(|| {
                            format!("Failed to retrieve episode paths on id {id}, season {season}")
                        })
                    }
                }
                .context("Failed to fetch media paths");

                match paths {
                    Ok((paths, dir)) => self.home.fetched_paths(dir, paths),
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        Task::done(msg)
                    }
                }
            }
            Message::ToggleMembership { item, collections } => {
                let msg = match self
                    .db
                    .toggle_membership(item, collections)
                    .context("Failed to toggle collection memberships")
                {
                    Ok(true) => Message::success("Collections Updated!"),
                    Ok(false) => Message::None,
                    Err(error) => Message::anyhow(error),
                };

                let refresh = self.home.content_refresh();
                Task::batch([Task::done(msg), refresh])
            }
            Message::LastWatched(id) => {
                let now = Local::now();
                let now = models::datetime_to_sql(&now);

                match id {
                    VideoId::Movie(id) => match self
                        .db
                        .last_watched_movie(id, now)
                        .context("Failed to update last watched ")
                    {
                        Ok(_) => {
                            tracing::debug!("Updated {id:?} last watched");
                            Task::none()
                        }
                        Err(error) => Task::done(Message::anyhow(error)),
                    },
                    VideoId::Episode(id) => match self
                        .db
                        .last_watched_episode(id, now)
                        .context("Failed to update last watched ")
                    {
                        Ok(_) => {
                            tracing::debug!("Updated {id:?} last watched");
                            Task::none()
                        }
                        Err(error) => Task::done(Message::anyhow(error)),
                    },
                }
            }
            Message::VideoStats(item) => {
                for sub in item.subtitles {
                    sub.save()
                        .execute(&self.db)
                        .with_ctx_log(|| format!("Video Stats saving subtitle {} ", sub.id));
                }

                match self
                    .db
                    .update_video_stats(
                        item.id,
                        item.watch_count,
                        item.progress,
                        item.duration,
                        item.subtitle_id,
                        item.audio_id,
                    )
                    .context("Failed to update video stats")
                {
                    Ok(_) => {
                        tracing::debug!("Updated {:?} statistics", item.id);
                    }
                    Err(error) => return Task::done(Message::anyhow(error)),
                }

                Task::none()
            }
            Message::Random => {
                let random = match self.db.get_random().context("Failed to fetch random media") {
                    Ok(random) => {
                        tracing::debug!("Fetched random media {random:?}");
                        random
                    }
                    Err(error) => {
                        let msg = Message::anyhow(error);
                        return Task::done(msg);
                    }
                };

                self.home.goto(random.into(), now)
            }
            Message::SettingsOpen => self.settings(),
            Message::SaveSettings => {
                self.screen = Screen::Home;

                let Some(settings) = self.settings.take() else {
                    return Task::none();
                };

                tracing::debug!("Saving settings");

                self.home.layout(settings.config.layout());
                self.home
                    .recents_limit(settings.config.general.recents_limit);

                let home_scroll = self.home.update_page_scroll();

                let (config, directories) = settings.save();
                let writer = self.config.span_writer.take();

                let prev_rating = self.config.general.tmdb_rating;
                let new_rating = config.general.tmdb_rating;

                self.config = config;
                self.config.span_writer = writer;

                let mut refresh = false;
                let mut scans = vec![];
                let mut dirs = vec![];

                for (dir, op, scan, source_changed) in directories {
                    if scan && !matches!(op, Some(registry::db::Operation::Delete)) {
                        refresh = true;
                        scans.push(dir.clone())
                    }

                    if let Some(op) = op {
                        refresh = true;
                        dirs.push((dir, op, source_changed))
                    }
                }

                let dir = match self
                    .db
                    .toggle_directories(dirs)
                    .context("Failed to toggle directories")
                {
                    Ok(true) => Message::success("Directories Updated!").tasked(),
                    Ok(false) => Message::None.tasked(),
                    Err(error) => Message::anyhow(error).tasked(),
                };

                let home_task = if !scans.is_empty() {
                    self.home.scanning(true)
                } else {
                    Task::none()
                };
                let refresh = if refresh {
                    self.home.refresh()
                } else {
                    Task::none()
                };
                let discoverer = self.config.general.scan_discoverer;
                let db_path = self.config.db_path();
                let movie_depth = self.config.general.movie_depth;
                let restore = self.config.general.restore_deleted;
                let preferred_sub = self.config.general.preferred_subtitle_codec.clone();
                let preferred_audio = self.config.general.preferred_audio_codec.clone();

                let scans = scan_task(
                    db_path,
                    scans,
                    discoverer,
                    movie_depth,
                    restore,
                    preferred_sub,
                    preferred_audio,
                );

                let auth = self.config.tmdb_auth();

                let auth = if !auth.is_empty() {
                    tracing::debug!("Updating TMDB API token");
                    let auth_tx = self.auth_tx.clone();

                    Task::perform(async move { auth_tx.send(auth).await }, |_| Message::None)
                } else {
                    Task::none()
                };

                let rating = if prev_rating != new_rating {
                    tracing::debug!("Updating TMDB rating option");
                    let rating_tx = self.rating_tx.clone();

                    Task::perform(async move { rating_tx.send(new_rating).await }, |_| {
                        Message::None
                    })
                } else {
                    Task::none()
                };

                Task::batch([auth, home_scroll, rating, dir, home_task, refresh]).chain(scans)
            }
            Message::Layout(layout) => {
                self.config.general.layout = layout;
                Task::none()
            }
            Message::Scan => {
                let dirs = match self
                    .db
                    .get_directories()
                    .context("Failed to fetch directories for scanning")
                {
                    Ok(dirs) => dirs,
                    Err(error) => {
                        return Task::done(Message::anyhow(error));
                    }
                };

                let home_task = self.home.scanning(true);
                let discoverer = self.config.general.scan_discoverer;
                let db_path = self.config.db_path();
                let movie_depth = self.config.general.movie_depth;
                let restore = self.config.general.restore_deleted;
                let preferred_sub = self.config.general.preferred_subtitle_codec.clone();
                let preferred_audio = self.config.general.preferred_audio_codec.clone();

                let scan = scan_task(
                    db_path,
                    dirs,
                    discoverer,
                    movie_depth,
                    restore,
                    preferred_sub,
                    preferred_audio,
                );

                Task::batch([home_task, scan])
            }
            Message::ScanComplete(scanned) => {
                tracing::debug!("Directory scan complete");
                let last_scan = Local::now();
                let last_scan = models::datetime_to_sql(&last_scan);

                let _todo = match self
                    .db
                    .last_scans(scanned, last_scan)
                    .context("Failed to update directories last scanned")
                {
                    Ok(rows) => {
                        tracing::debug!("Directories last scanned updated {rows} rows");
                        rows
                    }
                    Err(error) => {
                        return Task::done(Message::anyhow(error));
                    }
                };

                self.home.scanning(false)
            }
            Message::ScanCompleteMini => self.home.scanning(false),
            Message::MovieTask(home::MovieItemTask { id, kind }) => {
                self.home.movie_task(id, kind, now)
            }
            Message::ShowTask(home::ShowItemTask { id, kind }) => {
                self.home.show_task(id, kind, now)
            }
            Message::SeasonTask(home::SeasonItemTask { id, kind }) => {
                self.home.season_task(id, kind, now)
            }
            Message::EpisodeTask(home::EpisodeItemTask { id, kind }) => {
                self.home.episode_task(id, kind, now)
            }
            Message::WishTask(task) => self.home.wish_task(task, now),
            Message::Triggers {
                inserts,
                deletes,
                removed_inserts,
                removed_deletes,
            } => {
                let mut succs = vec![];
                let mut fails = vec![];

                for (trigger, roe) in inserts {
                    match trigger
                        .insert()
                        .execute(&self.db)
                        .with_context(|| format!("InsertTrigger {} insertion ", trigger.id))
                    {
                        Ok(succ) => {
                            succ.log();
                            succs.push(succ);
                        }
                        Err(fail) => {
                            fails.push((fail.to_string(), toast::Status::Error, false));
                            fail.log_err();
                        }
                    };

                    match trigger
                        .save(&self.db)
                        .with_context(|| format!("InsertTrigger {} saving", trigger.id))
                    {
                        Ok(_) => {
                            tracing::debug!("{} saved", trigger.id)
                        }
                        Err(fail) => {
                            fails.push((fail.to_string(), toast::Status::Error, false));
                            fail.log_err();
                        }
                    }

                    if roe {
                        match trigger
                            .run_on_existing(&mut self.db)
                            .with_context(|| format!("InsertTrigger {} ROE", trigger.id))
                        {
                            Ok(_) => {
                                tracing::debug!("{} run-on-existing successful", trigger.name)
                            }
                            Err(fail) => {
                                fails.push((fail.to_string(), toast::Status::Error, false));
                                fail.log_err();
                            }
                        }
                    }
                }

                for (trigger, roe) in deletes {
                    match trigger
                        .insert()
                        .execute(&self.db)
                        .with_context(|| format!("DeleteTrigger {} insertion", trigger.id))
                    {
                        Ok(succ) => {
                            succ.log();
                            succs.push(succ);
                        }
                        Err(fail) => {
                            fails.push((fail.to_string(), toast::Status::Error, false));
                            fail.log_err();
                        }
                    };

                    match trigger
                        .save(&self.db)
                        .with_context(|| format!("DeleteTrigger {} save", trigger.id))
                    {
                        Ok(_) => {
                            tracing::debug!("{} saved", trigger.name)
                        }
                        Err(fail) => {
                            fails.push((fail.to_string(), toast::Status::Error, false));
                            fail.log_err();
                        }
                    }

                    if roe {
                        match trigger
                            .run_on_existing(&mut self.db)
                            .with_context(|| format!("DeleteTrigger {} ROE", trigger.id))
                        {
                            Ok(_) => {
                                tracing::debug!("{} run-on-existing successful", trigger.name)
                            }
                            Err(fail) => {
                                fails.push((fail.to_string(), toast::Status::Error, false));
                                fail.log_err();
                            }
                        }
                    }
                }

                for trigger in removed_inserts {
                    let name = trigger.name.clone();
                    let id = trigger.id;
                    match trigger
                        .remove(&self.db)
                        .with_context(|| format!("InsertTrigger {id} remove"))
                    {
                        Ok(_) => {
                            tracing::debug!("{} removed", name);
                        }
                        Err(fail) => {
                            fails.push((fail.to_string(), toast::Status::Error, false));
                            fail.log_err();
                        }
                    }
                }

                for trigger in removed_deletes {
                    let name = trigger.name.clone();
                    let id = trigger.id;
                    match trigger
                        .remove(&self.db)
                        .with_context(|| format!("DeleteTrigger {id} remove"))
                    {
                        Ok(_) => {
                            tracing::debug!("{} removed", name);
                        }
                        Err(fail) => {
                            fails.push((fail.to_string(), toast::Status::Error, false));
                            fail.log_err();
                        }
                    }
                }

                let succ = if !succs.is_empty() {
                    Task::done(Message::success(format!(
                        "{} trigger successes",
                        succs.len()
                    )))
                } else {
                    Task::none()
                };

                let fails = Task::done(Message::PushToasts(fails));

                Task::batch([succ, fails, Message::Refresh(now, true).tasked()])
            }
            Message::RemoveCollection(id) => match self
                .db
                .remove_collection(id)
                .context("Failed to remove collection")
            {
                Ok(rows) if rows > 0 => Message::success("Collection Deleted").tasked(),
                Ok(_) => Task::none(),
                Err(error) => Message::anyhow(error).tasked(),
            },
            Message::RemoveCollectionItems { collection, items } => {
                match self
                    .db
                    .remove_collection_items(collection, items)
                    .with_context(|| format!("Failed to remove collection {items}"))
                {
                    Ok(rows) if rows > 0 => Message::success("Collection Items removed").tasked(),
                    Ok(_) => Task::none(),
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            Message::PlaylistSave(playlist) => {
                let now = Local::now();
                let name = format!("Saved Playlist#{}", now.format("%Y/%m/%d"));
                let icon = icons::Icon::playlist();

                let (new, query) =
                    Collection::new(name, None, CollectionView::Shown, Some(icon), None);

                match query.execute(&self.db) {
                    Ok(succ) => succ.log(),
                    Err(error) => {
                        let msg = Message::anyhow(error).tasked();

                        return msg;
                    }
                };

                match self
                    .db
                    .insert_collection_items(new.id, playlist.origins)
                    .context("Failed to insert collection items")
                {
                    Ok(rows) => {
                        tracing::debug!("Inserted {rows} playlist collection items");
                        Message::success("Saved Playlist").tasked()
                    }
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            Message::GeneratedPoster { id, img } => {
                tracing::debug!("Saving generated thumbnail on {id}");

                let db = self.config.db_path();

                let path = self.config.images_path();

                Task::future(async move {
                    devutils::image_ops::save_generated_poster(id, img, db, path);
                })
                .discard()
            }
            Message::Wish(wsg) => {
                //
                match wsg {
                    WishMessage::New {
                        name,
                        kind,
                        source,
                        source_id,
                    } => {
                        let source_str = source.to_str().to_owned();
                        let wish = Wish::new(name.clone(), kind.clone(), source_str);
                        let wish_id = wish.id;

                        match wish
                            .insert()
                            .execute(&self.db)
                            .with_context(|| "Failed to insert new wishlist item")
                        {
                            Ok(succ) => succ.log(),
                            Err(error) => {
                                let msg = Message::anyhow(error);

                                return Task::done(msg);
                            }
                        }

                        if let Some((query, id)) = source.wish_request(wish_id, name, kind)
                            && let Some(succ) = query.execute(&self.db).with_ctx_log(|| {
                                format!("Failed to insert wish {wish_id} request {id}")
                            })
                        {
                            succ.log();
                            if let Some(succ) = Wish::set_source_request(
                                wish_id,
                                source.to_str().to_owned(),
                                id.clone(),
                            )
                            .execute(&self.db)
                            .with_ctx_log(|| {
                                format!("Failed to update wish {wish_id} source request {id}")
                            }) {
                                succ.log()
                            }
                        };

                        if let Some(source_id) = source_id
                            && let Some(query) = source.set_wish_source_id(wish_id, source_id)
                            && let Some(succ) = query.execute(&self.db).with_ctx_log(|| {
                                format!(
                                    "Failed to update wish {wish_id} source {} id {}",
                                    source.to_str(),
                                    source_id.to_str()
                                )
                            })
                        {
                            succ.log()
                        }

                        Message::Fetch {
                            id: FetchId::Wishlist,
                            filters: filter::Filter::none(),
                            sort: sort::Sort::default(),
                            limit: None,
                            offset: None,
                        }
                        .tasked()
                    }
                    WishMessage::Update {
                        wish,
                        name,
                        kind,
                        source,
                        prev_source,
                        source_id,
                    } => {
                        let update = Wish::update(
                            wish,
                            name.clone(),
                            kind.clone(),
                            source.to_str().to_owned(),
                        );

                        match update
                            .execute(&self.db)
                            .with_context(|| "Failed to update wishlist item")
                        {
                            Ok(succ) => succ.log(),
                            Err(error) => {
                                let msg = Message::anyhow(error);

                                return Task::done(msg);
                            }
                        }

                        if let Some(prev_source) = prev_source {
                            if let Some(query) = prev_source.delete_wish(wish)
                                && let Some(succ) = query.execute(&self.db).with_ctx_log(|| {
                                    format!("Failed to delete previous wish {wish} source")
                                })
                            {
                                succ.log();
                            }

                            if let Some((query, request)) = source.wish_request(wish, name, kind)
                                && let Some(succ) = query.execute(&self.db).with_ctx_log(|| {
                                    format!("Failed to delete previous wish {wish} source")
                                })
                            {
                                succ.log();
                                if let Some(succ) = Wish::set_source_request(
                                    wish,
                                    source.to_str().to_owned(),
                                    request.clone(),
                                )
                                .execute(&self.db)
                                .with_ctx_log(|| {
                                    format!("Failed to update wish {wish} source request {request}")
                                }) {
                                    succ.log()
                                }
                            }
                        }

                        if let Some(source_id) = source_id
                            && let Some(query) = source.set_wish_source_id(wish, source_id)
                            && let Some(succ) = query.execute(&self.db).with_ctx_log(|| {
                                format!(
                                    "Failed to update wish {wish} source {} id {}",
                                    source.to_str(),
                                    source_id.to_str()
                                )
                            })
                        {
                            succ.log()
                        }

                        Task::batch([
                            Message::success("Wish Updated!").tasked(),
                            self.home.content_refresh(),
                        ])
                    }
                    WishMessage::SetCompletion { wish, completed } => {
                        match Wish::set_completion(wish, completed)
                            .execute(&self.db)
                            .context("Failed to update wish completion")
                            .with_context(|| {
                                format!("Failed to update wish {wish} completion {completed}")
                            }) {
                            Ok(succ) => {
                                succ.log();
                                Message::success("Updated Wish!").tasked()
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);

                                Task::done(msg)
                            }
                        }
                    }
                    WishMessage::Delete(wish) => {
                        match Wish::delete(wish)
                            .execute(&self.db)
                            .context("Failed to delete wish")
                            .with_context(|| format!("Failed to delete wish {wish}"))
                        {
                            Ok(succ) => {
                                succ.log();
                                Task::batch([
                                    Message::success("Deleted Wish!").tasked(),
                                    self.home.content_refresh(),
                                ])
                            }
                            Err(error) => {
                                let msg = Message::anyhow(error);

                                Task::done(msg)
                            }
                        }
                    }
                }
            }
            Message::FetchEpisode(season, number) => {
                let episode = match self
                    .db
                    .get_season_episode(season, number, EpisodeId::from_row)
                    .with_context(|| format!("Fetching season {season} episode {number}"))
                    .context("Could not fetch episode")
                {
                    Ok(Some(episode)) => episode,
                    Ok(None) => {
                        tracing::error!("Could not find season {season} episode {number}");
                        return Message::error("Episode not found", false).tasked();
                    }
                    Err(error) => {
                        return Message::anyhow(error).tasked();
                    }
                };

                self.home.goto_episode(episode, now)
            }
            Message::FetchSeason(show, number) => {
                let season = match self
                    .db
                    .get_show_season(show, number, SeasonId::from_row)
                    .with_context(|| format!("Fetching show {show} season {number}"))
                    .context("Could not fetch season")
                {
                    Ok(Some(season)) => season,
                    Ok(None) => {
                        tracing::error!("Could not find show {show} season {number}");
                        return Message::error("Season not found", false).tasked();
                    }
                    Err(error) => {
                        return Message::anyhow(error).tasked();
                    }
                };

                self.home.goto_season(season, now)
            }
        }
    }

    pub fn view(&self) -> impl Widget<Message> {
        let theme = self.theme_ref();
        let content = match self.screen {
            Screen::Home => self
                .home
                .view(
                    theme,
                    self.now,
                    self.config.general.show_dirs,
                    self.config
                        .keystore
                        .get_home_binding(crate::config::HomeAction::CloseModal),
                )
                .map(Message::Home)
                .boxed(),
            Screen::Player => {
                let player = self.player.as_ref().unwrap();

                player.view(theme, self.now).map(Message::Player).boxed()
            }
            Screen::Settings => {
                let settings = self.settings.as_ref().unwrap();
                settings.view().map(Message::Settings).boxed()
            }
        };

        toast::manager(
            content,
            &self.toasts,
            Message::CloseToast,
            toast::Settings {
                text_size: typo::H7,
                text_font: typo::medium_font(),
                close_icon: icons::CANCEL,
                close_size: typo::P,
                close_font: icons::FONT,
            },
        )
    }

    pub fn theme_ref(&self) -> &Theme {
        match self.settings.as_ref() {
            Some(settings) => settings.config.theme_ref(),
            None => self.config.theme_ref(),
        }
    }

    pub fn theme(&self) -> Theme {
        self.theme_ref().clone()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let (animating, player) = self
            .player
            .as_ref()
            .map(|player| (player.is_animating(self.now), player.subscription()))
            .unwrap_or((false, Subscription::none()));
        let player = player.map(Message::Player);

        let animating = if self.home.is_animating(self.now) || animating {
            window::frames().map(|_| Message::Animate)
        } else {
            Subscription::none()
        };

        let keys = keyboard::listen().map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. } => {
                Message::KeyPress { key, modifiers }
            }
            keyboard::Event::KeyReleased { key, modifiers, .. } => {
                Message::KeyRelease { key, modifiers }
            }
            _ => Message::None,
        });

        let mouse = event::listen_with(|event, status, _todo| {
            if !matches!(status, event::Status::Ignored) {
                return None;
            }

            let event::Event::Mouse(mouse::Event::ButtonPressed(button)) = event else {
                return None;
            };

            match button {
                mouse::Button::Forward => Some(Message::Forward),
                mouse::Button::Back => Some(Message::Back),
                _ => None,
            }
        });

        let exit = window::close_requests().map(Message::ExitRequested);

        let home = self.home.subscription();

        let refresh =
            time::every(self.config.refresh_interval()).map(|at| Message::Refresh(at, false));

        Subscription::batch([animating, keys, mouse, exit, player, refresh, home])
    }

    fn settings(&mut self) -> Task<Message> {
        let (settings, tasks) = Settings::boot(self.config.clone(), self.available_fonts.clone());
        self.screen = Screen::Settings;
        self.settings = Some(settings);

        tasks
    }

    fn push_toast(&mut self, toast: toast::Toast, log: bool) {
        use toast::Status;
        use tracing::{debug, error, info, warn};

        if log {
            match toast.status {
                Status::Info => info!(toast.message),
                Status::Warn => warn!(toast.message),
                Status::Success => debug!(toast.message),
                Status::Error => error!(toast.message),
            }
        }

        self.toasts.push(toast);
    }

    fn push_toasts(&mut self, toasts: impl Iterator<Item = (toast::Toast, bool)>) {
        for (toast, log) in toasts {
            self.push_toast(toast, log)
        }
    }

    fn play_season(
        &self,
        season: SeasonId,
        origin: Option<ItemId>,
    ) -> Result<(Playlist, Vec<String>), Error> {
        let recent = self.db.get_season(season, EpisodeId::from_recents)?;

        let sort = {
            let mut sort = Sort::release();
            sort.push(SortKind::Name);

            sort
        };

        let items = self
            .db
            .get_season_videos(season, None, None, filter::Filter::none(), sort)?;

        let pos = recent
            .and_then(|recent| {
                items
                    .iter()
                    .position(|item| item.id == VideoId::Episode(recent))
            })
            .unwrap_or_default();

        let (valid, invalid): (Vec<_>, Vec<_>) = items
            .into_iter()
            .map(|item| {
                match item.path.try_exists() {
                    Ok(true) => Ok(item),
                    Ok(false) => {
                        let err = anyhow!(
                            "Play item {} at path {} does not exist",
                            item.id,
                            item.path.display()
                        );

                        Err(err)
                    }
                    Err(error) => Err(error.into()),
                }
                .with_context(|| format!("Play season {season} items "))
            })
            .partition(Result::is_ok);

        let valid = valid.into_iter().map(Result::unwrap);
        let mut playlist = Playlist::new(valid, origin.unwrap_or(season.into()));
        playlist.position(pos);

        let invalid = invalid
            .into_iter()
            .map(|error| error.unwrap_err().to_string())
            .collect::<Vec<_>>();

        Ok((playlist, invalid))
    }

    fn play_show(&self, show: ShowId) -> Result<(Playlist, Vec<String>), Error> {
        let recent = self.db.get_show(show, SeasonId::from_recents)?;

        let sort = {
            let mut sort = Sort::release();
            sort.push(SortKind::Name);

            sort
        };

        let seasons = self.db.get_show_seasons(
            show,
            None,
            None,
            filter::Filter::none(),
            sort,
            SeasonId::from_row,
        )?;

        let mut errors = vec![];
        let mut playlist = Playlist::empty();

        for season in seasons {
            let (season_playlist, mut season_errors) =
                self.play_season(season, Some(show.into()))?;
            errors.append(&mut season_errors);
            playlist = playlist.merge(season_playlist, recent == Some(season));
        }

        Ok((playlist, errors))
    }

    fn play_item(&mut self, item: ItemId) -> Result<(Playlist, Vec<String>), Error> {
        match item {
            ItemId::Movie(id) => {
                let item = self
                    .db
                    .get_video(id)
                    .with_context(|| format!("Failed to fetch movie {id}"))
                    .context("Could not retrieve movie")?;

                let Some(item) = item else {
                    return Ok((Playlist::empty(), vec!["Movie Archived".to_owned()]));
                };

                if item.path.try_exists()? {
                    tracing::debug!("Movie {} Play item fetched", item.name);
                    Ok((Playlist::single(item), vec![]))
                } else {
                    let err = anyhow!(
                        "Play movie {} at path {} does not exist",
                        item.id,
                        item.path.display()
                    );
                    Err(err)
                }
            }
            ItemId::Episode(id) => {
                let item = self
                    .db
                    .get_video(id)
                    .with_context(|| format!("Failed to fetch episode {id}"))
                    .context("Could not retrieve episode")?;

                let Some(item) = item else {
                    return Ok((Playlist::empty(), vec!["Episode Archived".to_owned()]));
                };

                if item.path.try_exists()? {
                    tracing::debug!("Episode {} Play item fetched", item.name);
                    Ok((Playlist::single(item), vec![]))
                } else {
                    let err = anyhow!(
                        "Play episode {} at path {} does not exist",
                        item.id,
                        item.path.display()
                    );
                    Err(err)
                }
            }
            ItemId::Season(id) => self.play_season(id, None),
            ItemId::Show(id) => self.play_show(id),
        }
    }

    fn play_items(&mut self, items: impl Iterator<Item = ItemId>, flip: bool) -> Task<Message> {
        let mut errors = vec![];
        let mut playlist = Playlist::empty();

        for item in items {
            let (item_playlist, invalid_paths) = match self.play_item(item) {
                Ok(list) => list,
                Err(error) => {
                    let msg = (error.to_string(), toast::Status::Error, false);
                    errors.push(msg);
                    error.log_err();
                    continue;
                }
            };
            if item_playlist.is_empty() {
                let invalids = invalid_paths
                    .into_iter()
                    .map(|message| (message, toast::Status::Error, false));

                errors.extend(invalids)
            } else {
                let invalids = invalid_paths
                    .into_iter()
                    .map(|message| (message, toast::Status::Warn, false));
                errors.extend(invalids);
                playlist = playlist.merge(item_playlist, flip)
            }
        }

        let (player, player_tasks) = Player::boot(
            self.window,
            self.config.video.clone(),
            playlist,
            self.available_fonts.clone(),
            self.config.general.preferred_subtitle_codec.clone(),
        );
        self.player = Some(player);
        self.screen = Screen::Player;

        Task::batch([
            player_tasks.map(Message::Player),
            Task::done(Message::PushToasts(errors)),
        ])
    }

    fn action(&mut self, action: Action, now: Instant) -> Task<Message> {
        match action {
            Action::Home(hat) => self.home.action(hat, now),
            Action::Player(pat) => self
                .player
                .as_mut()
                .map(|player| player.action(pat, now))
                .unwrap_or_default(),
            Action::Settings(sat) => self
                .settings
                .as_mut()
                .map(|settings| settings.action(sat))
                .unwrap_or_default(),
        }
    }
}

fn movie_map(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(home::MovieItem, Task<home::MovieItemTask>)> {
    Movie::from_row(row).map(home::MovieItem::new)
}

fn show_map(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(home::ShowItem, Task<home::ShowItemTask>)> {
    Show::from_row(row).map(home::ShowItem::new)
}

fn season_map(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(home::SeasonItem, Task<home::SeasonItemTask>)> {
    Season::from_row(row).map(home::SeasonItem::new)
}

fn episode_map(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<(home::EpisodeItem, Task<home::EpisodeItemTask>)> {
    Episode::from_row(row).map(home::EpisodeItem::new)
}

fn scan_task(
    db_path: std::path::PathBuf,
    dirs: Vec<Directory>,
    discoverer: bool,
    movie_depth: u8,
    restore: bool,
    preferred_sub: Option<String>,
    preferred_audio: Option<String>,
) -> Task<Message> {
    Task::perform(
        async move {
            scan::scan_dirs(
                db_path,
                dirs,
                discoverer,
                movie_depth,
                restore,
                preferred_sub,
                preferred_audio,
            )
        },
        Message::ScanComplete,
    )
}

fn update_show_requests(
    trans: &rusqlite::Transaction<'_>,
    show: ShowId,
    source: SourceSet,
    show_request: String,
) -> error::Result<()> {
    use rusqlite::types::ToSqlOutput;

    struct RequestSeason {
        id: SeasonId,
        number: u16,
    }

    struct RequestEpisode {
        id: EpisodeId,
        number: u16,
    }

    let mut statement = trans
        .prepare_cached("SELECT id, season_number FROM season WHERE show_id=:show")
        .context("Fetching child seasons")?;

    let seasons = statement
        .query_map(&[(":show", &ToSqlOutput::from(show))], |row| {
            Ok(RequestSeason {
                id: SeasonId::from_row(row)?,
                number: row.get::<_, u16>("season_number")?,
            })
        })
        .context("Querying child seasons")?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    for season in seasons {
        let Some((query, season_request)) =
            source.season_request(season.id, &show_request, season.number)
        else {
            continue;
        };

        let Some(succ) = query.execute(trans).with_ctx_log(|| {
            format!(
                "Insert season {} source {} request {season_request}",
                season.id,
                source.to_str()
            )
        }) else {
            continue;
        };

        succ.log();
        let Some(_) = trans
            .execute(
                "UPDATE season SET source=:source, request=:request WHERE id=:id",
                &[
                    (":id", &ToSqlOutput::from(season.id)),
                    (":source", &ToSqlOutput::from(source)),
                    (":request", &ToSqlOutput::from(season_request.as_str())),
                ],
            )
            .with_ctx_log(|| {
                format!(
                    "Updating season {} source {} request {season_request}",
                    season.id,
                    source.to_str()
                )
            })
        else {
            continue;
        };

        let Some(mut statement) = trans
            .prepare_cached("SELECT id, episode_number FROM episode WHERE season_id=:season")
            .with_ctx_log(|| format!("Fetching season {} child episodes", season.id))
        else {
            continue;
        };

        let Some(episodes) = statement
            .query_map(&[(":season", &ToSqlOutput::from(season.id))], |row| {
                Ok(RequestEpisode {
                    id: EpisodeId::from_row(row)?,
                    number: row.get::<_, u16>("episode_number")?,
                })
            })
            .and_then(|eps| eps.collect::<rusqlite::Result<Vec<_>>>())
            .with_ctx_log(|| format!("Querying season {} child episodes", season.id))
        else {
            continue;
        };

        for episode in episodes {
            let Some((query, episode_request)) =
                source.episode_request(episode.id, &season_request, season.number, episode.number)
            else {
                continue;
            };

            let Some(succ) = query.execute(trans).with_ctx_log(|| {
                format!(
                    "Insert episode {} season {} source {} request {episode_request}",
                    episode.id,
                    season.id,
                    source.to_str()
                )
            }) else {
                continue;
            };

            succ.log();

            let Some(_) = trans
                .execute(
                    "UPDATE episode SET source=:source, request=:request WHERE id=:id",
                    &[
                        (":id", &ToSqlOutput::from(episode.id)),
                        (":source", &ToSqlOutput::from(source)),
                        (":request", &ToSqlOutput::from(season_request.as_str())),
                    ],
                )
                .with_ctx_log(|| {
                    format!(
                        "Updating episode {} season {} source {} request {episode_request}",
                        episode.id,
                        season.id,
                        source.to_str()
                    )
                })
            else {
                continue;
            };
        }
    }

    Ok(())
}
