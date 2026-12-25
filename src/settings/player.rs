use super::{PAGE_WIDTH, SCROLL_SPACING, SECTION_SPACING, TEXT_SIZE};
use super::{
    horizontal_rule, input_actions, search_input, section, segmented, segmented_label, toggler,
};
use crate::config::{SubtitleDescription, VideoFilters, VideoSettings};
use crate::utils::{self, FontState, Scroll, scrollable, search, typo::*};
use crate::{
    Element, Widget, app,
    theme::{self, Theme},
};
use iced::{
    Color, Length, Task,
    alignment::{Horizontal, Vertical},
    font::Family,
    widget::{self, button, center_x, column, container, row, slider, space, text_input, void},
};
use widgets::{bipolar_slider, font_selection};

const SLIDER_WIDTH: f32 = 200.0;
const SLIDER_SPACING: f32 = 12.0;

#[derive(Debug, Clone)]
pub enum FilterMessage {
    Gamma(f64),
    Brightness(f64),
    Contrast(f64),
    Hue(f64),
    Saturation(f64),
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
    Subtitles(bool),
    ToggleSubtitles,
    SubSizeIncr,
    SubSizeDecr,
    SubColor(String),
    SubBackground(String),
    SubBackgroundAlpha(f32),
    Font(Family),
}

#[derive(Debug, Clone)]
pub enum Message {
    Playback(PlaybackMessage),
    Steps(StepMessage),
    Watch(WatchMessage),
    Seeking(SeekingMessage),
    VideoFilters(FilterMessage),
    Subtitles(SubtitleMessage),
    Search(String),
    SearchClear,
    Scroll(scrollable::Scroll),
}

#[derive(Debug)]
struct Searches {
    playback: search::Search,
    steps: search::Search,
    watched: search::Search,
    seek: search::Search,
    picture: search::Search,
    subtitles: search::Search,
}

const NEXT_STR: &str = "Play the next video automatically";
const NEXT_STR_DESC: &str = "When a video ends, continue with the next one in the playlist";
const VOLUME_STR: &str = "Volume";
const SPEED_STR: &str = "Speed";

const VOLUME_STEP_STR: &str = "Volume";
const VOLUME_STEP_STR_DESC: &str = "Volume up/down changes it by";
const SPEED_STEP_STR: &str = "Speed";
const SPEED_STEP_STR_DESC: &str = "Faster/slower changes it by";
const SEEK_STEP_STR: &str = "Seek";
const SEEK_STEP_STR_DESC: &str = "Seek back/forward jumps by";
const LONG_STEP_STR: &str = "Long seek";
const LONG_STEP_STR_DESC: &str = "Long seek back/forward jumps by";

const WATCHED_STR: &str = "Mark as watched after reaching";
const WATCHED_STR_DESC: &str = "Credits usually start in the last 5% of a film";
const COMPLETION_STR: &str = "...and having watched at least";
const COMPLETION_STR_DESC: &str = "Skipping ahead to the end doesn't count as watching";

const THUMBNAILS_STR: &str = "Preview thumbnails every";
const THUMBNAILS_STR_DESC: &str =
    "Shorter gaps give more precies previews and take longer to generate";
const COMMENTS_STR: &str = "Comments shown around the playhead";
const COMMENTS_STR_DESC: &str = "Comments within this window of the current time are listed";

const BRIGHTNESS_STR: &str = "Brightness";
const CONTRAST_STR: &str = "Contrast";
const SATURATION_STR: &str = "Saturation";
const HUE_STR: &str = "Hue";
const GAMMA_STR: &str = "Gamma";

const SUBTITLES_STR: &str = "Show subtitles";
const FONT_STR: &str = "Font";
const TEXT_STR: &str = "Text Color";
const BACKGROUND_STR: &str = "Background";
const OPACITY_STR: &str = "Background Opacity";

impl Searches {
    fn new() -> Self {
        Self {
            playback: Self::playback(),
            steps: Self::steps(),
            watched: Self::watched(),
            seek: Self::seek(),
            picture: Self::picture(),
            subtitles: Self::subtitles(),
        }
    }

    fn playback() -> search::Search {
        let next = search::Entry::new(NEXT_STR)
            .detail(NEXT_STR_DESC)
            .detail("Playback");

        let volume = search::Entry::new(VOLUME_STR).detail("Playback");

        let speed = search::Entry::new(SPEED_STR).detail("Playback");

        search::Search::new([next, volume, speed])
    }

    fn steps() -> search::Search {
        let volume = search::Entry::new(VOLUME_STEP_STR)
            .detail(VOLUME_STEP_STR_DESC)
            .detail("Keyboard");

        let speed = search::Entry::new(SPEED_STEP_STR)
            .detail(SPEED_STEP_STR_DESC)
            .detail("Keyboard");
        let seek = search::Entry::new(SEEK_STEP_STR)
            .detail(SEEK_STEP_STR_DESC)
            .detail("Keyboard");
        let long = search::Entry::new(LONG_STEP_STR)
            .detail(LONG_STEP_STR_DESC)
            .detail("Keyboard");

        search::Search::new([volume, speed, seek, long])
    }

    fn watched() -> search::Search {
        let watched = search::Entry::new(WATCHED_STR).detail(WATCHED_STR_DESC);
        let compl = search::Entry::new(COMPLETION_STR).detail(COMPLETION_STR_DESC);

        search::Search::new([watched, compl])
    }

    fn seek() -> search::Search {
        let thumbnail = search::Entry::new(THUMBNAILS_STR).detail(THUMBNAILS_STR_DESC);
        let comment = search::Entry::new(COMMENTS_STR).detail(COMMENTS_STR_DESC);

        search::Search::new([thumbnail, comment])
    }

    fn picture() -> search::Search {
        let brightness =
            search::Entry::new(BRIGHTNESS_STR).details(["Picture", "Filters", "Quality"]);
        let contrast = search::Entry::new(CONTRAST_STR).details(["Picture", "Filters", "Quality"]);
        let saturation =
            search::Entry::new(SATURATION_STR).details(["Picture", "Filters", "Quality"]);
        let hue = search::Entry::new(HUE_STR).details(["Picture", "Filters", "Quality"]);
        let gamma = search::Entry::new(GAMMA_STR).details(["Picture", "Filters", "Quality"]);

        search::Search::new([brightness, contrast, saturation, hue, gamma])
    }

    fn subtitles() -> search::Search {
        let subs = search::Entry::new(SUBTITLES_STR).detail("Subtitles");
        let font = search::Entry::new(FONT_STR).detail("Subtitles");
        let text = search::Entry::new(TEXT_STR).detail("Subtitles");
        let background = search::Entry::new(BACKGROUND_STR).detail("Subtitles");
        let opacity = search::Entry::new(OPACITY_STR).detail("Subtitles");

        search::Search::new([subs, font, text, background, opacity])
    }

    fn set_query(&mut self, query: &str) {
        let Self {
            playback,
            steps,
            watched,
            seek,
            picture,
            subtitles,
        } = self;

        playback.set_query(query);
        steps.set_query(query);
        watched.set_query(query);
        seek.set_query(query);
        picture.set_query(query);
        subtitles.set_query(query);
    }
}

#[derive(Debug)]

pub struct State {
    config: VideoSettings,
    scroll: Scroll,
    subtitle_state: FontState,

    searches: Searches,
    search_id: widget::Id,

    text_color: String,
    background_color: String,
}

impl State {
    pub fn new(config: VideoSettings, fonts: Vec<Family>) -> Self {
        let text_color = config.subtitles.color.to_string();
        let background_color = config.subtitles.background_color.to_string();
        let subtitle_state = FontState::new(fonts, &config.subtitles.font);

        Self {
            config,
            searches: Searches::new(),
            search_id: widget::Id::unique(),
            scroll: Scroll::new(),
            subtitle_state,
            text_color,
            background_color,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<app::Message> {
        match message {
            Message::Scroll(scroll) => {
                self.scroll.offset = scroll.destination().absolute_offset();
                Task::none()
            }
            Message::Search(query) => {
                self.searches.set_query(&query);
                Task::none()
            }
            Message::SearchClear => {
                self.searches.set_query("");
                Task::none()
            }
            Message::Playback(psg) => {
                match psg {
                    PlaybackMessage::Volume(new) => {
                        self.config.volume = new;
                    }
                    PlaybackMessage::Speed(new) => {
                        self.config.speed = new;
                    }
                    PlaybackMessage::AutoNext(toggle) => {
                        self.config.auto_next = toggle;
                    }
                    PlaybackMessage::ToggleAutoNext => {
                        self.config.auto_next = !self.config.auto_next;
                    }
                }
                Task::none()
            }
            Message::Steps(ssg) => {
                match ssg {
                    StepMessage::Volume(new) => {
                        self.config.volume_change_amt = new;
                    }
                    StepMessage::Speed(new) => {
                        self.config.speed_change_amt = new;
                    }
                    StepMessage::Seek(new) => {
                        self.config.seek_change_amt = new;
                    }
                    StepMessage::SeekShift(new) => {
                        self.config.seek_shift_change_amt = new;
                    }
                }

                Task::none()
            }
            Message::Watch(wsg) => {
                let diff = 0.05;
                match wsg {
                    WatchMessage::IncrCompl => {
                        self.config.completion_point =
                            (self.config.completion_point + diff).min(1.0);
                    }
                    WatchMessage::DecrCompl => {
                        self.config.completion_point =
                            (self.config.completion_point - diff).max(0.0);
                    }
                    WatchMessage::IncrTime => {
                        self.config.completion_watch_time =
                            (self.config.completion_watch_time + diff).min(1.0);
                    }
                    WatchMessage::DecrTime => {
                        self.config.completion_watch_time =
                            (self.config.completion_watch_time - diff).max(0.0);
                    }
                }

                Task::none()
            }
            Message::Seeking(ssg) => {
                match ssg {
                    SeekingMessage::ThumbnailInterval(interval) => {
                        self.config.thumbnail_interval = interval;
                    }
                    SeekingMessage::IncrSpan => {
                        self.config.comment_span += 1;
                    }
                    SeekingMessage::DecrSpan => {
                        self.config.comment_span = self.config.comment_span.saturating_sub(1);
                    }
                }
                Task::none()
            }
            Message::VideoFilters(vsg) => {
                match vsg {
                    FilterMessage::Gamma(value) => {
                        self.config.filters.gamma = value;
                    }
                    FilterMessage::Hue(value) => {
                        self.config.filters.hue = value;
                    }
                    FilterMessage::Brightness(value) => {
                        self.config.filters.brightness = value;
                    }
                    FilterMessage::Contrast(value) => {
                        self.config.filters.contrast = value;
                    }
                    FilterMessage::Saturation(value) => {
                        self.config.filters.saturation = value;
                    }
                }

                Task::none()
            }
            Message::Subtitles(ssg) => {
                match ssg {
                    SubtitleMessage::Subtitles(show) => {
                        self.config.show_subtitles = show;
                    }
                    SubtitleMessage::ToggleSubtitles => {
                        self.config.show_subtitles = !self.config.show_subtitles;
                    }
                    SubtitleMessage::SubSizeIncr => {
                        self.config.subtitles.size = (self.config.subtitles.size + 1).min(60);
                    }
                    SubtitleMessage::SubSizeDecr => {
                        self.config.subtitles.size = (self.config.subtitles.size - 1).max(5);
                    }
                    SubtitleMessage::SubColor(color) => {
                        if let Ok(color) = color.parse::<Color>() {
                            self.config.subtitles.color = color;
                        }

                        self.text_color = color;
                    }
                    SubtitleMessage::SubBackground(color) => {
                        if let Ok(color) = color.parse::<Color>() {
                            self.config.subtitles.background_color = Color {
                                a: self.config.subtitles.background_color.a,
                                ..color
                            };
                        }

                        self.background_color = color;
                    }
                    SubtitleMessage::SubBackgroundAlpha(alpha) => {
                        self.config.subtitles.background_color = Color {
                            a: alpha,
                            ..self.config.subtitles.background_color
                        };
                    }
                    SubtitleMessage::Font(family) => {
                        self.config.subtitles.font = family.to_string();
                        self.subtitle_state.selected = Some(family);
                    }
                }

                Task::none()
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

    pub fn view(&self, theme: &Theme) -> impl Widget<Message> {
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
        } = &self.config;

        let playback = self
            .playback(*volume, *speed, *auto_next, theme)
            .map(Message::Playback);

        let steps = self
            .steps(
                *volume_change_amt,
                *speed_change_amt,
                *seek_change_amt,
                *seek_shift_change_amt,
                theme,
            )
            .map(Message::Steps);

        let watch = self
            .watch(*completion_point, *completion_watch_time, theme)
            .map(Message::Watch);

        let seeking = self
            .seeking(*thumbnail_interval, *comment_span, theme)
            .map(Message::Seeking);

        let filters = self.filters(filters, theme).map(Message::VideoFilters);

        let subtitles = self
            .subtitles(
                *show_subtitles,
                &self.subtitle_state,
                subtitles,
                &self.text_color,
                theme,
            )
            .map(Message::Subtitles);

        let content = column!(playback, steps, watch, seeking, filters, subtitles,)
            .width(Length::Fill.max(PAGE_WIDTH))
            .spacing(24);

        let content = center_x(content);

        scrollable(content)
            .height(Length::Fill)
            .spacing(SCROLL_SPACING)
            .id(self.scroll.id.clone())
            .on_scroll(Message::Scroll)
    }

    fn subtitles<'a>(
        &'a self,
        show_subtitles: bool,
        state: &'a FontState,
        subtitles: &'a SubtitleDescription,
        text_color: &'a str,
        theme: &Theme,
    ) -> Element<'a, SubtitleMessage> {
        let hits = self.searches.subtitles.hits();

        if hits.is_empty() {
            return void().boxed();
        }
        let color_width = 94.0;
        let dummy = {
            let sub = utils::draw_subtitles("An example subtitle", subtitles, 1.0);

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

            content.boxed()
        };

        let content = hits
            .into_iter()
            .filter_map(|hit| {
                match hit.index() {
                    0 => {
                        let label = segmented_label(SUBTITLES_STR, hit.ranges(0), None, theme);

                        let label = button(label)
                            .padding(0)
                            .on_press(SubtitleMessage::ToggleSubtitles)
                            .style(theme::button::text);

                        let toggle = toggler(show_subtitles).on_toggle(SubtitleMessage::Subtitles);

                        let content =
                            row!(label, space::horizontal(), toggle).align_y(Vertical::Center);

                        Some(content.boxed())
                    }
                    1 => {
                        let label = segmented_label(FONT_STR, hit.ranges(0), None, theme);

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

                        let content = row!(
                            label,
                            space::horizontal(),
                            row!(selection, size).spacing(12).align_y(Vertical::Center)
                        )
                        .align_y(Vertical::Center);

                        Some(content.boxed())
                    }
                    2 => {
                        use iced::color;
                        let label = segmented_label(TEXT_STR, hit.ranges(0), None, theme);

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

                        let content =
                            row!(label, space::horizontal(), input).align_y(Vertical::Center);

                        Some(content.boxed())
                    }
                    3 => {
                        use iced::color;
                        let label = segmented_label(BACKGROUND_STR, hit.ranges(0), None, theme);

                        let samples = sample_colors(
                            [color!(0xf2f2f2), color!(0x000)],
                            SubtitleMessage::SubBackground,
                            Some(subtitles.background_color),
                        );

                        let content =
                            row!(label, space::horizontal(), samples).align_y(Vertical::Center);

                        Some(content.boxed())
                    }
                    4 => {
                        let label = segmented_label(OPACITY_STR, hit.ranges(0), None, theme);

                        let slider = slider(
                            0.0..=1.0,
                            subtitles.background_color.a,
                            SubtitleMessage::SubBackgroundAlpha,
                        )
                        .step(0.01)
                        .shift_step(0.05)
                        .width(SLIDER_WIDTH);

                        let value = sized_medium(
                            format!("{:.0}%", subtitles.background_color.a * 100.0),
                            H7,
                        )
                        .width(24);

                        let slider = row!(slider, value)
                            .spacing(SLIDER_SPACING)
                            .align_y(Vertical::Center);

                        let content =
                            row!(label, space::horizontal(), slider).align_y(Vertical::Center);

                        Some(content.boxed())
                    }
                    _ => None,
                }
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column([dummy]).extend(content).spacing(SECTION_SPACING);

        section("Subtitles", content)
    }

    fn filters<'a>(&'a self, filters: &VideoFilters, theme: &Theme) -> Element<'a, FilterMessage> {
        let hits = self.searches.picture.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let content = hits
            .into_iter()
            .filter_map(|hit| match hit.index() {
                0 => {
                    let label = segmented_label(BRIGHTNESS_STR, hit.ranges(0), None, theme);

                    let brightness = filter_slider(
                        label,
                        -1.0..=1.0,
                        filters.brightness,
                        FilterMessage::Brightness,
                    );

                    Some(brightness.boxed())
                }
                1 => {
                    let label = segmented_label(CONTRAST_STR, hit.ranges(0), None, theme);
                    let contrast =
                        filter_slider(label, 0.0..=2.0, filters.contrast, FilterMessage::Contrast);

                    Some(contrast.boxed())
                }
                2 => {
                    let label = segmented_label(SATURATION_STR, hit.ranges(0), None, theme);
                    let saturation = filter_slider(
                        label,
                        0.0..=2.0,
                        filters.saturation,
                        FilterMessage::Saturation,
                    );

                    Some(saturation.boxed())
                }
                3 => {
                    let label = segmented_label(HUE_STR, hit.ranges(0), None, theme);
                    let hue = filter_slider(label, -1.0..=1.0, filters.hue, FilterMessage::Hue);
                    Some(hue.boxed())
                }
                4 => {
                    let label = segmented_label(GAMMA_STR, hit.ranges(0), None, theme);
                    let gamma =
                        filter_slider(label, 0.0..=2.0, filters.gamma, FilterMessage::Gamma);

                    Some(gamma.boxed())
                }
                _ => None,
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column(content).spacing(SECTION_SPACING);

        section("Picture", content)
    }

    fn seeking<'a>(
        &'a self,
        thumbnail_interval: u32,
        comment_span: u64,
        theme: &Theme,
    ) -> Element<'a, SeekingMessage> {
        let hits = self.searches.seek.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let content = hits
            .into_iter()
            .filter_map(|hit| match hit.index() {
                0 => {
                    let label = segmented_label(
                        THUMBNAILS_STR,
                        hit.ranges(0),
                        Some((THUMBNAILS_STR_DESC, hit.ranges(1))),
                        theme,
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

                    let content =
                        row!(label, space::horizontal(), thumbnail).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                1 => {
                    let label = segmented_label(
                        COMMENTS_STR,
                        hit.ranges(0),
                        Some((COMMENTS_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let amt = format!("{comment_span}s");

                    let input =
                        input_actions(amt, SeekingMessage::DecrSpan, SeekingMessage::IncrSpan);

                    let content = row!(label, space::horizontal(), input).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                _ => None,
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column(content).spacing(SECTION_SPACING);

        section("Seek bar & comments", content)
    }

    fn watch<'a>(
        &'a self,
        completion_point: f64,
        completion_watch_time: f64,
        theme: &Theme,
    ) -> Element<'a, WatchMessage> {
        let hits = self.searches.watched.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let content = hits
            .into_iter()
            .filter_map(|hit| match hit.index() {
                0 => {
                    let label = segmented_label(
                        WATCHED_STR,
                        hit.ranges(0),
                        Some((WATCHED_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let amt = format!("{:.0}%", completion_point * 100.0);

                    let input =
                        input_actions(amt, WatchMessage::DecrCompl, WatchMessage::IncrCompl);

                    let content = row!(label, space::horizontal(), input).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                1 => {
                    let label = segmented_label(
                        COMPLETION_STR,
                        hit.ranges(0),
                        Some((COMPLETION_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let amt = format!("{:.0}", completion_watch_time * 100.0);

                    let input = input_actions(amt, WatchMessage::DecrTime, WatchMessage::IncrTime);

                    let content = row!(label, space::horizontal(), input).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                _ => None,
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column(content).spacing(SECTION_SPACING);

        section("Watched status", content)
    }

    fn steps<'a>(
        &'a self,
        volume_change_amt: f64,
        speed_change_amt: f64,
        seek_change_amt: f64,
        seek_shift_change_amt: f64,
        theme: &Theme,
    ) -> Element<'a, StepMessage> {
        let hits = self.searches.steps.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let content = hits
            .into_iter()
            .filter_map(|hit| match hit.index() {
                0 => {
                    let label = segmented_label(
                        VOLUME_STEP_STR,
                        hit.ranges(0),
                        Some((VOLUME_STEP_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let options = [0.01, 0.02, 0.05, 0.1].into_iter().map(|value| {
                        (
                            format!("{:.0}%", value * 100.0),
                            StepMessage::Volume(value),
                            value == volume_change_amt,
                        )
                    });

                    let volume = segmented(options);

                    let content =
                        row!(label, space::horizontal(), volume).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                1 => {
                    let label = segmented_label(
                        SPEED_STEP_STR,
                        hit.ranges(0),
                        Some((SPEED_STEP_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let options = [0.05, 0.1, 0.25]
                        .into_iter()
                        .map(|value| (value, StepMessage::Seek(value), speed_change_amt == value));

                    let speed = segmented(options);

                    let content = row!(label, space::horizontal(), speed).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                2 => {
                    let label = segmented_label(
                        SEEK_STEP_STR,
                        hit.ranges(0),
                        Some((SEEK_STEP_STR_DESC, hit.ranges(1))),
                        theme,
                    );

                    let options = [
                        ("5s", StepMessage::Seek(5.0), seek_change_amt == 5.0),
                        ("10s", StepMessage::Seek(10.0), seek_change_amt == 10.0),
                        ("15s", StepMessage::Seek(15.0), seek_change_amt == 15.0),
                        ("30s", StepMessage::Seek(30.0), seek_change_amt == 30.0),
                    ];
                    let seek = segmented(options);

                    let content = row!(label, space::horizontal(), seek).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                3 => {
                    let label = segmented_label(
                        LONG_STEP_STR,
                        hit.ranges(0),
                        Some((LONG_STEP_STR_DESC, hit.ranges(1))),
                        theme,
                    );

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

                    let content = row!(label, space::horizontal(), seek).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                _ => None,
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column(content).spacing(SECTION_SPACING);

        section("Keyboard steps", content)
    }

    fn playback<'a>(
        &'a self,
        volume: f64,
        speed: f64,
        auto_next: bool,
        theme: &Theme,
    ) -> Element<'a, PlaybackMessage> {
        let hits = self.searches.playback.hits();

        if hits.is_empty() {
            return void().boxed();
        }

        let content = hits
            .into_iter()
            .filter_map(|hit| match hit.index() {
                0 => {
                    let label = segmented_label(
                        NEXT_STR,
                        hit.ranges(0),
                        Some((NEXT_STR_DESC, hit.ranges(1))),
                        theme,
                    );
                    let label = button(label)
                        .padding(0)
                        .on_press(PlaybackMessage::ToggleAutoNext)
                        .style(theme::button::text);

                    let toggle = toggler(auto_next).on_toggle(PlaybackMessage::AutoNext);

                    let content =
                        row!(label, space::horizontal(), toggle).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                1 => {
                    let label = segmented_label(VOLUME_STR, hit.ranges(0), None, theme);

                    let value = sized_medium(format!("{:.0}%", volume * 100.0), TEXT_SIZE / RATIO)
                        .width(24);
                    let volume = slider(0.0..=1.0, volume, PlaybackMessage::Volume)
                        .step(0.05)
                        .shift_step(0.1)
                        .width(SLIDER_WIDTH);

                    let volume = row!(volume, value)
                        .align_y(Vertical::Center)
                        .spacing(SLIDER_SPACING);

                    let content =
                        row!(label, space::horizontal(), volume).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                2 => {
                    let label = segmented_label(SPEED_STR, hit.ranges(0), None, theme);

                    let options = [0.75, 1.0, 1.25, 1.5, 2.0]
                        .into_iter()
                        .map(|value| (value, PlaybackMessage::Speed(value), speed == value));

                    let speed = segmented(options);

                    let content = row!(label, space::horizontal(), speed).align_y(Vertical::Center);

                    Some(content.boxed())
                }
                _ => None,
            })
            .flat_map(|content| [horizontal_rule().boxed(), content])
            .skip(1);

        let content = column(content).spacing(SECTION_SPACING);

        section("Playback", content)
    }

    pub fn top(&self) -> impl Widget<Message> {
        let header = h6("Player");

        let search = search_input(
            self.searches.playback.query(),
            Message::Search,
            Message::SearchClear,
            self.search_id.clone(),
        );

        row!(header, space::horizontal(), search).align_y(Vertical::Center)
    }

    pub fn save(self) -> VideoSettings {
        self.config
    }
}

fn filter_slider<'a, Message: 'a + Clone>(
    label: impl Widget<Message> + 'a,
    range: std::ops::RangeInclusive<f64>,
    value: f64,
    on_change: impl Fn(f64) -> Message + 'a,
) -> impl Widget<Message> + 'a {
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

fn sample_colors<'a, Message: 'a + Clone>(
    samples: impl IntoIterator<Item = iced::Color>,
    on_press: impl Fn(String) -> Message + 'a,
    current: Option<Color>,
) -> impl Widget<Message> + 'a {
    crate::utils::sample_colors(samples, on_press, current, 24)
}
