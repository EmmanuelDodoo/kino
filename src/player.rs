use core::{Context, ContextLog, Error, Log, anyhow, error, variants};
use iced::{
    Color, ContentFit, Length, Padding, Size, Subscription, Task,
    advanced::graphics::futures::MaybeSend,
    alignment::{Horizontal, Vertical},
    animation::{Animation, Easing},
    task,
    time::Instant,
    widget::{
        self, bottom_center, button, center, column, container, image, mouse_area, operation,
        pick_list, popover, row, rule, slider, space, stack, text, text_editor, text_input,
        transition,
    },
    window,
};
use iced_video_player::{Button, Kind, MouseAction, MouseClick, Video, VideoPlayer};
use std::sync::Arc;
use std::time::Duration;
use std::{collections::BTreeMap, path::PathBuf};
use widgets::{bipolar_slider, font_selection, marquee, throbber};

pub mod comment;
pub mod playlist;
use crate::app::Message;
use crate::config::{PlayerAction, VideoFilters, VideoSettings};
use crate::theme::{self, Theme};
use crate::utils::collection_add;
use crate::utils::{
    FontState, InterpolableLength, Optional, dialog_actions, draw_subtitles, duration_string,
    empty,
    icons::{self, CANCEL, sized_button},
    modal_container, path_container, picklist_handle, scrollable, toggler, tooltip, trim_path,
    typo,
};
pub use comment::*;
use devutils::thumbnails::{Image, ThumbnailGenerator};
pub use playlist::*;
use registry::models::{
    self, Audio, Collection, CollectionId, CollectionView, CommentId, SimpleCollection, Subtitle,
    SubtitleKind, VideoId, VideoInfo,
};
use typo::*;

use crate::{Element, Widget};
const LIST_PADDING: [f32; 2] = [6.0, 14.0];
const VOLUME_STEPS: &[(f64, &str)] = &[(0.01, "1%"), (0.02, "2%"), (0.05, "5%"), (0.10, "10%")];
const SPEED_STEPS: &[(f64, &str)] = &[(0.05, "0.05"), (0.10, "0.1"), (0.25, "0.25")];
const SEEK_STEPS: &[(f64, &str)] = &[(5.0, "5 s"), (10.0, "10 s"), (15.0, "15 s"), (30.0, "30 s")];
const LONG_SEEK_STEPS: &[(f64, &str)] = &[
    (10.0, "10 s"),
    (30.0, "30 s"),
    (60.0, "60 s"),
    (300.0, "5 min"),
];

#[derive(Debug)]
enum Modal {
    CollectionAdd(collection_add::State),
    Config(Box<Config>),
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
        self.open = false
    }

    fn as_ref(&self) -> Option<&Modal> {
        self.modal.as_ref()
    }

    fn as_mut(&mut self) -> Option<&mut Modal> {
        self.modal.as_mut()
    }

    fn take(&mut self) -> Option<Modal> {
        self.open = false;
        self.modal.take()
    }

    fn view(&self) -> Option<(&Modal, bool)> {
        self.as_ref().map(|modal| (modal, self.open))
    }
}

#[derive(Debug)]
struct Config {
    tab: ConfigTab,
    subtitle_uri: Option<PathBuf>,
    selected_text: Option<Subtitle>,
    selected_audio: Option<Audio>,
    selected_video: Option<VideoInfo>,
    text_color: String,
    subtitle_font: FontState,
    subtitle_offset: f32,
    fit: ContentFit,
}

#[derive(Debug, Clone)]
enum Panel {
    Playlist,
    PlaylistClosing,
    Comments(Option<(widget::Id, text_editor::Content)>),
    CommentsClosing,
}

#[derive(Debug, Clone, Copy)]
pub enum PlaylistMessage {
    Toggle,
    ToggleShuffle(bool),
    ToggleRepeat(bool),
    ToggleAutoNext(bool),
    Save,
    PlayItem(usize),
}

#[derive(Debug, Clone)]
pub enum CommentMessage {
    New,
    NewSubmit,
    NewCancel,
    NewAction(text_editor::Action),
    Link(String),
    Action {
        id: CommentId,
        timestamp: Option<u64>,
        action: text_editor::Action,
    },
    ImageDownloaded {
        id: CommentId,
        timestamp: Option<u64>,
        url: String,
        image: Result<image::Handle, String>,
    },
    ImageShown {
        id: CommentId,
        timestamp: Option<u64>,
        url: String,
    },
    Edit {
        id: CommentId,
        timestamp: Option<u64>,
    },
    Save {
        id: CommentId,
        timestamp: Option<u64>,
    },
    Cancel {
        id: CommentId,
        timestamp: Option<u64>,
    },
    Delete {
        id: CommentId,
        timestamp: Option<u64>,
    },
}

impl comment::CommentMessage for CommentMessage {
    fn link(url: String) -> Self {
        CommentMessage::Link(url)
    }

    fn save(id: CommentId, timestamp: Option<u64>) -> Self {
        Self::Save { id, timestamp }
    }

    fn edit(id: CommentId, timestamp: Option<u64>) -> Self {
        Self::Edit { id, timestamp }
    }

    fn cancel(id: CommentId, timestamp: Option<u64>) -> Self {
        Self::Cancel { id, timestamp }
    }

    fn delete(id: CommentId, timestamp: Option<u64>) -> Self {
        Self::Delete { id, timestamp }
    }

    fn image_shown(id: CommentId, timestamp: Option<u64>, url: String) -> Self {
        Self::ImageShown { id, timestamp, url }
    }

    fn edit_action(id: CommentId, timestamp: Option<u64>, action: text_editor::Action) -> Self {
        Self::Action {
            id,
            timestamp,
            action,
        }
    }
}

variants! {
#[derive(Debug, Clone, Copy, PartialEq)]
    pub enum ConfigTab {
        General,
        Video,
        Subtitles,
        Audio,
        Info,
    }
}

#[derive(Debug, Clone)]
pub enum ConfigMessage {
    Tab(ConfigTab),
    General(GeneralConfig),
    Video(VideoConfig),
    Subtitle(SubtitleConfig),
    Audio(AudioConfig),
    Info(InfoConfig),
}

#[derive(Debug, Clone)]
pub enum InfoConfig {
    Show(PathBuf),
    Copy(String),
}

#[derive(Debug, Clone)]
pub enum AudioConfig {
    CurrentAudio(Audio),
}

#[derive(Debug, Clone)]
pub enum GeneralConfig {
    VolumeAmt(f64),
    SpeedAmt(f64),
    SeekAmt(f64),
    SeekShiftAmt(f64),
    Span(u64),
}

#[derive(Debug, Clone)]
pub enum VideoConfig {
    Gamma(f64),
    Brightness(f64),
    Contrast(f64),
    Hue(f64),
    Saturation(f64),
    CurrentVideo(VideoInfo),
    Fit(ContentFit),
}

#[derive(Debug, Clone)]
pub enum SubtitleConfig {
    SubSize(String),
    SubSizeIncr,
    SubSizeDecr,
    SubColor(String),
    SubBackground(String),
    SubBackgroundAlpha(f32),
    SubFont(iced::font::Family),
    SelectFile(PathBuf),
    Selected(Option<PathBuf>),
    ClearSelected,
    CurrentText(Subtitle),
    Offset(String),
    OffsetIncr,
    OffsetDecr,
}

#[derive(Debug, Clone, Copy)]
enum IndicatorKind {
    VolumeUp,
    VolumeDown,
    Mute,
    Unmute,
    SeekFront(f64),
    SeekBack(f64),
    Play,
    Pause,
}

impl IndicatorKind {
    fn char(&self) -> char {
        match self {
            Self::VolumeUp => icons::VOLUME,
            Self::VolumeDown => icons::VOLUME_DOWN,
            Self::Mute => icons::MUTE,
            Self::Unmute => icons::VOLUME,
            Self::SeekFront(_) => icons::CHEV_LEFT,
            Self::SeekBack(_) => icons::CHEV_RIGHT,
            Self::Play => icons::PLAY,
            Self::Pause => icons::PAUSE,
        }
    }
}

#[derive(Debug, Clone)]
struct Indicator {
    kind: IndicatorKind,
    animation: Animation<bool>,
    _handle: task::Handle,
}

impl Indicator {
    fn new(kind: IndicatorKind, now: Instant) -> (Self, Task<ManagerMessage>) {
        let duration = Duration::from_millis(1000);
        let animation = Animation::new(false)
            .easing(Easing::EaseInOut)
            .duration(duration)
            .go(true, now);

        let (task, handle) =
            Task::perform(async move { tokio::time::sleep(duration).await }, |_| {
                ManagerMessage::ClearIndicator
            })
            .abortable();

        let handle = handle.abort_on_drop();

        (
            Self {
                kind,
                animation,
                _handle: handle,
            },
            task,
        )
    }
}

#[derive(Debug)]
pub struct Player {
    video: Video,
    position: f64,
    is_dragging: bool,
    thumbnails: Vec<image::Handle>,
    item: models::Video,
    watch_time: Duration,
    last_frame: Option<Instant>,
    subtitles: Option<String>,
    file_size: u64,
    fit: ContentFit,
}

impl Player {
    fn seek_release(&mut self, pause: bool) -> Result<(), String> {
        self.is_dragging = false;
        self.last_frame.take();

        self.video
            .seek(Duration::from_secs_f64(self.position.max(0.0)), false)
            .map_err(|error| error.to_string())?;

        self.video.set_paused(pause);

        Ok(())
    }
}

#[derive(Debug)]
struct Comments {
    nulls: Vec<Comment>,
    timestamped: BTreeMap<u64, Vec<Comment>>,
}

impl Comments {
    fn new() -> Self {
        Self {
            nulls: Vec::default(),
            timestamped: BTreeMap::new(),
        }
    }

    fn _get_ref(&self, id: CommentId, timestamp: Option<u64>) -> Option<&Comment> {
        match timestamp {
            Some(timestamp) => self
                .timestamped
                .get(&timestamp)
                .and_then(|comments| comments.iter().find(|comment| comment.inner.id == id)),
            None => self.nulls.iter().find(|comment| comment.inner.id == id),
        }
    }

    fn get_mut(&mut self, id: CommentId, timestamp: Option<u64>) -> Option<&mut Comment> {
        match timestamp {
            Some(timestamp) => self
                .timestamped
                .get_mut(&timestamp)
                .and_then(|comments| comments.iter_mut().find(|comment| comment.inner.id == id)),
            None => self.nulls.iter_mut().find(|comment| comment.inner.id == id),
        }
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.nulls.iter().any(|comment| comment.is_animating(now))
            || self
                .timestamped
                .iter()
                .any(|(_, comment)| comment.iter().any(|comment| comment.is_animating(now)))
    }

    fn iter(&self) -> impl Iterator<Item = &models::Comment> {
        let nulls = self.nulls.iter();

        let timestamped = self
            .timestamped
            .values()
            .flat_map(|comments| comments.iter());

        nulls.chain(timestamped).map(|comment| &comment.inner)
    }

    fn update(&mut self, comments: Vec<Comment>) {
        let comments = comments
            .into_iter()
            .map(|comment| (comment.inner.timestamp, comment));

        for (timestamp, comment) in comments {
            match timestamp {
                Some(timestamp) => {
                    let entry = self.timestamped.entry(timestamp).or_default();

                    entry.push(comment);
                }
                None => self.nulls.push(comment),
            }
        }
    }
}

#[derive(Debug)]
enum AutoState {
    Loading,
    Idle,
    Ready {
        player: Box<Player>,
        thumbnails_handle: Option<task::Handle>,
        comments: Comments,
    },
}

enum State {
    Loading,
    Idle,
    Ready {
        player: Box<Player>,
        thumbnails_handle: Option<task::Handle>,
        comments: Comments,
        awake: Option<keepawake::KeepAwake>,
    },
}

#[derive(Debug, Clone)]
pub enum ManagerMessage {
    Video {
        is_next: bool,
        video: Arc<error::Result<Player>>,
    },
    Thumbnail {
        id: VideoId,
        thumbnails: Vec<image::Handle>,
        poster: Option<devutils::Image>,
    },
    Resize((window::Id, Size)),
    SeekRelease,
    Seek(f64),
    ChangeVolume(f64),
    CursorExit,
    CursorEnter,
    PreviousScreen,
    AddCollection,
    OpenConfig,
    ToggleSubtitles,
    ToggleMute,
    PlayPrevious,
    PlayNext,
    SetSpeed(f64),
    SeekFront(bool),
    SeekBack(bool),
    TogglePlay,
    Comment,
    ToggleFullscreen,
    EndOfStream,
    NewFrame,
    CloseView,
    CollectionAddMessage(collection_add::Message),
    NewCollection(String),
    Playlist(PlaylistMessage),
    ClosePanel,
    PanelClosed,
    Subs(Option<String>),
    Config(ConfigMessage),
    Error(String),
    CommentMessage(CommentMessage),
    ClearIndicator,
    ModalToggled(bool),
    SpeedPopover,
    None,
}

impl From<collection_add::Message> for ManagerMessage {
    fn from(value: collection_add::Message) -> Self {
        ManagerMessage::CollectionAddMessage(value)
    }
}

pub struct Manager {
    window: Option<window::Id>,
    playlist: Playlist,
    show_controls: bool,

    pub settings: VideoSettings,
    fonts: Vec<iced::font::Family>,

    indicator: Option<Indicator>,

    preferred_sub: Option<String>,

    speed_popover: bool,

    maximised: bool,
    is_fullscreen: bool,
    state: State,
    next: AutoState,

    modal: ModalState,
    panel: Option<Panel>,
}

impl Manager {
    const WIDTH: f32 = 250.0;

    pub fn boot(
        window: Option<window::Id>,
        settings: VideoSettings,
        playlist: Playlist,
        fonts: Vec<iced::font::Family>,
        preferred_sub: Option<String>,
    ) -> (Self, Task<ManagerMessage>) {
        let load_video = match playlist.current().cloned() {
            Some(item) => load_video(item, preferred_sub.clone(), |video| ManagerMessage::Video {
                is_next: false,
                video,
            }),
            None => Task::none(),
        };

        let size = window
            .map(|id| window::size(id).map(move |size| ManagerMessage::Resize((id, size))))
            .unwrap_or_default();

        let tasks = Task::batch([size, load_video]);

        (
            Self::new(window, settings, playlist, fonts, preferred_sub),
            tasks,
        )
    }

    fn new(
        window: Option<window::Id>,
        settings: VideoSettings,
        playlist: Playlist,
        fonts: Vec<iced::font::Family>,
        preferred_sub: Option<String>,
    ) -> Self {
        let state = if !playlist.is_empty() {
            State::Loading
        } else {
            State::Idle
        };

        Self {
            window,
            playlist,
            fonts,
            show_controls: true,
            indicator: None,
            settings,
            maximised: false,
            is_fullscreen: false,
            state,
            preferred_sub,
            next: AutoState::Idle,
            modal: ModalState::none(),
            panel: None,
            speed_popover: false,
        }
    }

    pub fn update(&mut self, message: ManagerMessage, now: Instant) -> Task<Message> {
        match message {
            ManagerMessage::None => Task::none(),
            ManagerMessage::Error(error) => Message::error(error, true).tasked(),
            ManagerMessage::Video { is_next, video } => {
                let player = Arc::try_unwrap(video).expect("Second player unwrap");

                let mut player = match player {
                    Ok(player) => player,
                    Err(error) => {
                        let msg = Message::anyhow(error);

                        return Task::done(msg);
                    }
                };

                let comments = Message::FetchComments(player.item.id).tasked();

                let id = player.item.id;
                let path = player.item.path.clone();
                let generate_poster = player.item.generate_poster;

                let interval = self.settings.thumbnail_interval;
                let duration = player.video.duration().as_secs_f64();
                let (width, height) = player.video.size();

                let load_thumbnails = Task::perform(
                    tokio::task::spawn_blocking(move || {
                        use rand::Rng;

                        let convert =
                            |img: Image| image::Handle::from_rgba(img.width, img.height, img.bytes);

                        let num = if duration > (interval as f64) {
                            duration as u32 / interval
                        } else {
                            10
                        };
                        let path = path.canonicalize().with_context(|| {
                            format!("Thumbnail path canonicalize on {}", path.display())
                        })?;

                        let path_ref = path.as_path();
                        let path = url::Url::from_file_path(path_ref).map_err(|_| {
                            anyhow!(
                                "Thumbnail Url from path {} on video {id}",
                                path_ref.display()
                            )
                        })?;
                        let generator = ThumbnailGenerator::new(path, width, height, 8)
                            .with_context(|| format!("New ThumbnailGenerator for {id}"))?;

                        let range = 1..=num;
                        let mut rng = rand::thread_rng();
                        let rng = {
                            let left = num / 4;
                            let right = (num * 3) / 4;

                            rng.gen_range(left..=right).max(*range.start())
                        };

                        let mut poster = None;
                        let mut imgs = vec![];

                        for idx in range {
                            let position = duration * (idx as f64 / num as f64);

                            if generate_poster && idx == rng {
                                let Some((img, pst)) =
                                    generator.generate_with_poster(position).with_ctx_log(|| {
                                        format!("Thumbnail generation with poster at {position}")
                                    })
                                else {
                                    continue;
                                };

                                imgs.push(convert(img));
                                poster = Some(pst);
                            } else {
                                let Some(img) = generator
                                    .generate(position)
                                    .with_ctx_log(|| format!("Thumbnail generation at {position}"))
                                else {
                                    continue;
                                };

                                imgs.push(convert(img));
                            }
                        }

                        drop(generator);

                        Ok::<_, Error>((id, imgs, poster))

                        // temp.log_ctx("Thumbnail generation error")
                    }),
                    move |res| {
                        let res = res
                            .with_context(|| format!("Thumbnail generation join error on {id}"))
                            .flatten()
                            .log_err();
                        match res {
                            Some((id, thumbnails, poster)) => ManagerMessage::Thumbnail {
                                id,
                                thumbnails,
                                poster,
                            },
                            None => ManagerMessage::None,
                        }
                    },
                );

                let (load_thumbnails, handle) = load_thumbnails.map(Message::Player).abortable();
                let handle = handle.abort_on_drop();

                let last_watched = if !is_next || matches!(&self.state, State::Idle) {
                    let task = Task::done(Message::LastWatched(player.item.id));
                    apply_settings(&self.settings, &mut player);

                    let awake =
                        keep_awake().with_ctx_log(|| format!("New KeepAwake on video {id}"));

                    self.state = State::Ready {
                        awake,
                        player: Box::new(player),
                        comments: Comments::new(),
                        thumbnails_handle: Some(handle),
                    };

                    task
                } else {
                    apply_settings(&self.settings, &mut player);
                    player.video.set_paused(true);
                    self.next = AutoState::Ready {
                        player: Box::new(player),
                        comments: Comments::new(),
                        thumbnails_handle: Some(handle),
                    };
                    Task::none()
                };

                Task::batch([load_thumbnails, last_watched, comments])
            }
            ManagerMessage::Thumbnail {
                id,
                thumbnails: generated,
                poster,
            } => {
                let current = self
                    .player()
                    .map(|player| player.item.id == id)
                    .unwrap_or_default();

                if current {
                    if let State::Ready {
                        player,
                        thumbnails_handle,
                        comments: _comments,
                        awake: _awake,
                    } = &mut self.state
                        && player.item.id == id
                    {
                        thumbnails_handle.take();
                        player.thumbnails = generated;
                    }
                } else if let AutoState::Ready {
                    player,
                    thumbnails_handle,
                    comments: _comments,
                } = &mut self.next
                    && player.item.id == id
                {
                    thumbnails_handle.take();
                    player.thumbnails = generated;
                }

                let Some(img) = poster else {
                    return Task::none();
                };

                Task::done(Message::GeneratedPoster { id, img })
            }
            ManagerMessage::Resize((id, size)) => {
                if Some(id) == self.window {
                    let maximised = Size::new(1000., 1000.);
                    self.maximised =
                        size.width >= maximised.width && size.height >= maximised.height;
                    self.show_controls = !self.maximised;
                }
                Task::none()
            }
            ManagerMessage::EndOfStream => {
                if self.settings.auto_next && self.playlist.has_next() {
                    self.play_next()
                } else {
                    if let State::Ready { awake, .. } = &mut self.state {
                        awake.take();
                    }

                    self.stats()
                }
            }
            ManagerMessage::NewFrame => {
                if let State::Ready { player, .. } = &mut self.state
                    && !player.is_dragging
                {
                    player.position = player.video.position().as_secs_f64();
                    player.watch_time += player
                        .last_frame
                        .map(|last| last.elapsed())
                        .unwrap_or_default();
                    player.last_frame = Some(Instant::now());

                    if (player.position) / (player.video.duration().as_secs_f64()) >= 0.9
                        && self.playlist.has_next()
                        && !self.playlist.shuffle
                        && matches!(&self.next, AutoState::Idle)
                        && self.settings.auto_next
                    {
                        self.next = AutoState::Loading;
                        let next = self
                            .playlist
                            .next_peek()
                            .cloned()
                            .map(|item| {
                                load_video(item, self.preferred_sub.clone(), |video| {
                                    ManagerMessage::Video {
                                        is_next: true,
                                        video,
                                    }
                                })
                            })
                            .unwrap_or_default();

                        return next.map(Message::Player);
                    }
                }
                Task::none()
            }
            ManagerMessage::SeekRelease => {
                let Some(player) = self.player_mut() else {
                    return Task::none();
                };

                if let Err(msg) = player.seek_release(false) {
                    return Task::done(Message::error(msg, true));
                }

                Task::none()
            }
            ManagerMessage::Seek(pos) => {
                if let Some(Player {
                    video,
                    position,
                    is_dragging,
                    last_frame,
                    ..
                }) = self.player_mut()
                {
                    last_frame.take();
                    *position = pos.max(0.0);
                    *is_dragging = true;
                    if !video.paused() {
                        video.set_paused(true);
                    }
                }

                Task::none()
            }
            ManagerMessage::TogglePlay => self.play_toggle(Some(now)),
            ManagerMessage::ChangeVolume(volume) => {
                let volume = volume.clamp(0.0, 1.0);
                self.settings.volume = volume;

                if let Some(Player { video, .. }) = self.player_mut() {
                    video.set_volume(volume);
                }

                Task::none()
            }
            ManagerMessage::ToggleMute => self.mute_toggle(now),
            ManagerMessage::SeekBack(shift) => self.seek_back(shift, now),
            ManagerMessage::SeekFront(shift) => self.seek_front(shift, now),
            ManagerMessage::CursorExit => {
                if self.is_fullscreen || self.maximised {
                    self.show_controls = false;
                }
                Task::none()
            }
            ManagerMessage::CursorEnter => {
                self.show_controls = true;
                Task::none()
            }
            ManagerMessage::ModalToggled(opened) => {
                if opened {
                    Task::none()
                } else {
                    self.close_modal_forced()
                }
            }
            ManagerMessage::NewCollection(name) => {
                let (new, query) = Collection::new(
                    name,
                    None,
                    CollectionView::Shown,
                    Some(icons::Icon::default().to_u32()),
                    None,
                );

                let simple = SimpleCollection::from_collection(&new);

                if let Some(Modal::CollectionAdd(state)) = self.modal.as_mut() {
                    state.push(simple);
                }

                Task::done(Message::Query(query))
            }
            ManagerMessage::ToggleFullscreen => self.fullscreen_toggle(),
            ManagerMessage::PreviousScreen => self.previous_screen(),
            ManagerMessage::ToggleSubtitles => self.subtitles_toggle(),
            ManagerMessage::PlayNext => self.play_next(),
            ManagerMessage::PlayPrevious => self.play_previous(),
            ManagerMessage::AddCollection => self.collection_add(),
            ManagerMessage::OpenConfig => self.video_config(),
            ManagerMessage::Comment => self.video_comment(),
            ManagerMessage::SetSpeed(speed) => self.set_speed(speed),
            ManagerMessage::CloseView => self.close_modal(),
            ManagerMessage::CollectionAddMessage(msg) => {
                let Some(Modal::CollectionAdd(state)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match state.update(msg) {
                    Some(msg) => {
                        if let State::Ready {
                            player,
                            awake,
                            comments: _comments,
                            thumbnails_handle: _handle,
                        } = &mut self.state
                        {
                            if awake.is_none() {
                                *awake =
                                    keep_awake().ctx_log("New KeepAwake after collection save");
                            }

                            player.video.set_paused(true);
                        }

                        Task::batch([Task::done(msg), self.close_modal()])
                    }
                    None => {
                        //
                        Task::none()
                    }
                }
            }
            ManagerMessage::Playlist(psg) => match psg {
                PlaylistMessage::Toggle => self.toggle_playlist(),
                PlaylistMessage::ToggleAutoNext(play) => {
                    self.settings.auto_next = play;
                    Task::none()
                }
                PlaylistMessage::ToggleShuffle(shuffle) => {
                    self.playlist.shuffle(shuffle);
                    self.next = AutoState::Idle;
                    Task::none()
                }
                PlaylistMessage::ToggleRepeat(repeat) => {
                    self.playlist.repeat(repeat);
                    Task::none()
                }
                PlaylistMessage::PlayItem(item) => {
                    if !self.playlist.set_current(item) {
                        return Task::none();
                    };

                    match self.playlist.current().cloned() {
                        Some(item) => {
                            let stats = self.stats();

                            let load = load_video(item, self.preferred_sub.clone(), |video| {
                                ManagerMessage::Video {
                                    is_next: false,
                                    video,
                                }
                            })
                            .map(Message::Player);

                            Task::batch([stats, load])
                        }
                        None => Task::none(),
                    }
                }
                PlaylistMessage::Save => {
                    if self.playlist.is_empty() {
                        Task::none()
                    } else {
                        Message::PlaylistSave(self.playlist.clone()).tasked()
                    }
                }
            },
            ManagerMessage::ClosePanel => self.close_panel(),
            ManagerMessage::PanelClosed => {
                self.panel.take();
                Task::none()
            }
            ManagerMessage::Subs(subs) => {
                let Some(Player { subtitles, .. }) = self.player_mut() else {
                    return Task::none();
                };

                *subtitles = subs.map(|subs| html_escape::decode_html_entities(&subs).into_owned());

                Task::none()
            }
            ManagerMessage::Config(csg) => {
                let Some(Modal::Config(config)) = self.modal.as_mut() else {
                    return Task::none();
                };

                match csg {
                    ConfigMessage::Tab(new) => {
                        config.tab = new;
                        Task::none()
                    }
                    ConfigMessage::General(gsg) => match gsg {
                        GeneralConfig::VolumeAmt(amt) => {
                            self.settings.volume_change_amt = amt.min(1.0);

                            Task::none()
                        }
                        GeneralConfig::SpeedAmt(amt) => {
                            self.settings.speed_change_amt = amt;

                            Task::none()
                        }
                        GeneralConfig::SeekAmt(amt) => {
                            self.settings.seek_change_amt = amt;

                            Task::none()
                        }
                        GeneralConfig::SeekShiftAmt(amt) => {
                            self.settings.seek_shift_change_amt = amt;

                            Task::none()
                        }
                        GeneralConfig::Span(span) => {
                            self.settings.comment_span = span;

                            Task::none()
                        }
                    },
                    ConfigMessage::Video(vsg) => match vsg {
                        VideoConfig::Gamma(gamma) => {
                            self.settings.filters.gamma = gamma;

                            Task::none()
                        }
                        VideoConfig::Brightness(brightness) => {
                            self.settings.filters.brightness = brightness;

                            Task::none()
                        }
                        VideoConfig::Contrast(contrast) => {
                            self.settings.filters.contrast = contrast;

                            Task::none()
                        }
                        VideoConfig::Hue(hue) => {
                            self.settings.filters.hue = hue;

                            Task::none()
                        }
                        VideoConfig::Saturation(saturation) => {
                            self.settings.filters.saturation = saturation;

                            Task::none()
                        }
                        VideoConfig::CurrentVideo(video) => {
                            config.selected_video = Some(video);

                            Task::none()
                        }
                        VideoConfig::Fit(fit) => {
                            config.fit = fit;
                            Task::none()
                        }
                    },
                    ConfigMessage::Subtitle(ssg) => match ssg {
                        SubtitleConfig::SelectFile(path) => Task::perform(
                            rfd::AsyncFileDialog::new()
                                .add_filter("subtitle", devutils::scan::SUB_EXT)
                                .set_directory(path.parent().unwrap_or(path.as_path()))
                                .pick_file(),
                            |handle| {
                                ManagerMessage::Config(ConfigMessage::Subtitle(
                                    SubtitleConfig::Selected(
                                        handle.map(|handle| handle.path().to_path_buf()),
                                    ),
                                ))
                            },
                        )
                        .map(Message::Player),
                        SubtitleConfig::Selected(selected) => {
                            config.subtitle_uri = selected;
                            config.selected_text.take();
                            config.subtitle_offset = 0.0;
                            Task::none()
                        }
                        SubtitleConfig::ClearSelected => {
                            config.subtitle_uri.take();

                            config.selected_text = match &mut self.state {
                                State::Ready { player, .. } => player
                                    .item
                                    .subtitle_id
                                    .and_then(|id| {
                                        player.item.subtitles.iter().find(|sub| sub.id == id)
                                    })
                                    .cloned(),
                                _ => None,
                            };

                            config.subtitle_offset = config
                                .selected_text
                                .as_ref()
                                .map(|sub| sub.offset)
                                .unwrap_or_default();

                            Task::none()
                        }
                        SubtitleConfig::CurrentText(text) => {
                            config.subtitle_offset = text.offset;
                            config.selected_text = Some(text);
                            config.subtitle_uri.take();
                            Task::none()
                        }
                        SubtitleConfig::SubSize(size) => {
                            let size = size.trim();
                            if size.is_empty() {
                                self.settings.subtitles.size = 5;
                                return Task::none();
                            }

                            let Ok(size) = size.parse::<u32>() else {
                                let msg = Message::error(format!("Invalid input: {size}"), true);
                                return Task::done(msg);
                            };

                            self.settings.subtitles.size = size.max(5);

                            Task::none()
                        }
                        SubtitleConfig::SubSizeIncr => {
                            self.settings.subtitles.size =
                                (self.settings.subtitles.size + 1).min(60);
                            Task::none()
                        }
                        SubtitleConfig::SubSizeDecr => {
                            self.settings.subtitles.size =
                                (self.settings.subtitles.size - 1).max(5);
                            Task::none()
                        }
                        SubtitleConfig::SubColor(color) => {
                            if let Ok(color) = color.parse::<Color>() {
                                self.settings.subtitles.color = color;
                            }

                            config.text_color = color;

                            Task::none()
                        }
                        SubtitleConfig::SubBackground(color) => {
                            if let Ok(color) = color.parse::<Color>() {
                                self.settings.subtitles.background_color = iced::Color {
                                    a: self.settings.subtitles.background_color.a,
                                    ..color
                                };
                            }

                            Task::none()
                        }
                        SubtitleConfig::SubBackgroundAlpha(alpha) => {
                            self.settings.subtitles.background_color = iced::Color {
                                a: alpha,
                                ..self.settings.subtitles.background_color
                            };

                            Task::none()
                        }
                        SubtitleConfig::SubFont(family) => {
                            self.settings.subtitles.font = family.to_string();
                            config.subtitle_font.selected = Some(family);

                            Task::none()
                        }
                        SubtitleConfig::OffsetIncr => {
                            config.subtitle_offset += 0.25;

                            Task::none()
                        }
                        SubtitleConfig::OffsetDecr => {
                            config.subtitle_offset -= 0.25;

                            Task::none()
                        }
                        SubtitleConfig::Offset(input) => {
                            if input.is_empty() {
                                config.subtitle_offset = 0.0;
                                return Task::none();
                            }

                            let Ok(input) = input.trim().parse::<f32>() else {
                                return Message::error("Invalid input", true).tasked();
                            };

                            config.subtitle_offset = input;

                            Task::none()
                        }
                    },
                    ConfigMessage::Audio(asg) => match asg {
                        AudioConfig::CurrentAudio(audio) => {
                            config.selected_audio = Some(audio);
                            Task::none()
                        }
                    },
                    ConfigMessage::Info(isg) => match isg {
                        InfoConfig::Show(path) => {
                            match open::that(path.parent().unwrap_or(path.as_path())) {
                                Ok(_) => Task::none(),
                                Err(error) => Task::done(Message::error(error, true)),
                            }
                        }
                        InfoConfig::Copy(path) => {
                            use iced::clipboard;
                            clipboard::write(clipboard::Content::Text(path)).map(|res| match res {
                                Ok(_) => Message::success("Path copied!"),
                                Err(error) => Message::error(format!("{error:?}"), true),
                            })
                        }
                    },
                }
            }
            ManagerMessage::CommentMessage(csg) => {
                let State::Ready {
                    player,
                    comments,
                    awake: _awake,
                    thumbnails_handle: _handle,
                } = &mut self.state
                else {
                    return Task::none();
                };

                let Some(Panel::Comments(new)) = self.panel.as_mut() else {
                    return Task::none();
                };

                match csg {
                    CommentMessage::New => {
                        let id = widget::Id::unique();

                        *new = Some((id.clone(), text_editor::Content::default()));
                        operation::focus(id)
                    }
                    CommentMessage::NewCancel => {
                        new.take();

                        self.play(None)
                    }
                    CommentMessage::NewSubmit => {
                        let Some((editor, comment)) = new.take() else {
                            return Task::none();
                        };

                        let comment = Comment::new(
                            comment.text(),
                            player.item.id,
                            player.position as _,
                            editor,
                        );

                        match comment.inner.timestamp {
                            Some(timestamp) => {
                                let batch = comments.timestamped.entry(timestamp).or_default();
                                batch.push(comment);
                            }
                            None => comments.nulls.push(comment),
                        }

                        self.play(None)
                    }
                    CommentMessage::NewAction(action) => {
                        if let Some((_, content)) = new {
                            content.perform(action);
                        }

                        self.pause(None)
                    }
                    CommentMessage::Link(url) => {
                        match url::Url::parse(&url) {
                            Ok(url) if url.scheme() == "video" => {
                                let url = match url.path().strip_prefix("/") {
                                    Some(url) => url,
                                    None => url.path(),
                                };

                                let position = match url.parse::<u64>() {
                                    Ok(position) => position,
                                    Err(error) => {
                                        let msg = Message::error(error, true);
                                        return msg.tasked();
                                    }
                                };

                                player.position = position as f64;
                                if let Err(msg) = player.seek_release(false) {
                                    return Task::done(Message::error(msg, true));
                                }
                            }
                            Ok(url) => {
                                if let Err(error) = open::that(url.as_str()) {
                                    return Message::error(error, true).tasked();
                                }
                            }
                            Err(error) => {
                                return Message::error(error, true).tasked();
                            }
                        }

                        Task::none()
                    }
                    CommentMessage::Edit { id, timestamp } => {
                        let comment = match timestamp {
                            Some(timestamp) => {
                                match comments.timestamped.get_mut(&timestamp).and_then(
                                    |comments| {
                                        comments.iter_mut().find(|comment| comment.inner.id == id)
                                    },
                                ) {
                                    Some(comment) => comment,
                                    None => return Task::none(),
                                }
                            }
                            None => {
                                match comments
                                    .nulls
                                    .iter_mut()
                                    .find(|comment| comment.inner.id == id)
                                {
                                    Some(comment) => comment,
                                    None => return Task::none(),
                                }
                            }
                        };

                        comment.edit()
                    }
                    CommentMessage::Save { id, timestamp } => {
                        let mut saved = match timestamp {
                            Some(timestamp) => {
                                let Some(batch) = comments.timestamped.get_mut(&timestamp) else {
                                    return Task::none();
                                };

                                let Some((idx, _)) = batch
                                    .iter()
                                    .enumerate()
                                    .find(|(_, comment)| comment.inner.id == id)
                                else {
                                    return Task::none();
                                };

                                batch.remove(idx)
                            }
                            None => {
                                let Some((idx, _)) = comments
                                    .nulls
                                    .iter()
                                    .enumerate()
                                    .find(|(_, comment)| comment.inner.id == id)
                                else {
                                    return Task::none();
                                };

                                comments.nulls.remove(idx)
                            }
                        };

                        let timestamp = saved.save(player.position as u64);

                        match timestamp {
                            Some(timestamp) => {
                                let batch = comments.timestamped.entry(timestamp).or_default();
                                batch.push(saved);
                            }
                            None => {
                                comments.nulls.push(saved);
                            }
                        }

                        self.play(None)
                    }
                    CommentMessage::Action {
                        id,
                        timestamp,
                        action,
                    } => {
                        if let Some(comment) = comments.get_mut(id, timestamp) {
                            comment.perform_action(action);
                        };

                        self.pause(None)
                    }
                    CommentMessage::Cancel { id, timestamp } => {
                        if let Some(comment) = comments.get_mut(id, timestamp) {
                            comment.cancel();
                        }

                        self.play(None)
                    }
                    CommentMessage::Delete { id, timestamp } => {
                        if let Some(comment) = comments.get_mut(id, timestamp) {
                            comment.inner.removed = true;
                        };

                        Task::none()
                    }
                    CommentMessage::ImageShown { id, timestamp, url } => {
                        let Some(comment) = comments.get_mut(id, timestamp) else {
                            return Task::none();
                        };

                        if comment.images.contains_key(&url) {
                            return Task::none();
                        }

                        let _ = comment.images.insert(url.clone(), comment::Image::Loading);

                        Task::perform(comment::download_image(url.clone()), move |res| {
                            Message::Player(ManagerMessage::CommentMessage(
                                CommentMessage::ImageDownloaded {
                                    id,
                                    timestamp,
                                    url,
                                    image: res,
                                },
                            ))
                        })
                    }
                    CommentMessage::ImageDownloaded {
                        id,
                        timestamp,
                        url,
                        image,
                    } => {
                        let Some(images) = comments
                            .get_mut(id, timestamp)
                            .map(|comment| &mut comment.images)
                        else {
                            return Task::none();
                        };

                        let _ = images.insert(
                            url,
                            image
                                .map(|handle| comment::Image::Ready {
                                    handle,
                                    fade_in: Animation::new(false)
                                        .duration(Duration::from_millis(750))
                                        .easing(Easing::EaseInOut)
                                        .go(true, now),
                                })
                                .unwrap_or_else(comment::Image::Errored),
                        );

                        Task::none()
                    }
                }
            }
            ManagerMessage::ClearIndicator => {
                self.indicator.take();
                Task::none()
            }
            ManagerMessage::SpeedPopover => {
                self.speed_popover = !self.speed_popover;
                Task::none()
            }
        }
    }

    pub fn subscription(&self) -> Subscription<ManagerMessage> {
        window::resize_events().map(ManagerMessage::Resize)
    }

    fn top(&self) -> impl Widget<ManagerMessage> {
        let title = match &self.state {
            State::Ready { player, .. } => {
                let title = sized_medium(&player.item.name, H4)
                    .align_x(iced::alignment::Horizontal::Center);

                title.boxed()
            }
            State::Loading | State::Idle => empty(),
        };

        let title = container(title)
            .style(theme::container::text)
            .center_x(Length::FillPortion(12))
            .center_y(36);

        let icon_size = if self.is_fullscreen { H4 } else { H5 };

        let options = column!(
            row!(
                sized_button(icons::ELLIPSIS_VER, icon_size)
                    .on_press_maybe(self.is_ready(ManagerMessage::OpenConfig))
                    .style(theme::button::text_slate)
            )
            .spacing(6.0)
            .align_y(Vertical::Center)
        )
        .align_x(Horizontal::Right)
        .width(Self::WIDTH);

        let back = container(tooltip(
            sized_button(icons::BACK, icon_size)
                .on_press(ManagerMessage::PreviousScreen)
                .style(theme::button::text_slate),
            "Exit Player",
        ))
        .align_x(Horizontal::Left)
        .align_y(Vertical::Center)
        .width(Self::WIDTH);

        let content = row!(back, title, options)
            .spacing(5.0)
            .width(Length::Fill)
            .align_y(Vertical::Center);

        let content = container(content)
            .padding(Padding::ZERO.vertical(8))
            .style(|_| {
                use iced::gradient::Linear;

                let gradient = Linear::new(0.0)
                    .add_stop(0.0, Color::TRANSPARENT)
                    .add_stop(0.2, Color::BLACK.scale_alpha(0.25))
                    .add_stop(0.6, Color::BLACK.scale_alpha(0.45))
                    .add_stop(1.0, Color::BLACK.scale_alpha(0.65));

                container::Style {
                    background: Some(gradient.into()),
                    ..Default::default()
                }
            });

        let content = if self.show_controls || self.is_eos() {
            content.boxed()
        } else {
            space::horizontal().height(35).boxed()
        };

        let content = mouse_area(content)
            .on_exit(ManagerMessage::CursorExit)
            .on_enter(ManagerMessage::CursorEnter);

        content
    }

    fn timeline(&self) -> Element<'_, ManagerMessage> {
        match self.player() {
            Some(Player {
                video,
                position,
                thumbnails,
                ..
            }) => {
                let text_width = 72;
                let duration = video.duration();
                let spent = duration_string(*position as u64);
                let spent = container(medium(spent))
                    .style(theme::container::text)
                    .width(text_width);

                let remaining = duration.as_secs().saturating_sub(*position as u64);
                let remaining = duration_string(remaining);
                let remaining = container(medium(remaining))
                    .style(theme::container::text)
                    .width(text_width);

                let slider = widgets::slider::VideoSlider::new(
                    0.0..=duration.as_secs_f64(),
                    *position,
                    ManagerMessage::Seek,
                    thumbnails,
                    mono_font(),
                    duration,
                )
                .step(0.1)
                .on_release(ManagerMessage::SeekRelease);

                row!(spent, slider, remaining)
                    .spacing(16.0)
                    .align_y(Vertical::Center)
                    .width(Length::Fill)
                    .boxed()
            }
            _ => space::horizontal().boxed(),
        }
    }

    fn is_ready(&self, message: ManagerMessage) -> Option<ManagerMessage> {
        matches!(&self.state, State::Ready { .. }).then_some(message)
    }

    fn media_controls(&self, size: Size) -> impl Widget<ManagerMessage> {
        let icon_size = if self.is_fullscreen { H3 } else { H4 };

        let volume = {
            let volume = slider(
                0.0..=1.0,
                if self.settings.muted {
                    0.0
                } else {
                    self.settings.volume
                },
                ManagerMessage::ChangeVolume,
            )
            .style(theme::slider::primary_2)
            .step(0.05)
            .shift_step(0.1)
            .width(125.0);

            let volume_text = format!("{:.0}", self.settings.volume * 100.0);

            tooltip(volume, volume_text)
        };

        let speed = {
            let curr_speed = self.settings.speed;

            let current = button(
                mono_bold(format!("{:.2}✕", self.settings.speed)).size(icon_size / (typo::RATIO)),
            )
            .padding(0)
            .on_press(ManagerMessage::SpeedPopover)
            .style(theme::button::text_slate);

            let speed = popover(
                current,
                self.speed_popover.then(|| {
                    let overlay = |speed: f64| {
                        let style = if curr_speed == speed {
                            theme::button::text_primary
                        } else {
                            theme::button::text
                        };

                        button(mono_bold(format!("{speed:.2}✕")))
                            .padding(0)
                            .on_press(ManagerMessage::SetSpeed(speed))
                            .style(style)
                            .boxed()
                    };

                    let opts = [0.5, 0.75, 1., 1.25, 1.5, 1.75, 2.]
                        .into_iter()
                        .map(overlay);

                    let opts = column(opts).spacing(4).align_x(Horizontal::Right);

                    container(opts).padding([5, 8]).style(|theme| {
                        let default = theme::container::bb(theme);
                        let background = default.background.map(|bg| bg.scale_alpha(0.9));

                        container::Style {
                            background,
                            ..default
                        }
                    })
                }),
            )
            .on_close(ManagerMessage::SpeedPopover)
            .position(popover::Position::Top);

            tooltip(speed, "Playback speed")
        };

        let subtitles = {
            if self.settings.show_subtitles {
                tooltip(
                    sized_button(icons::SUBTITLES_OFF, icon_size)
                        .on_press(ManagerMessage::ToggleSubtitles)
                        .style(theme::button::text_slate),
                    "Subtitles off",
                )
            } else {
                tooltip(
                    sized_button(icons::SUBTITLES_ON, icon_size)
                        .on_press(ManagerMessage::ToggleSubtitles)
                        .style(theme::button::text_slate),
                    "Subtitles on",
                )
            }
        };

        let mute = {
            if self.settings.muted {
                tooltip(
                    sized_button(icons::MUTE, icon_size)
                        .on_press(ManagerMessage::ToggleMute)
                        .style(theme::button::text_slate),
                    "Unmute",
                )
            } else {
                tooltip(
                    sized_button(icons::VOLUME, icon_size)
                        .on_press(ManagerMessage::ToggleMute)
                        .style(theme::button::text_slate),
                    "Mute",
                )
            }
        };

        let left = row!(subtitles, speed, mute, volume)
            .spacing(4.0)
            .align_y(Vertical::Center)
            .width(Self::WIDTH);

        let middle = {
            let size = if self.is_fullscreen {
                H2 * typo::RATIO
            } else {
                H2
            };

            let play = match &self.state {
                State::Idle => sized_button(icons::PLAY, size)
                    .style(theme::button::text_slate)
                    .boxed(),
                State::Loading => container(throbber::circular().bar_height(3.0))
                    .style(theme::container::text)
                    .width(size)
                    .height(size)
                    .boxed(),
                State::Ready { player, .. } => {
                    let (icon, message) = if player.video.eos() {
                        (icons::REPLAY, ManagerMessage::TogglePlay)
                    } else if player.video.paused() {
                        (icons::PLAY, ManagerMessage::TogglePlay)
                    } else {
                        (icons::PAUSE, ManagerMessage::TogglePlay)
                    };

                    sized_button(icon, size)
                        .on_press(message)
                        .style(theme::button::text_slate)
                        .boxed()
                }
            };

            let previous = match self.playlist.previous_peek() {
                Some(previous) => tooltip(
                    sized_button(icons::PREVIOUS_VIDEO, size)
                        .style(theme::button::text_slate)
                        .on_press(ManagerMessage::PlayPrevious),
                    &previous.name,
                )
                .boxed(),
                None => sized_button(icons::PREVIOUS_VIDEO, size)
                    .style(theme::button::text_slate)
                    .boxed(),
            };

            let next = match self.playlist.next_peek() {
                Some(next) => tooltip(
                    sized_button(icons::NEXT_VIDEO, size)
                        .style(theme::button::text_slate)
                        .on_press(ManagerMessage::PlayNext),
                    &next.name,
                )
                .boxed(),
                None => sized_button(icons::NEXT_VIDEO, size)
                    .style(theme::button::text_slate)
                    .boxed(),
            };

            let seek_amt = self.settings.seek_change_amt.trunc() as i16;
            let sb = tooltip(
                sized_button(icons::SEEK_BACK, size)
                    .style(theme::button::text_slate)
                    .on_press_maybe(self.is_ready(ManagerMessage::SeekBack(false))),
                format!(
                    "Backward {} sec{}",
                    seek_amt,
                    if seek_amt.abs() > 1 { "s" } else { "" }
                ),
            );

            let sf = tooltip(
                sized_button(icons::SEEK_FRONT, size)
                    .style(theme::button::text_slate)
                    .on_press_maybe(self.is_ready(ManagerMessage::SeekFront(false))),
                format!(
                    "Forward {} sec{}",
                    seek_amt,
                    if seek_amt.abs() > 1 { "s" } else { "" }
                ),
            );

            row!(previous, sb, play, sf, next,)
                .spacing(2.0)
                .align_y(Vertical::Center)
        };

        let full = if self.is_fullscreen {
            tooltip(
                sized_button(icons::MINIMIZE, icon_size)
                    .style(theme::button::text_slate)
                    .on_press(ManagerMessage::ToggleFullscreen),
                "Exit Fullscreen",
            )
        } else {
            tooltip(
                sized_button(icons::MAXIMIZE, icon_size)
                    .style(theme::button::text_slate)
                    .on_press(ManagerMessage::ToggleFullscreen),
                "Enter Fullscreen",
            )
        };

        let right = column!(
            row!(
                tooltip(
                    sized_button(icons::ADD_COLLECTION, icon_size * typo::RATIO)
                        .style(theme::button::text_slate)
                        .on_press_maybe(self.is_ready(ManagerMessage::AddCollection)),
                    "Add to collection",
                ),
                tooltip(
                    sized_button(icons::COMMENT, icon_size)
                        .style(theme::button::text_slate)
                        .on_press_maybe(self.is_ready(ManagerMessage::Comment)),
                    "Comments",
                ),
                tooltip(
                    sized_button(icons::PLAYLIST, icon_size)
                        .style(theme::button::text_slate)
                        .on_press_maybe(
                            self.is_ready(ManagerMessage::Playlist(PlaylistMessage::Toggle))
                        ),
                    "Playlist",
                ),
                full
            )
            .spacing(2.0)
            .align_y(Vertical::Center)
        )
        .align_x(Horizontal::Right)
        .width(Self::WIDTH);

        let content = row!(
            left,
            space::horizontal(),
            middle,
            space::horizontal(),
            right
        )
        .width(Length::Fill)
        .align_y(Vertical::Center);

        let content = column!(self.timeline(), content)
            .align_x(Horizontal::Center)
            .spacing(8)
            .width(Length::Fill);

        let content = container(content)
            .padding(Padding::ZERO.vertical(32))
            .style(|_| {
                use iced::gradient::Linear;

                let gradient = Linear::new(0.0)
                    .add_stop(0.0, Color::BLACK.scale_alpha(0.85))
                    .add_stop(0.4, Color::BLACK.scale_alpha(0.65))
                    .add_stop(0.6, Color::BLACK.scale_alpha(0.45))
                    .add_stop(0.8, Color::BLACK.scale_alpha(0.25))
                    .add_stop(1.0, Color::TRANSPARENT);

                container::Style {
                    background: Some(gradient.into()),
                    ..Default::default()
                }
            });

        let content = if self.show_controls || self.is_eos() || self.speed_popover {
            content.boxed()
        } else {
            space::horizontal().height(75).boxed()
        };

        let content = mouse_area(content)
            .on_exit(ManagerMessage::CursorExit)
            .on_enter(ManagerMessage::CursorEnter);

        let content = column!(self.subtitle_draw(size), content).align_x(Horizontal::Center);

        content
    }

    fn video_elem(&self) -> Element<'_, ManagerMessage> {
        match &self.state {
            State::Ready { player, .. } => {
                let fit = match self.modal.as_ref() {
                    Some(Modal::Config(config)) => Some(config.fit),
                    _ => None,
                }
                .unwrap_or(player.fit);

                let video = container(
                    VideoPlayer::new(&player.video)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .on_click(handle_clicks)
                        .on_error(|error| ManagerMessage::Error(error.to_string()))
                        .content_fit(fit)
                        .on_end_of_stream(ManagerMessage::EndOfStream)
                        .on_new_frame(ManagerMessage::NewFrame)
                        .on_subtitle_text(ManagerMessage::Subs),
                )
                .align_x(iced::Alignment::Center)
                .align_y(iced::Alignment::Center)
                .width(iced::Length::Fill)
                .height(iced::Length::Fill);

                video.boxed()
            }
            State::Loading => center(throbber::circular().radius(60.0).bar_height(5.0)).boxed(),
            State::Idle => center("No video loaded").boxed(),
        }
    }

    fn subtitle_draw(&self, size: Size) -> Element<'_, ManagerMessage> {
        const REFERENCE_HEIGHT: f32 = 720.0;

        let Some(Player {
            item,
            subtitles: Some(subtitles),
            ..
        }) = self.player()
        else {
            return empty();
        };

        if !self.settings.show_subtitles || item.subtitle_id.is_none() {
            return empty();
        }

        let scale = (size.height / REFERENCE_HEIGHT).clamp(0.6, 3.0);

        let subtitles = draw_subtitles(subtitles, &self.settings.subtitles, scale);

        let content = row!(space::horizontal(), subtitles, space::horizontal())
            .width(Length::Fill)
            .align_y(Vertical::Center);

        let content = column!(content, space::vertical().height(8));

        content.boxed()
    }

    pub fn indicator(&self, now: Instant) -> Element<'_, ManagerMessage> {
        let Some(indicator) = &self.indicator else {
            return empty();
        };

        let alpha = indicator.animation.interpolate(1.0, 0.0, now);

        let color = move |theme: &Theme| {
            let default = theme::text::primary(theme);

            text::Style {
                color: default
                    .color
                    .map(|color| iced::Color::from_rgba(color.r, color.g, color.b, alpha)),
                selection: None,
            }
        };

        let size = H1 * typo::RATIO;

        let padding = if matches!(indicator.kind, IndicatorKind::Pause | IndicatorKind::Play) {
            Padding::new(24.0).horizontal(32.0)
        } else {
            Padding::new(24.0)
        };

        let icon = icons::icon(indicator.kind.char()).size(size).style(color);

        match indicator.kind {
            IndicatorKind::SeekBack(amt) => {
                let amt = sized_medium(amt, H6).style(color);

                row!(icon, amt, space::horizontal())
                    .padding(padding)
                    .align_y(Vertical::Center)
                    .boxed()
            }
            IndicatorKind::SeekFront(amt) => {
                let amt = sized_medium(format!("+{amt}"), H6).style(color);

                row!(space::horizontal(), amt, icon)
                    .padding(padding)
                    .align_y(Vertical::Center)
                    .boxed()
            }
            _ => {
                let content = container(icon).padding(padding).style(move |theme| {
                    let default = theme::container::dark(theme);

                    let border = default.border.rounded(100.0);

                    container::Style {
                        border,
                        background: default
                            .background
                            .map(|background| background.scale_alpha(alpha)),
                        ..default
                    }
                });

                row!(space::horizontal(), content, space::horizontal()).boxed()
            }
        }
    }

    pub fn view<'a>(&'a self, theme: &'a Theme, now: Instant) -> Element<'a, ManagerMessage> {
        let overlay = widget::responsive(move |size| {
            column!(
                self.top(),
                space::vertical(),
                self.indicator(now),
                space::vertical(),
                self.media_controls(size)
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(0)
            // .padding(Padding::new(3.0).bottom(0).left(8).right(16))
        });
        let content = stack!(self.video_elem(), overlay)
            .height(Length::Fill)
            .width(Length::Fill);

        let content = container(content)
            .width(Length::FillPortion(9))
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(iced::Background::Color(iced::Color::BLACK)),
                ..Default::default()
            });

        let content = {
            fn trans<'a>(
                init: bool,
                view: impl Fn(Length) -> Element<'a, ManagerMessage> + 'a,
            ) -> transition::Transition<
                'a,
                ManagerMessage,
                Element<'a, ManagerMessage>,
                Animation<bool>,
            > {
                let length = Length::Fixed(350.0);

                transition(
                    init,
                    move || Animation::new(!init),
                    move |animation, now| {
                        let length = InterpolableLength::from(length);
                        let length =
                            animation.interpolate(InterpolableLength::FIXED_ZERO, length, now);

                        view(length.0)
                    },
                )
            }

            match &self.panel {
                Some(panel) => 'panel: {
                    let trans = match panel {
                        Panel::Playlist => trans(true, |width| {
                            draw_playlist(&self.playlist, self.settings.auto_next, width)
                        }),
                        Panel::PlaylistClosing => trans(false, |width| {
                            draw_playlist(&self.playlist, self.settings.auto_next, width)
                        })
                        .on_finish(ManagerMessage::PanelClosed),
                        Panel::Comments(new) => match &self.state {
                            State::Ready {
                                player,
                                comments,
                                awake: _awake,
                                thumbnails_handle: _handle,
                            } => trans(true, move |width| {
                                draw_comments(
                                    new,
                                    comments,
                                    player.position as u64,
                                    self.settings.comment_span,
                                    theme,
                                    width,
                                    now,
                                )
                            }),
                            _ => break 'panel content.boxed(),
                        },
                        Panel::CommentsClosing => match &self.state {
                            State::Ready {
                                player,
                                comments,
                                awake: _awake,
                                thumbnails_handle: _handle,
                            } => trans(false, move |width| {
                                draw_comments(
                                    &None,
                                    comments,
                                    player.position as u64,
                                    self.settings.comment_span,
                                    theme,
                                    width,
                                    now,
                                )
                            })
                            .on_finish(ManagerMessage::PanelClosed),
                            _ => break 'panel content.boxed(),
                        },
                    };

                    row!(content, trans).height(Length::Fill).boxed()
                }
                None => content.boxed(),
            }
        };

        match self.modal.view() {
            None => content,
            Some((view, open)) => {
                let modal = |overlay| {
                    widgets::modal(content, overlay)
                        .on_blur(ManagerMessage::CloseView)
                        .on_complete(ManagerMessage::ModalToggled)
                        .toggle(open)
                        .center()
                        .boxed()
                };

                match view {
                    Modal::CollectionAdd(state) => {
                        let overlay = state.view(
                            theme,
                            ManagerMessage::NewCollection,
                            ManagerMessage::CollectionAddMessage(collection_add::Message::Save),
                            ManagerMessage::CloseView,
                        );

                        modal(overlay.boxed())
                    }
                    Modal::Config(config) => {
                        let Some(player) = self.player() else {
                            return empty();
                        };

                        let item = &player.item;
                        let subs = item.subtitles.as_slice();
                        let audio = item.audios.as_slice();
                        let videos = item.videos.as_slice();
                        let frame = {
                            let idx = player.thumbnails.len() / 2;
                            player.thumbnails.get(idx)
                        };

                        let overlay = draw_config(
                            &self.settings,
                            config,
                            subs,
                            audio,
                            videos,
                            item,
                            frame,
                            player.file_size,
                        );

                        modal(overlay.boxed())
                    }
                }
            }
        }
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        let state = match &self.state {
            State::Ready { comments, .. } => comments.is_animating(now),
            State::Loading | State::Idle => false,
        };

        let indicator = self
            .indicator
            .as_ref()
            .map(|indicator| indicator.animation.is_animating(now))
            .unwrap_or_default();

        state || indicator
    }

    fn player(&self) -> Option<&Player> {
        match &self.state {
            State::Ready { player, .. } => Some(player),
            _ => None,
        }
    }

    fn player_mut(&mut self) -> Option<&mut Player> {
        match &mut self.state {
            State::Ready { player, .. } => Some(player),
            _ => None,
        }
    }

    fn is_eos(&self) -> bool {
        self.player()
            .map(|player| player.video.eos())
            .unwrap_or_default()
    }

    fn play_toggle(&mut self, now: Option<Instant>) -> Task<Message> {
        let State::Ready {
            player,
            awake: _awake,
            comments: _comments,
            thumbnails_handle: _handle,
        } = &mut self.state
        else {
            return Task::none();
        };

        let Player { video, .. } = player.as_mut();

        let is_paused = video.paused();

        if is_paused {
            self.play(now)
        } else {
            self.pause(now)
        }
    }

    fn play(&mut self, now: Option<Instant>) -> Task<Message> {
        let State::Ready {
            player,
            awake,
            comments: _comments,
            thumbnails_handle: _handle,
        } = &mut self.state
        else {
            return Task::none();
        };

        let Player {
            video, position, ..
        } = player.as_mut();

        let is_paused = video.paused();

        if is_paused {
            *awake = keep_awake().ctx_log("New KeepAwake after play");
        } else {
            return Task::none();
        }

        if video.eos() && is_paused {
            if let Err(error) = video.seek(Duration::from_secs(0), false) {
                return Message::error(error, true).tasked();
            }

            *position = 0.0;

            video.set_paused(false);
        } else {
            video.set_paused(!video.paused());
        }

        match now {
            Some(now) => {
                let (indicator, task) = Indicator::new(IndicatorKind::Play, now);
                self.indicator = Some(indicator);

                task.map(Message::Player)
            }
            None => Task::none(),
        }
    }

    fn pause(&mut self, now: Option<Instant>) -> Task<Message> {
        let State::Ready {
            player,
            awake,
            comments: _comments,
            thumbnails_handle: _handle,
        } = &mut self.state
        else {
            return Task::none();
        };

        *awake = None;

        let Player { video, .. } = player.as_mut();

        if video.paused() || video.eos() {
            return Task::none();
        }

        video.set_paused(true);

        match now {
            Some(now) => {
                let (indicator, task) = Indicator::new(IndicatorKind::Pause, now);
                self.indicator = Some(indicator);

                task.map(Message::Player)
            }
            None => Task::none(),
        }
    }

    fn fullscreen_toggle(&mut self) -> Task<Message> {
        if self.modal.as_ref().is_some() {
            return Task::none();
        }

        self.show_controls = self.is_fullscreen;
        self.is_fullscreen = !self.is_fullscreen;
        let fullscreen = self.is_fullscreen;

        self.window
            .map(move |id| {
                window::set_mode::<Message>(
                    id,
                    if fullscreen {
                        window::Mode::Fullscreen
                    } else {
                        window::Mode::Windowed
                    },
                )
                .discard()
            })
            .unwrap_or_default()
    }

    pub fn fullscreen_exit(&mut self) -> Task<Message> {
        self.show_controls = true;
        self.is_fullscreen = false;

        self.window
            .map(move |id| window::set_mode::<Message>(id, window::Mode::Windowed).discard())
            .unwrap_or_default()
    }

    fn previous_screen(&mut self) -> Task<Message> {
        Task::done(Message::Back)
    }

    pub fn back(&mut self) -> Task<Message> {
        let eos = self
            .player()
            .map(|player| player.video.eos())
            .unwrap_or_default();

        let stats = if eos { Task::none() } else { self.stats() };

        self.fullscreen_exit().chain(Task::batch([stats]))
    }

    fn seek_back(&mut self, shift: bool, now: Instant) -> Task<Message> {
        let shift_amt = if shift {
            self.settings.seek_shift_change_amt
        } else {
            self.settings.seek_change_amt
        };

        let seek = match &mut self.state {
            State::Ready { player, .. } => {
                player.is_dragging = false;

                player.last_frame.take();
                player.position = (player.position - shift_amt).max(0.0);

                match player
                    .video
                    .seek(Duration::from_secs_f64(player.position), false)
                    .context("Seeking back failed")
                {
                    Ok(_) => Task::none(),
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            _ => Task::none(),
        };

        let indicator_amt = match self.indicator.as_ref().map(|ind| ind.kind) {
            Some(IndicatorKind::SeekBack(amt)) => amt - shift_amt,
            _ => -shift_amt,
        };

        let (indicator, task) = Indicator::new(IndicatorKind::SeekBack(indicator_amt), now);
        self.indicator = Some(indicator);

        Task::batch([task.map(Message::Player), seek])
    }

    fn seek_front(&mut self, shift: bool, now: Instant) -> Task<Message> {
        let shift_amt = if shift {
            self.settings.seek_shift_change_amt
        } else {
            self.settings.seek_change_amt
        };

        let seek = match &mut self.state {
            State::Ready { player, .. } => {
                player.is_dragging = false;
                let duration = player.video.duration().as_secs_f64();

                player.last_frame.take();
                player.position = (player.position + shift_amt).min(duration);

                match player
                    .video
                    .seek(Duration::from_secs_f64(player.position), false)
                    .context("Seeking forward failed")
                {
                    Ok(_) => Task::none(),
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            _ => Task::none(),
        };

        let indicator_amt = match self.indicator.as_ref().map(|ind| ind.kind) {
            Some(IndicatorKind::SeekFront(amt)) => amt + shift_amt,
            _ => shift_amt,
        };

        let (indicator, task) = Indicator::new(IndicatorKind::SeekFront(indicator_amt), now);
        self.indicator = Some(indicator);

        Task::batch([task.map(Message::Player), seek])
    }

    fn volume_increase(&mut self, now: Instant) -> Task<Message> {
        if let State::Ready { player, .. } = &mut self.state {
            self.settings.volume =
                (self.settings.volume + self.settings.volume_change_amt).min(1.0);
            player.video.set_volume(self.settings.volume);
        }

        let (indicator, task) = Indicator::new(IndicatorKind::VolumeUp, now);
        self.indicator = Some(indicator);

        task.map(Message::Player)
    }

    fn volume_decrease(&mut self, now: Instant) -> Task<Message> {
        if let State::Ready { player, .. } = &mut self.state {
            self.settings.volume =
                (self.settings.volume - self.settings.volume_change_amt).max(0.0);
            player.video.set_volume(self.settings.volume);
        }

        let (indicator, task) = Indicator::new(IndicatorKind::VolumeDown, now);
        self.indicator = Some(indicator);

        task.map(Message::Player)
    }

    fn mute_toggle(&mut self, now: Instant) -> Task<Message> {
        if let State::Ready { player, .. } = &mut self.state {
            let mute = !player.video.muted();
            player.video.set_muted(mute);
            self.settings.muted = mute;
        }

        let kind = if self.settings.muted {
            IndicatorKind::Mute
        } else {
            IndicatorKind::Unmute
        };
        let (indicator, task) = Indicator::new(kind, now);
        self.indicator = Some(indicator);

        task.map(Message::Player)
    }

    fn set_speed(&mut self, speed: f64) -> Task<Message> {
        let speed = speed.clamp(0.1, 3.0);
        self.speed_popover = false;

        if self.settings.speed == speed {
            return Task::none();
        }

        self.settings.speed = speed;

        match &mut self.state {
            State::Ready { player, .. } => {
                match player
                    .video
                    .set_speed(self.settings.speed)
                    .with_context(|| format!("Set speed {speed:.2} Failed"))
                {
                    Ok(_) => Task::none(),
                    Err(error) => Message::anyhow(error).tasked(),
                }
            }
            _ => Task::none(),
        }
    }

    fn speed_increase(&mut self) -> Task<Message> {
        let speed = self.settings.speed + self.settings.speed_change_amt;
        self.set_speed(speed)
    }

    fn speed_decrease(&mut self) -> Task<Message> {
        let speed = self.settings.speed - self.settings.speed_change_amt;
        self.set_speed(speed)
    }

    fn speed_reset(&mut self) -> Task<Message> {
        self.set_speed(1.0)
    }

    fn subtitles_toggle(&mut self) -> Task<Message> {
        self.settings.show_subtitles = !self.settings.show_subtitles;
        Task::none()
    }

    fn play_next(&mut self) -> Task<Message> {
        if !self.playlist.has_next() {
            return Task::none();
        }

        let stats = self.stats();

        let Some(next) = self.playlist.next() else {
            return Task::none();
        };

        match &mut self.next {
            AutoState::Idle => {
                self.state = State::Loading;

                let load = load_video(next.clone(), self.preferred_sub.clone(), |video| {
                    ManagerMessage::Video {
                        is_next: false,
                        video,
                    }
                })
                .map(Message::Player);

                Task::batch([stats, load])
            }
            AutoState::Loading => {
                // todo: I probably want to inform the user the next video is still loading
                // Idle doesn't do that. Idle is needed so the loaded video is played immediately
                // after loading though.
                self.state = State::Idle;
                stats
            }
            ready => {
                let player = std::mem::replace(ready, AutoState::Idle);
                let (mut player, comments, thumbnails_handle) = match player {
                    AutoState::Ready {
                        player,
                        comments,
                        thumbnails_handle,
                    } => (player, comments, thumbnails_handle),
                    _ => unreachable!(),
                };

                let last_watched = Message::LastWatched(player.item.id);

                apply_settings(&self.settings, &mut player);
                player.video.set_paused(false);

                let awake = keep_awake().ctx_log("New KeepAwake after play next");

                self.state = State::Ready {
                    player,
                    awake,
                    comments,
                    thumbnails_handle,
                };

                Task::batch([Task::done(last_watched), stats])
            }
        }
    }

    fn play_previous(&mut self) -> Task<Message> {
        if !self.playlist.has_previous() {
            return Task::none();
        }

        let stats = self.stats();

        let Some(previous) = self.playlist.previous() else {
            return Task::none();
        };

        // Intentionally discarding the current video. Don't want to hold on to
        // some arbitarily sized memory for who knows how long
        self.state = State::Loading;
        self.next = AutoState::Idle;

        let load = load_video(previous.clone(), self.preferred_sub.clone(), |video| {
            ManagerMessage::Video {
                is_next: false,
                video,
            }
        })
        .map(Message::Player);

        Task::batch([load, stats])
    }

    pub fn fetched_collections(
        &mut self,
        fetched: Vec<SimpleCollection>,
        memberships: Vec<CollectionId>,
    ) -> Task<Message> {
        let Some(Modal::CollectionAdd(state)) = self.modal.as_mut() else {
            return Task::none();
        };

        state.fetched(fetched, memberships);

        Task::none()
    }

    fn save_config(&mut self, modal: Modal) -> Task<Message> {
        let State::Ready {
            player,
            awake,
            comments: _comment,
            thumbnails_handle: _handle,
        } = &mut self.state
        else {
            return Task::none();
        };

        let Modal::Config(config) = modal else {
            return self.play_toggle(None);
        };

        let Config {
            subtitle_uri,
            selected_text,
            selected_audio,
            selected_video,
            tab: _tab,
            text_color: _text_color,
            subtitle_font: _subtitle,
            subtitle_offset,
            fit,
        } = *config;

        player.fit = fit;
        apply_settings(&self.settings, player);

        let set_loaded = |player: &mut Player, url: url::Url| {
            let position = player.position;
            let position = Duration::from_secs_f64(position);

            if let Err(error) = player.video.set_subtitle_url(&url) {
                return Some(Message::error(error, true));
            };

            std::thread::sleep(std::time::Duration::from_millis(150));
            if let Err(error) = player.video.seek(position, false) {
                return Some(Message::error(error, true));
            };

            None
        };

        let set_uri = |player: &mut Player, uri: PathBuf| {
            let path = match uri.canonicalize() {
                Ok(subtitles) => subtitles,
                Err(error) => return Some(Message::error(error, true)),
            };

            let url = match url::Url::from_file_path(path) {
                Ok(url) => url,
                Err(_) => {
                    return Some(Message::error(
                        "Cannot generate url from subtitle path",
                        true,
                    ));
                }
            };

            set_loaded(player, url)
        };

        if let Some(selected) = subtitle_uri {
            let existing = player
                .item
                .subtitles
                .iter()
                .find_map(|sub| match &sub.kind {
                    SubtitleKind::Loaded { path, .. } => {
                        let path = path.clone();
                        if selected == path {
                            Some((sub.id, path))
                        } else {
                            None
                        }
                    }
                    SubtitleKind::Embedded => None,
                });

            match existing {
                Some((id, path)) => {
                    if player.item.subtitle_id != Some(id) {
                        player.item.subtitle_id = Some(id);

                        if let Some(message) = set_uri(player, path) {
                            return Task::done(message);
                        }
                    }
                }
                None => {
                    let path = selected.display().to_string();
                    let new = Subtitle::new_loaded(player.item.id, path);

                    player.item.subtitle_id = Some(new.id);
                    player.item.subtitles.insert(0, new);

                    if let Some(message) = set_uri(player, selected) {
                        return Task::done(message);
                    }
                }
            }
        }

        if let Some(selected) = selected_text
            && player.item.subtitle_id != Some(selected.id)
        {
            player.item.subtitle_id = Some(selected.id);
            match &selected.kind {
                SubtitleKind::Loaded { path, .. } => {
                    let path = path.clone();

                    if let Some(message) = set_uri(player, path) {
                        return Task::done(message);
                    }
                }
                SubtitleKind::Embedded => {
                    if let Some(tag) = player.video.available_subtitles().into_iter().find(|tag| {
                        tag.title == selected.title && tag.language_code == selected.lang
                    }) {
                        player.video.set_text(tag);
                    };
                }
            }
        }

        if let Some(subtitle) = player.item.subtitle_id.and_then(|id| {
            player
                .item
                .subtitles
                .iter_mut()
                .find(|sub| sub.id == id && (sub.offset != subtitle_offset))
        }) {
            subtitle.offset = subtitle_offset;
            let offset = (1_000_000_000 as f32 * subtitle_offset) as i64;

            player.video.set_text_offset(offset);
        }

        if let Some(audio) = selected_audio
            && player.item.audio_id != Some(audio.id)
        {
            player.item.audio_id = Some(audio.id);

            if let Some(tag) = player.video.available_audio().into_iter().find(|tag| {
                Some(&tag.codec) == audio.codec.as_ref()
                    && audio.lang.as_ref() == Some(&tag.language_code)
            }) {
                player.video.set_audio(tag);
            }
        }

        if let Some(video) = selected_video
            && player.item.video_id != Some(video.id)
        {
            player.item.video_id = Some(video.id);

            // todo: ivp_fork doesn't support changing video yet
        }

        if awake.is_none() {
            *awake = keep_awake().ctx_log("New KeepAwake after save config");
        }

        player.video.set_paused(false);

        Task::none()
    }

    fn open_modal(&mut self, modal: Modal) -> Task<Message> {
        self.modal.open(modal);
        self.close_panel()
    }

    fn close_modal(&mut self) -> Task<Message> {
        if self.modal.as_ref().is_some() {
            self.modal.close();
            Task::none()
        } else {
            self.close_modal_forced()
        }
    }

    fn close_modal_forced(&mut self) -> Task<Message> {
        let previous = match self.modal.take() {
            Some(view) => self.save_config(view),
            None => {
                if self.panel.is_some() {
                    self.close_panel()
                } else {
                    Task::none()
                }
            }
        };

        let controls = Task::done(Message::Player(ManagerMessage::CursorExit));

        Task::batch([previous, controls])
    }

    pub fn close_panel(&mut self) -> Task<Message> {
        match self.panel {
            Some(Panel::Playlist) => {
                self.panel = Some(Panel::PlaylistClosing);
            }
            Some(Panel::Comments(_)) => {
                self.panel = Some(Panel::CommentsClosing);
            }
            Some(Panel::CommentsClosing) | Some(Panel::PlaylistClosing) | None => {}
        }

        Task::none()
    }

    fn collection_add(&mut self) -> Task<Message> {
        let State::Ready {
            player,
            awake,
            comments: _comments,
            thumbnails_handle: _handle,
        } = &mut self.state
        else {
            return Task::none();
        };

        player.video.set_paused(true);
        awake.take();

        let id = player.item.id;
        let modal = Modal::CollectionAdd(collection_add::State::new(id));

        let close_panel = self.open_modal(modal);

        let ids = Task::done(Message::FetchMembershipIds(id.into()));
        let cols = Task::done(Message::fetch_simple_collections());

        Task::batch([ids, cols, close_panel])
    }

    fn video_config(&mut self) -> Task<Message> {
        let State::Ready {
            player,
            awake,
            comments: _comments,
            thumbnails_handle: _handle,
        } = &mut self.state
        else {
            return Task::none();
        };

        awake.take();
        player.video.set_paused(true);
        let subtitle = player.item.subtitle_id.and_then(|id| {
            player
                .item
                .subtitles
                .iter()
                .find(|sub| sub.id == id)
                .cloned()
        });

        let audio = player.item.audio_id.and_then(|id| {
            player
                .item
                .audios
                .iter()
                .find(|audio| audio.id == id)
                .cloned()
        });

        let video = player.item.video_id.and_then(|id| {
            player
                .item
                .videos
                .iter()
                .find(|video| video.id == id)
                .cloned()
        });

        let subtitle_offset = subtitle.as_ref().map(|sub| sub.offset).unwrap_or_default();

        let modal = Modal::Config(Box::new(Config {
            tab: ConfigTab::General,
            subtitle_uri: None,
            selected_text: subtitle,
            selected_audio: audio,
            selected_video: video,
            text_color: self.settings.subtitles.color.to_string(),
            subtitle_font: FontState::new(self.fonts.clone(), &self.settings.subtitles.font),
            subtitle_offset,
            fit: player.fit,
        }));

        self.open_modal(modal)
    }

    fn video_comment(&mut self) -> Task<Message> {
        if matches!(self.panel, Some(Panel::Comments(_))) {
            self.close_panel()
        } else {
            self.panel = Some(Panel::Comments(None));
            Task::none()
        }
    }

    pub fn action(&mut self, action: PlayerAction, now: Instant) -> Task<Message> {
        match action {
            PlayerAction::PlayToggle => self.play_toggle(Some(now)),
            PlayerAction::PlayNext => self.play_next(),
            PlayerAction::PlayPrevious => self.play_previous(),
            PlayerAction::FullscreenToggle => self.fullscreen_toggle(),
            PlayerAction::Exit => {
                if self.modal.as_ref().is_some() || self.panel.is_some() {
                    self.close_modal_forced()
                } else {
                    self.fullscreen_exit()
                }
            }
            PlayerAction::SeekBack => self.seek_back(false, now),
            PlayerAction::SeekBackShift => self.seek_back(true, now),
            PlayerAction::SeekFront => self.seek_front(false, now),
            PlayerAction::SeekFrontShift => self.seek_front(true, now),
            PlayerAction::VolumeIncrease => self.volume_increase(now),
            PlayerAction::VolumeDecrease => self.volume_decrease(now),
            PlayerAction::MuteToggle => self.mute_toggle(now),
            PlayerAction::SpeedIncrease => self.speed_increase(),
            PlayerAction::SpeedDecrease => self.speed_decrease(),
            PlayerAction::SpeedReset => self.speed_reset(),
            PlayerAction::SubtitlesToggle => self.subtitles_toggle(),
            PlayerAction::Add => self.collection_add(),
            PlayerAction::VideoConfig => self.video_config(),
            PlayerAction::VideoComment => self.video_comment(),
            PlayerAction::CloseView => self.close_modal(),
            PlayerAction::Back => self.previous_screen(),
            PlayerAction::PlaylistToggle => self.toggle_playlist(),
            PlayerAction::VideoCommentNew => self.new_comment(),
        }
    }

    pub fn stats(&mut self) -> Task<Message> {
        let State::Ready {
            player, comments, ..
        } = &mut self.state
        else {
            return Task::none();
        };

        let comments = comments.iter().cloned().collect();
        let comments = Message::SaveComments(comments).tasked();

        let duration = player.video.duration().as_secs_f64();
        let progress = player.position / duration;
        let watch_time = player.watch_time.as_secs_f64();

        let watch_count = if progress >= self.settings.completion_point
            && (watch_time / duration >= self.settings.completion_watch_time)
        {
            player.item.watch_count + 1
        } else {
            player.item.watch_count
        };

        let progress = (progress * 1000.0).round() / 1000.0;
        let progress = progress.clamp(0.0, 1.0);
        player.item.progress = progress as f32;
        player.item.watch_count = watch_count;
        player.item.duration = duration as u64;

        self.playlist.update_current(&player.item);

        Task::batch([
            Task::done(Message::VideoStats(Box::new(player.item.clone()))),
            comments,
        ])
    }

    pub fn toggle_playlist(&mut self) -> Task<Message> {
        if matches!(self.panel, Some(Panel::Playlist)) {
            self.close_panel()
        } else {
            self.panel = Some(Panel::Playlist);
            Task::none()
        }
    }

    pub fn fetched_comments(&mut self, id: VideoId, comments: Vec<Comment>) -> Task<Message> {
        match &mut self.state {
            State::Ready {
                player,
                comments: curr,
                awake: _awake,
                thumbnails_handle: _handle,
            } if player.item.id == id => {
                curr.update(comments);

                Task::none()
            }
            _ => match &mut self.next {
                AutoState::Ready {
                    player,
                    comments: curr,
                    thumbnails_handle: _handle,
                } if player.item.id == id => {
                    curr.update(comments);

                    Task::none()
                }
                _ => Task::none(),
            },
        }
    }

    fn new_comment(&mut self) -> Task<Message> {
        let editor = widget::Id::unique();
        self.panel = Some(Panel::Comments(Some((
            editor.clone(),
            text_editor::Content::default(),
        ))));

        operation::focus(editor)
    }
}

fn load_video<Message: 'static + MaybeSend>(
    mut item: models::Video,
    preferred_sub: Option<String>,
    f: impl FnOnce(Arc<error::Result<Player>>) -> Message + 'static + MaybeSend,
) -> Task<Message> {
    let id = item.id;

    Task::perform(
        tokio::task::spawn_blocking(move || {
            let path_ref = item.path.as_path();

            let path = item
                .path
                .canonicalize()
                .with_context(|| format!("canonicalize video {id} path {}", path_ref.display()))?;

            let file_size = std::fs::metadata(&path)
                .map(|metadata| metadata.len())
                .unwrap_or_default();

            let path_ref = item.path.as_path();
            let path = url::Url::from_file_path(path_ref)
                .map_err(|_| anyhow!("Creating video {id} url from path {}", path_ref.display()))?;

            let mut video =
                Video::new(&path).with_context(|| format!("Creating Video player on {id}"))?;

            let duration = video.duration().as_secs_f64();
            let embedded = video.available_subtitles();
            let mut backup_sub = None;

            for em in &embedded {
                let exists = item.subtitles.iter().any(|sub| {
                    matches!(sub.kind, models::SubtitleKind::Embedded)
                        && em.title == sub.title
                        && em.language_code == sub.lang
                });

                if exists {
                    continue;
                }

                let new = Subtitle::new_embedded(item.id, &em.title, &em.language_code);

                if let Some(codec) = preferred_sub.as_deref()
                    && codec == em.language_code
                {
                    backup_sub = Some((em, new.id));
                }

                item.subtitles.push(new);
            }

            let saved_sub = item
                .subtitle_id
                .and_then(|id| item.subtitles.iter().find(|sub| sub.id == id));

            match saved_sub {
                Some(saved_sub) => {
                    match &saved_sub.kind {
                        models::SubtitleKind::Embedded => {
                            if let Some(em) = embedded.iter().find(|em| {
                                em.title == saved_sub.title && em.language_code == saved_sub.lang
                            }) {
                                video.set_text(em.clone());
                            }
                        }
                        models::SubtitleKind::Loaded { path, .. } => {
                            let path: &std::path::Path = path.as_ref();
                            let path = path
                                .canonicalize()
                                .with_context(|| {
                                    format!("Loading saved subtitle path at {}", path.display())
                                })
                                .and_then(|path| {
                                    url::Url::from_file_path(&path).map_err(|_| {
                                        anyhow!(
                                            "Cannot create url from subtitle path at {}",
                                            path.display()
                                        )
                                    })
                                })
                                .log_err();

                            if let Some(url) = path.as_ref() {
                                video
                                    .set_subtitle_url(url)
                                    .ctx_log("Setting video subtitle url");
                            }
                        }
                    }

                    let offset = (1_000_000_000 as f32 * saved_sub.offset) as i64;

                    video.set_text_offset(offset);
                }
                None if let Some((backup, id)) = backup_sub => {
                    video.set_text(backup.clone());
                    item.subtitle_id = Some(id);
                }

                _ => {}
            }

            if let Some(saved_audio) = item
                .audio_id
                .and_then(|id| item.audios.iter().find(|audio| audio.id == id))
                && let Some(audio) = video.available_audio().iter().find(|audio| {
                    audio.id == saved_audio.stream as i32
                        && Some(&audio.language_code) == saved_audio.lang.as_ref()
                })
            {
                video.set_audio(audio.clone());
            }

            std::thread::sleep(std::time::Duration::from_millis(150));

            let progress = if item.progress >= 0.98 {
                0.0
            } else {
                item.progress
            };
            let position = (duration * progress as f64).round().clamp(0.0, duration);

            video
                .seek(Duration::from_secs_f64(position), true)
                .with_context(|| format!("Resuming at position {position} on {id}"))?;

            // todo: There is a race condition when resuming a video. I can't quite pinpoint where
            // so until I do, this is a temporary fix which seems to work.
            std::thread::sleep(std::time::Duration::from_millis(200));

            video.set_paused(true);

            Ok(Arc::new(Player {
                item,
                video,
                file_size,
                thumbnails: vec![],
                position,
                is_dragging: false,
                watch_time: Duration::ZERO,
                last_frame: None,
                subtitles: None,
                fit: ContentFit::Contain,
            }))
        }),
        move |res| {
            let res = res
                .with_context(|| format!("Joining video {id}"))
                .flatten()
                .map(|player| Arc::try_unwrap(player).expect("First player unwrap"));

            f(Arc::new(res))
        },
    )
}

fn apply_settings(settings: &VideoSettings, player: &mut Player) {
    let VideoSettings {
        thumbnail_interval: _thumbnails,
        volume,
        speed,
        seek_change_amt: _seek_amt,
        seek_shift_change_amt: _seek_shift_amt,
        volume_change_amt: _volume,
        speed_change_amt: _speed,
        show_subtitles: _show_subtitles,
        muted,
        auto_start,
        auto_next: _autoplay,
        completion_point: _completion,
        completion_watch_time: _completion_watch,
        subtitles: _subtitles,
        comment_span: _comment_span,
        filters:
            VideoFilters {
                contrast,
                brightness,
                hue,
                saturation,
                gamma,
            },
    } = settings;

    {
        player.video.set_contrast(*contrast);
        player.video.set_brightness(*brightness);
        player.video.set_hue(*hue);
        player.video.set_saturation(*saturation);
    }

    player.video.set_volume(*volume);
    let id = player.item.id;
    player
        .video
        .set_speed(*speed)
        .with_ctx_log(|| format!("Applying Video settings on {id}"));
    player.video.set_paused(!auto_start);
    player.video.set_gamma(*gamma);
    player.video.set_muted(*muted);
}

fn handle_clicks(click: MouseClick) -> Option<ManagerMessage> {
    let msg = match click.action {
        MouseAction::Button { button, kind } => match button {
            Button::Left if matches!(kind, Kind::Single) => ManagerMessage::TogglePlay,
            Button::Left if matches!(kind, Kind::Double) => ManagerMessage::ToggleFullscreen,
            Button::Right => ManagerMessage::OpenConfig,
            _ => return None,
        },
        MouseAction::Scroll(_) => return None,
    };

    Some(msg)
}

fn draw_playlist<'a>(
    playlist: &'a Playlist,
    auto_next: bool,
    width: impl Into<Length>,
) -> Element<'a, ManagerMessage> {
    let rule_height = 1.0;
    let padding = [6, 12];

    let title = {
        let content = row!(
            sized_bold("Playlist", P),
            space::horizontal(),
            button(icons::icon(CANCEL).size(H6))
                .on_press(ManagerMessage::ClosePanel)
                .style(theme::button::text)
                .padding(0),
        )
        .padding(padding)
        .align_y(Vertical::Center);

        column!(content, rule::horizontal(rule_height))
    };

    let items = playlist.items().map(|(idx, item, current)| {
        let size = H7;
        let height = 20;

        let duration = item.duration;
        let hrs = duration / 3600;

        let mins = (duration % 3600) / 60;

        let secs = duration % 60;

        let color = move |theme: &Theme| {
            let color = theme.schema().primary.base.color;

            text::Style {
                color: current.then_some(color),
                selection: None,
            }
        };

        let name = if current {
            marquee(&item.name)
                .font(medium_font())
                .duration(5.0)
                .alternate()
                .toggle(true)
        } else {
            marquee(&item.name)
        }
        .size(size);

        let name = container(name.height(height).style(color)).width(Length::FillPortion(10));

        let duration = format!("{hrs:02}:{mins:02}:{secs:02}");

        let duration = if current {
            medium(duration)
        } else {
            regular(duration)
        }
        .size(size)
        .height(height)
        .style(color);

        button(
            row!(name, space::horizontal(), duration)
                .spacing(4)
                .clip(true)
                .align_y(Vertical::Center),
        )
        .on_press(ManagerMessage::Playlist(PlaylistMessage::PlayItem(idx)))
        .padding(0)
        .style(theme::button::text)
        .boxed()
    });

    let items = container(column(items).spacing(8)).padding(padding);

    let actions = {
        let size = H6;
        let color = |theme: &Theme, active: bool| {
            let color = theme.schema().primary.base.color;

            text::Style {
                color: active.then_some(color),
                selection: None,
            }
        };

        let repeat = tooltip(
            button(
                icons::icon(icons::LOOP)
                    .size(size)
                    .style(move |theme| color(theme, playlist.repeat)),
            )
            .padding(0)
            .style(theme::button::text)
            .on_press(ManagerMessage::Playlist(PlaylistMessage::ToggleRepeat(
                !playlist.repeat,
            ))),
            "Loop",
        );

        let shuffle = tooltip(
            button(
                icons::icon(icons::SHUFFLE)
                    .size(size)
                    .style(move |theme| color(theme, playlist.shuffle)),
            )
            .padding(0)
            .style(theme::button::text)
            .on_press(ManagerMessage::Playlist(PlaylistMessage::ToggleShuffle(
                !playlist.shuffle,
            ))),
            "Shuffle",
        );

        let auto_next = tooltip(
            toggler(auto_next).on_toggle(|toggle| {
                ManagerMessage::Playlist(PlaylistMessage::ToggleAutoNext(toggle))
            }),
            "Play next media",
        );

        let save = tooltip(
            button(icons::icon(icons::SAVE).size(size))
                .padding(0)
                .style(theme::button::text)
                .on_press(ManagerMessage::Playlist(PlaylistMessage::Save)),
            "Save playlist",
        );

        let center = row!(repeat, shuffle)
            .spacing(20.0)
            .align_y(Vertical::Center);

        let content = row!(
            auto_next,
            space::horizontal(),
            center,
            space::horizontal(),
            save,
        )
        .align_y(Vertical::Center)
        .spacing(8)
        .width(Length::Fill)
        .padding(padding);

        column!(rule::horizontal(rule_height), content)
    };

    let content = scrollable(items)
        .height(Length::Fill)
        .spacing(6)
        .auto_scroll(true);

    let content = column!(title, content, actions)
        .height(Length::Fill)
        .padding([3, 0])
        .spacing(0);

    panel_container(content, width)
}

fn draw_comments<'a>(
    new: &'a Option<(widget::Id, text_editor::Content)>,
    comments: &'a Comments,
    position: u64,
    span: u64,
    theme: &'a Theme,
    width: impl Into<Length>,
    now: Instant,
) -> Element<'a, ManagerMessage> {
    let rule_height = 1.0;
    let padding = [6, 12];

    let title = {
        let content = row!(
            sized_bold("Comments", P),
            space::horizontal(),
            button(icons::icon(CANCEL).size(H6))
                .on_press(ManagerMessage::ClosePanel)
                .style(theme::button::text)
                .padding(0),
        )
        .padding(padding)
        .align_y(Vertical::Center);

        column!(content, rule::horizontal(rule_height))
    };

    let new = match new {
        Some((editor, comment)) => {
            use iced_highlighter;

            let editor = text_editor(comment)
                .id(editor.clone())
                .on_action(CommentMessage::NewAction)
                .wrapping(text::Wrapping::WordOrGlyph)
                .key_binding(move |press| {
                    use iced::keyboard::{Key, key::Named};
                    use text_editor::Binding;
                    match press.key {
                        Key::Named(Named::Enter) if press.modifiers.command() => {
                            Some(Binding::Custom(CommentMessage::NewSubmit))
                        }
                        _ => Binding::from_key_press(press),
                    }
                })
                .padding(6)
                .highlight_with::<iced_highlighter::Parser>(
                    iced_highlighter::Settings {
                        token: "markdown".to_owned(),
                    },
                    Theme::highlight,
                );

            let btns = dialog_actions(CommentMessage::NewSubmit, CommentMessage::NewCancel);

            let content = column!(editor, btns)
                .align_x(Horizontal::Center)
                .spacing(10);

            let content = container(content).padding(4).style(theme::container::bw);

            content.boxed()
        }
        None => button(medium("New"))
            .padding([5, 5])
            .on_press(CommentMessage::New)
            .boxed(),
    };

    let new = column!(rule::horizontal(rule_height), new)
        .spacing(6.0)
        .align_x(Horizontal::Center)
        .padding(padding)
        .boxed();

    let draw_comment = |comment: &'a Comment| {
        container(comment.view(now, theme))
            .height(Length::Fit.max(325.0))
            .width(Length::Fill)
            .boxed()
    };

    let nulls = {
        let nulls = comments.nulls.iter().filter_map(|comment| {
            if !comment.inner.removed {
                Some(draw_comment(comment))
            } else {
                None
            }
        });

        let nulls = container(column(nulls)).height(Length::Fit.max(500.0));

        scrollable(nulls).spacing(10)
    };

    let comments = {
        let timestamp = { position.saturating_sub(span)..=position.saturating_add(span) };

        let comments = comments
            .timestamped
            .range(timestamp)
            .flat_map(|(_, comments)| comments.iter().filter(|comment| !comment.inner.removed));

        column(comments.map(draw_comment)).spacing(16)
    };

    let content = scrollable(comments).height(Length::Fill).spacing(10);

    let content = column!(nulls, content).spacing(10).boxed();

    let content = column!(
        title,
        content.map(ManagerMessage::CommentMessage),
        new.map(ManagerMessage::CommentMessage)
    )
    .spacing(20)
    .padding([3, 6])
    .align_x(Horizontal::Center);

    panel_container(content, width)
}

fn draw_general<'a>(settings: &'a VideoSettings, spacing: f32) -> impl Widget<GeneralConfig> + 'a {
    let volume_amt = {
        let label = label_maker("Volume", "\u{2191}/\u{2193} changes the volume by");

        let content = VOLUME_STEPS.into_iter().map(|(step, label)| {
            (
                *label,
                GeneralConfig::VolumeAmt(*step),
                *step == settings.volume_change_amt,
            )
        });

        let content = segmented(content);

        row!(label, space::horizontal(), content)
            .align_y(Vertical::Center)
            .spacing(spacing)
    };

    let speed_amt = {
        let label = label_maker("Speed", "Speed keys change playback by");

        let content = SPEED_STEPS.into_iter().map(|(step, label)| {
            (
                *label,
                GeneralConfig::SpeedAmt(*step),
                *step == settings.speed_change_amt,
            )
        });

        let content = segmented(content);

        row!(label, space::horizontal(), content)
            .align_y(Vertical::Center)
            .spacing(spacing)
    };

    let seek_amt = {
        let label = label_maker("Seek", "\u{2190}/\u{2192} jumps by");

        let content = SEEK_STEPS.into_iter().map(|(step, label)| {
            (
                *label,
                GeneralConfig::SeekAmt(*step),
                *step == settings.seek_change_amt,
            )
        });

        let content = segmented(content);

        row!(label, space::horizontal(), content)
            .align_y(Vertical::Center)
            .spacing(spacing)
    };

    let seek_amt_shift = {
        let label = label_maker("Long seek", "Shift + \u{2190}/\u{2192} jumps by");

        let content = LONG_SEEK_STEPS.into_iter().map(|(step, label)| {
            (
                *label,
                GeneralConfig::SeekShiftAmt(*step),
                *step == settings.seek_shift_change_amt,
            )
        });

        let content = segmented(content);

        row!(label, space::horizontal(), content)
            .align_y(Vertical::Center)
            .spacing(spacing)
    };

    let cspan = {
        let label = label_maker(
            "Comment span",
            "The comments panel shows comments within this distance of the playhead",
        );
        let value = settings.comment_span;

        let diff = 30;
        let sub = (value > diff).then_some(GeneralConfig::Span(value - diff));
        let add = GeneralConfig::Span(value + diff);
        let input = input_actions(format! {"± {}s", value}, sub, add);

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let steps = {
        let label = sized_medium("KEYBOARD STEPS", H8).style(theme::text::bw);

        column!(
            label,
            column!(volume_amt, speed_amt, seek_amt, seek_amt_shift).spacing(16)
        )
        .spacing(8)
    };

    let comment = {
        let label = sized_medium("COMMENTS", H8).style(theme::text::bw);

        column!(label, cspan,).spacing(8)
    };

    column!(steps, comment).spacing(24)
}

fn draw_video<'a>(
    settings: &'a VideoSettings,
    config: &'a Config,
    videos: &'a [VideoInfo],
    size: f32,
    spacing: f32,
) -> impl Widget<VideoConfig> + 'a {
    let gamma = filter_slider(
        "Gamma",
        0.0..=2.0,
        settings.filters.gamma,
        VideoConfig::Gamma,
        size,
    );

    let brightness = filter_slider(
        "Brightness",
        -1.0..=1.0,
        settings.filters.brightness,
        VideoConfig::Brightness,
        size,
    );

    let contrast = filter_slider(
        "Contrast",
        0.0..=2.0,
        settings.filters.contrast,
        VideoConfig::Contrast,
        size,
    );

    let hue = filter_slider(
        "Hue",
        -1.0..=1.0,
        settings.filters.hue,
        VideoConfig::Hue,
        size,
    );

    let saturation = filter_slider(
        "Saturation",
        0.0..=2.0,
        settings.filters.saturation,
        VideoConfig::Saturation,
        size,
    );

    let video = videos.first().map(|first| {
        let label = label_maker("Track", None);

        let content = if videos.len() == 1 {
            sized_medium(video_info_to_string(first), size).boxed()
        } else {
            pick_list(config.selected_video.clone(), videos, video_info_to_string)
                .handle(picklist_handle(size))
                .on_select(VideoConfig::CurrentVideo)
                .font(regular_font())
                .padding(LIST_PADDING)
                .text_size(size)
                .boxed()
        };

        row!(label, space::horizontal(), content)
            .align_y(Vertical::Center)
            .spacing(spacing)
    });

    let fit = {
        let label = label_maker("Scaling", None);

        let content = [
            ContentFit::Contain,
            ContentFit::Fill,
            ContentFit::Cover,
            // ContentFit::ScaleDown,
            ContentFit::None,
        ]
        .into_iter()
        .map(|fit| {
            let label = match fit {
                ContentFit::Fill => "Fill",
                ContentFit::Cover => "Stretch",
                ContentFit::Contain => "Fit",
                ContentFit::ScaleDown => "todo",
                ContentFit::None => "Original",
            };

            (label, VideoConfig::Fit(fit), config.fit == fit)
        });

        let content = segmented(content);

        row!(label, space::horizontal(), content)
            .align_y(Vertical::Center)
            .spacing(spacing)
    };

    let pic = {
        let label = sized_medium("PICTURE", H8).style(theme::text::bw);

        column!(
            label,
            column!(brightness, contrast, gamma, saturation, hue).spacing(16)
        )
        .spacing(6)
    };

    column!(video, fit, pic).spacing(28)
}

fn draw_subs<'a>(
    settings: &'a VideoSettings,
    config: &'a Config,
    subtitles: &'a [Subtitle],
    path: &'a PathBuf,
    frame: Option<&image::Handle>,
    size: f32,
    spacing: f32,
) -> impl Widget<SubtitleConfig> + 'a {
    let padding = [4, 8];
    let color_width = 94;

    let file = {
        let path = config.subtitle_uri.as_ref().map(|path| trim_path(path, 3));

        column!(path.map(|path| {
            button(
                row!(
                    path_container(path, size, true).width(iced::Length::Fit.max(350)),
                    icons::icon(icons::CANCEL).size(size)
                )
                .spacing(8)
                .align_y(Vertical::Center),
            )
            .padding([2, 5])
            .style(theme::button::text)
            .on_press(SubtitleConfig::ClearSelected)
        }))
        .width(Length::Fill)
        .align_x(Horizontal::Right)
    };

    let selection = {
        let label = label_maker("Track", None);
        let add = button(sized_medium("Load file", size))
            .padding([3, 6])
            .style(theme::button::subtle_2)
            .on_press(SubtitleConfig::SelectFile(path.clone()));

        let pick = (!subtitles.is_empty()).then(|| {
            pick_list(config.selected_text.clone(), subtitles, subtitle_to_string)
                .handle(picklist_handle(size))
                .ellipsis(text::Ellipsis::End)
                .width(Length::Shrink.min(300))
                .on_select(SubtitleConfig::CurrentText)
                .font(regular_font())
                .padding(LIST_PADDING)
                .text_size(size)
        });

        let sub = row!(pick, add).align_y(Vertical::Center).spacing(4);

        row!(label, space::horizontal(), sub)
            .align_y(Vertical::Center)
            .spacing(spacing)
    };

    let offset = (config.selected_text.is_some() || config.subtitle_uri.is_some()).then(|| {
        let label = label_maker("Delay", "For subtitles that are out of sync");
        let value = config.subtitle_offset;

        let input = input_actions(
            format!("{value}s"),
            SubtitleConfig::OffsetDecr,
            SubtitleConfig::OffsetIncr,
        );

        row!(label, space::horizontal(), input)
            .align_y(Vertical::Center)
            .spacing(spacing)
    });

    let style = {
        use iced::color;
        let label = sized_medium("STYLE", H8).style(theme::text::bw);

        let dummy = {
            let text = bottom_center(draw_subtitles(
                "An example subtitle",
                &settings.subtitles,
                1.0,
            ))
            .padding(Padding::ZERO.bottom(8));

            let frame = match frame {
                Some(frame) => image(frame.clone())
                    .content_fit(ContentFit::Cover)
                    .width(Length::Fill)
                    .border_radius(7)
                    .boxed(),
                None => container(space())
                    .width(Length::Fill)
                    .height(84)
                    .style(|theme: &Theme| {
                        let default = theme::container::dark(theme);

                        container::Style {
                            background: container::background(color!(0x696969)).background,
                            ..default
                        }
                    })
                    .boxed(),
            };

            stack!(frame, text)
        };

        let font = {
            let label = label_maker("Font", None);

            let selection = font_selection(
                &config.subtitle_font.state,
                "Select font",
                config.subtitle_font.selected,
                SubtitleConfig::SubFont,
            )
            .width(Length::Fill.max(250))
            .size(size)
            .padding(padding);

            let size = input_actions(
                settings.subtitles.size,
                SubtitleConfig::SubSizeDecr,
                SubtitleConfig::SubSizeIncr,
            );

            let inputs = row!(space::horizontal(), selection, size)
                .spacing(8)
                .align_y(Vertical::Center);

            row!(label, inputs)
                .align_y(Vertical::Center)
                .spacing(spacing)
        };

        let color = {
            let label = label_maker("Text", None);

            let samples = sample_colors(
                [color!(0xf2f2f2), color!(0xffe14d), color!(0xff8243)],
                SubtitleConfig::SubColor,
                Some(settings.subtitles.color),
            );

            let input = text_input("hex value", &config.text_color)
                .width(color_width)
                .size(size)
                .font(mono_font())
                .align_x(Horizontal::Right)
                .padding(padding)
                .on_input(SubtitleConfig::SubColor);

            let input = row!(samples, input).align_y(Vertical::Center).spacing(10);

            row!(label, space::horizontal(), input)
                .align_y(Vertical::Center)
                .spacing(spacing)
        };

        let background = {
            let label = label_maker("Background", None);
            let samples = sample_colors(
                [color!(0xf2f2f2), color!(0x000)],
                SubtitleConfig::SubBackground,
                Some(settings.subtitles.background_color),
            );

            row!(label, space::horizontal(), samples)
                .align_y(Vertical::Center)
                .spacing(spacing)
        };

        let background_op = {
            let opacity = settings.subtitles.background_color.a;
            let label = label_maker("Background Opacity", None);

            let slider = slider(0.0..=1.0, opacity, SubtitleConfig::SubBackgroundAlpha)
                .step(0.01)
                .shift_step(0.05)
                .width(200);

            let value = sized_medium(format!("{:.0}%", opacity * 100.0), H7).width(24);

            let slider = row!(slider, value).spacing(12).align_y(Vertical::Center);

            row!(label, space::horizontal(), slider).align_y(Vertical::Center)
        };

        let content = column!(dummy, font, color, background, background_op).spacing(16.0);

        column!(label, content).spacing(4)
    };

    let top = column!(selection, file, offset)
        .width(Length::Fill)
        .spacing(4);

    column!(top, style).width(Length::Fill).spacing(20)
}

fn draw_audio<'a>(
    config: &'a Config,
    audio: &'a [Audio],
    size: f32,
    spacing: f32,
) -> impl Widget<AudioConfig> + 'a {
    let selection = {
        let label = label_maker("Audio", None);

        let pick = if audio.is_empty() {
            label_maker("None", None).boxed()
        } else {
            pick_list(config.selected_audio.clone(), audio, audio_to_string)
                .handle(picklist_handle(size))
                .on_select(AudioConfig::CurrentAudio)
                .font(regular_font())
                .padding(LIST_PADDING)
                .text_size(size)
                .boxed()
        };

        row!(label, space::horizontal(), pick)
            .align_y(Vertical::Center)
            .spacing(spacing)
    };

    column!(selection).width(Length::Fill).spacing(12)
}

fn draw_info<'a>(
    config: &'a Config,
    item: &'a models::Video,
    file_size: u64,
) -> impl Widget<InfoConfig> + 'a {
    fn label<'a, Message: 'a>(value: impl text::IntoFragment<'a>) -> impl Widget<Message> + 'a {
        sized_medium(value, H7).style(theme::text::bw).width(125)
    }
    let size = H7;

    let file = {
        let title = sized_medium("File", size);

        let kind = match item.id {
            VideoId::Movie(_) => "Movie",
            VideoId::Episode(_) => "Episode",
        };

        let kind = row!(
            label(kind),
            marquee(&item.name).size(size).font(medium_font())
        );

        let file_size = {
            let size_gb = file_size as f64 / 1024.0f64.powi(3);

            row!(
                label("Size"),
                sized_medium(format!("{size_gb:.2} GB"), size)
            )
        };

        let path = {
            let path = trim_path(&item.path, 3);
            let path = marquee(path)
                .size(size)
                .font(medium_font())
                .ellipsis(text::Ellipsis::Start);

            row!(label("Folder"), path)
        };

        let actions = {
            let show = button(sized_medium("Show in folder", size))
                .style(theme::button::subtle_2)
                .on_press(InfoConfig::Show(item.path.clone()));
            let copy = button(sized_medium("Copy path", size))
                .style(theme::button::subtle_2)
                .on_press_with(|| InfoConfig::Copy(item.path.display().to_string()));

            row!(show, copy).spacing(6).align_y(Vertical::Center)
        };

        let info = column!(kind, path, file_size, actions).spacing(4);

        column!(title, info).spacing(12)
    };

    let video = config.selected_video.as_ref().map(|video| {
        let title = sized_medium("Video", size);

        let codec = video
            .codec
            .as_deref()
            .map(|codec| row!(label("Codec"), sized_medium(codec, size)));

        let bitrate = (video.bitrate > 0).then(|| {
            row!(
                label("Bitrate"),
                sized_medium(
                    format!("{:.2} Mbps", video.bitrate as f32 / 1_000_000.0),
                    size
                )
            )
        });

        let resolution = row!(
            label("Resolution"),
            sized_medium(
                format!("{} • {:.0} fps", video.resolution(), video.framerate),
                size
            )
        );

        let info = column!(resolution, codec, bitrate).spacing(4);

        column!(title, info).spacing(12)
    });

    let audio = config.selected_audio.as_ref().map(|audio| {
        let title = sized_medium("Audio", size);

        let lang = audio
            .lang
            .as_deref()
            .map(|lang| row!(label("Language"), sized_medium(lang, size)));

        let codec = audio
            .codec
            .as_deref()
            .map(|codec| row!(label("Codec"), sized_medium(codec, size)));

        let bitrate = (audio.bitrate > 0).then(|| {
            row!(
                label("Bitrate"),
                sized_medium(format!("{:.2} kbps", audio.bitrate as f32 / 1000.0), size)
            )
        });

        let info = column!(lang, codec, bitrate).spacing(4);

        column!(title, info).spacing(12)
    });

    let subtitle = config.selected_text.as_ref().map(|sub| {
        let title = sized_medium("Subtitle", size);

        let info = match &sub.kind {
            SubtitleKind::Embedded => {
                let title = row!(
                    label("Title"),
                    marquee(&sub.title).size(size).font(medium_font())
                );
                let lang = row!(label("Language"), sized_medium(&sub.lang, size));

                column!(title, lang)
            }
            SubtitleKind::Loaded { path, .. } => {
                let title = row!(label("Source"), sized_medium("External", size));
                let lang = row!(
                    label("Path"),
                    marquee(trim_path(path, 3))
                        .size(size)
                        .font(medium_font())
                        .ellipsis(text::Ellipsis::Start)
                );
                let actions = {
                    let show = button(sized_medium("Show in folder", size))
                        .style(theme::button::subtle_2)
                        .on_press(InfoConfig::Show(path.clone()));
                    let copy = button(sized_medium("Copy path", size))
                        .style(theme::button::subtle_2)
                        .on_press_with(|| InfoConfig::Copy(path.display().to_string()));

                    row!(show, copy).spacing(6).align_y(Vertical::Center)
                };

                column!(title, lang, actions)
            }
        }
        .spacing(4);

        column!(title, info).spacing(12)
    });

    let content = column!(file, video, audio, subtitle).spacing(20);

    let content = scrollable(content).spacing(5.0).width(Length::Fill);

    content
}

fn draw_config<'a>(
    settings: &'a VideoSettings,
    config: &'a Config,
    subtitles: &'a [Subtitle],
    audio: &'a [Audio],
    videos: &'a [VideoInfo],
    item: &'a models::Video,
    frame: Option<&image::Handle>,
    file_size: u64,
) -> impl Widget<ManagerMessage> + 'a {
    // todo: Hardware volume
    let size = H7;
    let spacing = 8.0;

    let curr_tab = config.tab;
    let header = h6("Player Settings").center().width(Length::Fill);

    let tabs = ConfigTab::VARIANTS.iter().map(|tab| {
        let current = *tab == curr_tab;
        let text = h7(format!("{tab:?}"));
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
                .on_press(ManagerMessage::Config(ConfigMessage::Tab(*tab))),
        )
        .clip(true)
        .height(Length::Fit.max(48.0))
        .boxed()
    });

    let content = match curr_tab {
        ConfigTab::General => draw_general(settings, spacing)
            .map(ConfigMessage::General)
            .boxed(),
        ConfigTab::Video => draw_video(settings, config, videos, size, spacing)
            .map(ConfigMessage::Video)
            .boxed(),
        ConfigTab::Subtitles => draw_subs(
            settings, config, subtitles, &item.path, frame, size, spacing,
        )
        .map(ConfigMessage::Subtitle)
        .boxed(),
        ConfigTab::Audio => draw_audio(config, audio, size, spacing)
            .map(ConfigMessage::Audio)
            .boxed(),
        ConfigTab::Info => draw_info(config, item, file_size)
            .map(ConfigMessage::Info)
            .boxed(),
    };

    let content = content.map(ManagerMessage::Config);

    let side = column(tabs)
        .spacing(8)
        .width(125.0)
        .height(Length::Fill)
        .padding(3);

    let content = row!(side, content).spacing(20);

    let content = column!(header, content)
        .height(Length::Fill)
        .width(Length::Fill)
        .spacing(20);

    let width = 700.0;
    modal_container(content)
        .padding([16, 16])
        .width(width)
        .height(width * 2.0 / 3.0)
}

fn label_maker<'a, Message: 'a>(
    label: &'a str,
    description: impl Optional<&'a str>,
) -> impl Widget<Message> {
    let description = description
        .option()
        .map(|description| sized_medium(description, H8).style(theme::text::bw));

    column!(sized_medium(label, H7), description)
        .spacing(2)
        .width(Length::Fit.max(350))
}

fn panel_container<'a, Message: 'a>(
    content: impl Widget<Message> + 'a,
    width: impl Into<Length>,
) -> Element<'a, Message> {
    container(content)
        .style(theme::container::bb)
        .width(width)
        .boxed()
}

fn keep_awake() -> Result<keepawake::KeepAwake, keepawake::Error> {
    keepawake::Builder::default()
        .display(true)
        .app_name("kino")
        .app_reverse_domain("io.github.EmmanuelDodoo.kino")
        .reason("kino video playback")
        .create()
}

fn subtitle_to_string(sub: &Subtitle) -> String {
    match &sub.kind {
        SubtitleKind::Embedded => {
            format!("{} • {}", sub.lang, sub.title)
        }
        SubtitleKind::Loaded { path, .. } => {
            format!("External • {}", trim_path(path, 1))
        }
    }
}

fn audio_to_string(audio: &Audio) -> String {
    format!(
        "{} - {}",
        audio.lang.as_deref().unwrap_or("Unknown language"),
        audio.codec.as_deref().unwrap_or("Unknown codec"),
    )
}

fn video_info_to_string(video: &VideoInfo) -> String {
    if video.bitrate > 0 {
        let bitrate = video.bitrate as f32 / 1_000_000.0;
        format!(
            "{} • {:.0} fps • {bitrate:.1} Mbps",
            video.resolution(),
            video.framerate,
        )
    } else {
        format!("{} • {:.0} fps", video.resolution(), video.framerate)
    }
}

fn sample_colors<'a, Message: 'a + Clone>(
    samples: impl IntoIterator<Item = iced::Color>,
    on_press: impl Fn(String) -> Message + 'a,
    current: Option<Color>,
) -> impl Widget<Message> + 'a {
    crate::utils::sample_colors(samples, on_press, current, 22)
}

fn segmented<'a, Message: 'a + Clone>(
    options: impl IntoIterator<Item = (&'a str, Message, bool)>,
) -> impl Widget<Message> + 'a {
    let options = options
        .into_iter()
        .map(|(label, on_select, selected)| {
            let content = button(sized_medium(label, H8))
                .padding([6, 10])
                .on_press(on_select)
                .style(move |theme: &Theme, status| {
                    let radius = theme.schema().radii.fields * 0.4;
                    let base = if selected {
                        theme::button::text_primary_2(theme, status)
                    } else {
                        theme::button::subtle_inv(theme, status)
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
    crate::utils::input_actions(value, sub, add, H7)
}

fn filter_slider<'a, Message: 'a + Clone>(
    label: &'a str,
    range: std::ops::RangeInclusive<f64>,
    value: f64,
    on_change: impl Fn(f64) -> Message + 'a,
    size: f32,
) -> impl Widget<Message> + 'a {
    let label = label_maker(label, None);

    let slider = bipolar_slider(range, value, on_change)
        .step(0.05)
        .shift_step(0.1)
        .width(200)
        .style(theme::slider::primary_2);

    let value = sized_medium(format!("{:.01}", value), size).width(24);

    let slider = row!(slider, value).spacing(12).align_y(Vertical::Center);

    row!(label, space::horizontal(), slider).align_y(Vertical::Center)
}
