use crate::theme::{self, Theme};
use crate::utils::empty;
use crate::utils::icons::*;
use crate::utils::typo::*;
use devutils::collage;
use devutils::image_ops::sample_complement;
use iced::{
    Color, ContentFit, Length, Task,
    alignment::{Horizontal, Vertical},
    animation::{Animation, Easing},
    mouse,
    time::{Duration, Instant},
    widget::{
        self, button, center, column, container, image,
        image::{Allocation, Handle},
        mouse_area, responsive, row, sensor, space, stack, text,
    },
};
use registry::models::{self, Collection, CollectionId, Media};
use std::sync::LazyLock;
use widgets::marquee;
pub mod pages;
use crate::{Element, Widget};

pub static DEFAULT_POSTER: LazyLock<Option<Handle>> =
    LazyLock::new(|| devutils::image_ops::default_poster().map(to_handle));
const SELECTED_WIDTH: f32 = 2.0;
pub const CARD_HEIGHT: f32 = 450.0;
pub const CARD_WIDTH: f32 = CARD_HEIGHT * 2.0 / 3.0;
pub const LIST_HEIGHT: f32 = 150.0;
pub const LIST_WIDTH: f32 = LIST_HEIGHT * 5.5 / 10.0;
pub const IMAGE_RADIUS: f32 = 7.0;

pub fn duration<'a, Message: 'a>(duration: String) -> impl Widget<Message> + 'a {
    let duration = sized_medium(duration, H8);
    let icon = icon(HOURGLASS).size(H8);

    row!(icon, duration).align_y(Vertical::Center).spacing(1.0)
}

pub fn ratings<'a, Message: 'a>(rating: Option<f32>, show_text: bool) -> Element<'a, Message> {
    let size = H7;

    let rating = match rating {
        Some(value) => {
            let rating = (value * 10.0).round() / 10.0;

            let stars = (rating.trunc() as u8).clamp(0, 5);
            let rem = 5 - stars;
            let frac = rating.fract() >= 0.5;
            let unstars = if frac { rem.saturating_sub(1) } else { rem };
            let frac = rem - unstars;

            let stars = (0..stars).map(|_| icon(STAR).size(size).style(theme::text::ps));
            let frac = (0..frac).map(|_| icon(HALF_STAR).size(size).style(theme::text::ps));
            let unstars = (0..unstars).map(|_| icon(UNSTAR).size(size).style(theme::text::ps));

            let ratings = row(stars.chain(frac).chain(unstars))
                .spacing(2.0)
                .align_y(Vertical::Center);

            let ratings = if show_text {
                let text = sized_medium(format!("{rating:.1}"), H8)
                    .style(theme::text::ps)
                    .line_height(1.0);
                row!(text, ratings)
            } else {
                row!(ratings)
            }
            .align_y(Vertical::Center)
            .spacing(6.0);

            ratings.boxed()
        }
        None => sized_medium("Unrated", size).style(theme::text::bw).boxed(),
    };

    container(rating).width(80).boxed()
}

pub fn ratings_short<'a, Message: 'a>(rating: Option<f32>) -> Element<'a, Message> {
    match rating.filter(|r| *r > 0.0) {
        Some(rating) => {
            let rating = (rating * 10.0).round() / 10.0;
            row!(
                icon(STAR).size(H7).style(theme::text::ps),
                sized_medium(format!("{rating:.1}"), H8),
            )
            .align_y(Vertical::Center)
            .spacing(3.0)
            .boxed()
        }
        None => sized_medium("Unrated", H8).style(theme::text::nw).boxed(),
    }
}

fn progress_icon(progress: f32) -> char {
    match progress {
        ..0.15 => PROGRESS_10,
        0.15..0.3 => PROGRESS_20,
        0.3..0.5 => PROGRESS_40,
        0.5..0.7 => PROGRESS_60,
        0.7..0.85 => PROGRESS_80,
        x if x < 1.0 => PROGRESS_90,
        _ => PROGRESS_100,
    }
}

fn status_progress<'a, Message: 'a>(
    status: models::media::Status,
    progress: f32,
    color: Option<Color>,
    primary: bool,
) -> impl Widget<Message> + 'a {
    let (value_icon, value) = match status {
        models::media::Status::Archived => (ARCHIVED, medium("Archived")),
        _ => {
            let value = (progress * 1000.0).round() / 10.0;
            (progress_icon(progress), mono_bold(format!("{value}%")))
        }
    };

    let text = value.size(H8).style(move |theme: &Theme| {
        if color.is_some() {
            text::Style {
                color,
                selection: None,
            }
        } else {
            text::Style {
                color: if primary {
                    Some(theme.schema().primary.strong.text)
                } else {
                    None
                },
                selection: None,
            }
        }
    });

    let icon = icon(value_icon).size(H6).style(move |theme: &Theme| {
        if color.is_some() {
            text::Style {
                color,
                selection: None,
            }
        } else {
            text::Style {
                color: if primary {
                    Some(theme.schema().primary.strong.text)
                } else {
                    None
                },
                selection: None,
            }
        }
    });

    row([icon, text]).spacing(3.0).align_y(Vertical::Center)
}

pub fn add_labelled<'a, T, Message: 'a + Clone>(
    id: T,
    on_press: impl Fn(T) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let icon = icon(BOOKMARK).size(P);

    let label = sized_medium("Add to collection", H8);

    mouse_area(row!(icon, label).align_y(Vertical::Center).spacing(6.0))
        .interaction(mouse::Interaction::Pointer)
        .on_press((on_press)(id))
}

pub fn synopsis<'a, Message: 'a>(synopsis: &'a str) -> Element<'a, Message> {
    container(regular(synopsis).ellipsis(text::Ellipsis::End))
        .clip(true)
        .height(Length::Fit.max(44.0))
        .boxed()
}

pub fn float<'a, Message: 'a>(
    content: impl Widget<Message> + 'a,
    interpolation: f32,
    color: Option<Color>,
) -> widget::Float<'a, impl Widget<Message>, Theme> {
    use iced::{Color, Shadow};

    let blur_radius = interpolation * 20.0;
    let scale = 1.0 + (0.05 * interpolation);
    let color = color.unwrap_or(Color::BLACK).scale_alpha(interpolation);

    widget::float(content)
        .scale(scale)
        // .translate(move |bounds, viewport| {
        //     bounds.zoom(1.05).offset(&viewport.shrink(5)) * interpolation
        // })
        .style(move |_theme| widget::float::Style {
            shadow: Shadow {
                color,
                blur_radius,
                ..Shadow::default()
            },
            shadow_border_radius: IMAGE_RADIUS.into(),
        })
}

#[derive(Debug, Clone)]
pub enum ThumbnailTaskKind {
    Samples { main: Color, accent: Color },
    Image(Result<Allocation, image::Error>),
}

#[derive(Debug, Clone)]
pub enum Image {
    Ready {
        allocation: Allocation,
    },
    Shown {
        allocation: Allocation,
        fade_in: Animation<bool>,
    },
    Loading(bool),
    Default,
}

impl Image {
    pub fn load(image: Option<&models::image::Image>) -> (Self, Task<ThumbnailTaskKind>) {
        match image {
            Some(poster) => {
                let path = poster.path.display().to_string();

                let sample = if poster.main.is_none() {
                    Task::future(async move {
                        sample_complement(&path).map(|(a, b)| (to_color(a), to_color(b)))
                    })
                    .and_then(move |(main, accent)| {
                        Task::done(ThumbnailTaskKind::Samples { main, accent })
                    })
                } else {
                    Task::none()
                };

                let images = image::allocate(poster.path.clone()).map(ThumbnailTaskKind::Image);

                (Self::Loading(false), Task::batch([sample, images]))
            }
            None => (Self::Default, Task::none()),
        }
    }

    pub fn fade_in(&mut self, shown: bool, now: Instant) {
        match std::mem::replace(self, Self::Loading(shown)) {
            Image::Shown { allocation, .. } if !shown => {
                //
                *self = Image::Ready { allocation }
            }
            Image::Ready { allocation } if shown => {
                *self = Image::Shown {
                    allocation,
                    fade_in: fade_in(now),
                }
            }
            Image::Loading(_) => *self = Image::Loading(shown),
            img => {
                *self = img;
            }
        }
    }

    pub fn handle(&self) -> Option<image::Handle> {
        match self {
            Self::Shown { allocation, .. } | Self::Ready { allocation } => {
                Some(allocation.handle().clone())
            }
            Self::Default | Self::Loading(_) => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CollectionTask {
    pub id: CollectionId,
    pub kind: CollectionTaskKind,
}

#[derive(Debug, Clone)]
pub enum CollectionTaskKind {
    Image(Result<Allocation, image::Error>),
}

#[derive(Debug, Clone)]
pub struct CollectionThumbnail {
    collage: Image,
    pub collection: Collection,
}

impl CollectionThumbnail {
    pub const HEIGHT: u32 = 200;
    pub const WIDTH: u32 = Self::HEIGHT;

    pub const CARD_HEIGHT: f32 = CARD_HEIGHT * 0.85;
    pub const CARD_WIDTH: f32 = Self::CARD_HEIGHT * 0.85;

    pub fn new(collection: Collection) -> (Self, Task<CollectionTask>) {
        let id = collection.id;
        let paths = collection
            .posters
            .clone()
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();

        let (task, collage) = if paths.is_empty() {
            (Task::none(), Image::Default)
        } else {
            let task = Task::future(async move { collage(paths, Self::WIDTH, Self::HEIGHT) })
                .and_then(move |collage| {
                    image::allocate(to_handle(collage)).map(move |res| CollectionTask {
                        id,
                        kind: CollectionTaskKind::Image(res),
                    })
                });

            let collage = Image::Loading(false);

            (task, collage)
        };

        (
            Self {
                collage,
                collection,
            },
            task,
        )
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        match &self.collage {
            Image::Shown { fade_in, .. } => fade_in.is_animating(now),
            _ => false,
        }
    }

    pub fn task(&mut self, task: CollectionTaskKind, now: Instant) {
        match task {
            CollectionTaskKind::Image(Ok(allocation)) => {
                self.collage = Image::Shown {
                    allocation,
                    fade_in: fade_in(now),
                };
            }
            CollectionTaskKind::Image(Err(error)) => {
                tracing::error!("Thumbnail poster allocation error: \n{error}");
            }
        }
    }

    pub fn collage<'a, Message: 'a>(&'a self, now: Instant) -> impl Widget<Message> + 'a {
        let width = Self::WIDTH;
        let height = Self::HEIGHT;
        match &self.collage {
            Image::Loading(_) => skeleton(width, height),
            Image::Default => self.default(width, height),
            Image::Ready { allocation } => image(allocation.handle())
                .border_radius(IMAGE_RADIUS)
                .height(height)
                .width(width)
                .content_fit(ContentFit::Contain)
                .boxed(),
            Image::Shown {
                allocation,
                fade_in,
            } => image(allocation.handle())
                .border_radius(IMAGE_RADIUS)
                .height(height)
                .width(width)
                .content_fit(ContentFit::Contain)
                .opacity(fade_in.interpolate(0.0, 1.0, now))
                .scale(fade_in.interpolate(1.2, 1.0, now))
                .boxed(),
        }
    }

    fn default<'a, Message: 'a>(
        &'a self,
        width: impl Into<Length>,
        height: impl Into<Length>,
    ) -> Element<'a, Message> {
        let icon = icon(Icon::new(self.collection.icon).unicode())
            .size(H1 * 2.5)
            .style(theme::text::bw);
        let text = sized_medium("No items yet", P).style(theme::text::bw);

        let content = column!(icon, text).spacing(8).align_x(Horizontal::Center);

        center(content)
            .height(height)
            .width(width)
            .style(move |theme| {
                let default = theme::container::dark(theme);
                let border = default.border.rounded(IMAGE_RADIUS);

                container::Style { border, ..default }
            })
            .boxed()
    }

    pub fn view<'a, Message: 'a + Clone>(
        &'a self,
        on_select: impl Fn(CollectionId) -> Message + 'a,
        now: Instant,
    ) -> impl Widget<Message> + 'a {
        let padding = [3, 6];

        let name = {
            let title = marquee(&self.collection.name).size(P).font(medium_font());

            container(title)
                .padding(padding)
                .height(Length::Fit.max(35.0))
                .clip(true)
        };

        let width = Self::CARD_WIDTH;
        let height = Length::Fill;

        let img = match &self.collage {
            Image::Ready { allocation } => image(allocation.handle())
                .border_radius(IMAGE_RADIUS)
                .width(width)
                .height(height)
                .content_fit(ContentFit::Fill)
                .boxed(),
            Image::Shown {
                allocation,
                fade_in,
            } => image(allocation.handle())
                .border_radius(IMAGE_RADIUS)
                .width(width)
                .height(height)
                .content_fit(ContentFit::Fill)
                .opacity(fade_in.interpolate(0.0, 1.0, now))
                .scale(fade_in.interpolate(1.2, 1.0, now))
                .boxed(),
            Image::Loading(_) => skeleton(width, height),
            Image::Default => self.default(width, height),
        };

        let width = Self::CARD_WIDTH;
        let height = Self::CARD_HEIGHT;

        let img = container(img).width(width);

        let content = column!(img, name).width(width).height(height).spacing(8);

        let content = button(content)
            .padding(10)
            .style(theme::button::subtle_inv)
            .on_press((on_select)(self.collection.id));

        content
    }
}

fn skeleton<'a, Message: 'a>(
    width: impl Into<Length>,
    height: impl Into<Length>,
) -> Element<'a, Message> {
    container(empty())
        .width(width)
        .height(height)
        .style(|theme: &Theme| {
            use iced::{gradient, theme::palette::lighten};
            let border = theme::container::dark(theme).border.rounded(IMAGE_RADIUS);
            let schema = theme.schema();

            let base = schema.background.weak.color;

            let gradient = gradient::Linear::new(std::f32::consts::FRAC_PI_4)
                .add_stop(0.0, base)
                .add_stop(0.35, lighten(base, 0.04))
                .add_stop(0.5, lighten(base, 0.09))
                .add_stop(0.65, lighten(base, 0.04))
                .add_stop(1.0, base);

            container::Style {
                background: Some(gradient.into()),
                border,
                ..Default::default()
            }
        })
        .boxed()
}

pub fn to_color(color: devutils::Color) -> Color {
    Color::from_rgba8(color.0, color.1, color.2, color.3)
}

fn to_handle(img: devutils::Image) -> Handle {
    Handle::from_rgba(img.width, img.height, bytes::Bytes::from(img.bytes))
}

pub fn fade_in(now: Instant) -> Animation<bool> {
    Animation::new(false)
        .duration(Duration::from_millis(250))
        .easing(Easing::EaseInOut)
        .go(true, now)
}

pub struct Card<'a, T, Message> {
    pub sample_color: Option<Color>,
    pub image_zoom: f32,
    pub selected: bool,
    pub item: T,
    pub poster: &'a Image,
    pub title: Element<'a, Message>,
    pub details: Option<Element<'a, Message>>,
    pub overlay: Option<Element<'a, Message>>,
    pub float_anim: Option<&'a Animation<bool>>,
}

impl<'a, T: Copy, Message: 'a + Clone> Card<'a, T, Message> {
    pub fn view(
        self,
        now: Instant,
        width: impl Into<Length>,
        height: impl Into<Length>,
        on_select: impl Fn(T) -> Option<Message> + 'a,
        on_hover: impl Fn(T, bool) -> Message + 'a,
        on_show: impl Fn(T, bool) -> Message + 'a,
    ) -> impl Widget<Message> + 'a {
        let width = width.into();
        let height = height.into();

        let overlay = self.overlay.unwrap_or(empty());

        let details = match self.details {
            Some(details) => {
                column!(self.title, details)
            }
            None => {
                column!(self.title)
            }
        }
        .width(Length::Fill)
        .spacing(4.0)
        .padding([4, 6]);

        let img = card_poster_helper(self.poster, 1.0 + (self.image_zoom * 0.05), now);

        let scrim = card_scrim();

        let content = stack![img, scrim, overlay]
            .width(width)
            .height(Length::Fill);

        let selected = self.selected;
        let content = container(column!(content, details))
            .padding(4)
            .width(width)
            .height(height)
            .style(move |theme| {
                let default = theme::container::bb(theme);
                let border = default.border.rounded(IMAGE_RADIUS);

                let border = if selected {
                    border
                        .width(SELECTED_WIDTH)
                        .color(theme.schema().primary.strong.color)
                } else {
                    border
                };

                container::Style { border, ..default }
            });

        let content = match self.float_anim {
            Some(float_anim) => {
                let interpolation = float_anim.interpolate(0.0, 1.0, now);
                float(content, interpolation, self.sample_color).boxed()
            }
            None => content.boxed(),
        };

        let content = mouse_area(content)
            .on_exit((on_hover)(self.item, false))
            .on_enter((on_hover)(self.item, true));

        let content = match (on_select)(self.item) {
            Some(message) => content
                .on_press(message)
                .interaction(mouse::Interaction::Pointer),
            None => content,
        };

        let content = item_sensor(
            content,
            (on_show)(self.item, true),
            (on_show)(self.item, false),
        );

        content
    }
}

#[allow(clippy::too_many_arguments)]
pub fn card_overlay<'a, Message: 'a + Clone, T: Media>(
    media: &'a T,
    on_add: impl Fn(T::Id) -> Message + 'a,
    on_play: impl Fn(T::Id) -> Message + 'a,
    on_select: impl Fn(T::Id) -> Option<Message> + 'a,
    on_hover: impl Fn(T::Id, bool) -> Message + 'a,
    sample_color: Option<Color>,
    sample_text: Option<Color>,
    icon_inter: f32,
    unique: text::Text<'a, Theme>,
) -> Element<'a, Message> {
    let padding = [3, 6];
    let progress = media.progress();
    let archived = matches!(media.status(), models::media::Status::Archived);

    fn pill<'a, Message: 'a>(content: impl Widget<Message> + 'a) -> impl Widget<Message> {
        container(content).padding([2, 8]).style(|theme| {
            let base = theme::container::text_slate(theme);

            container::Style {
                background: base.background.map(|b| b.scale_alpha(0.75)),
                border: base.border.rounded(4.0),
                ..base
            }
        })
    }

    let top = {
        let size = H8;
        let badge = if archived {
            Some(pill(
                row!(icon(ARCHIVED).size(size), sized_medium("Archived", size))
                    .spacing(4)
                    .align_y(Vertical::Center),
            ))
        } else if progress >= 0.98 {
            Some(pill(
                row!(icon(CHECK).size(size), sized_medium("Watched", size))
                    .spacing(4)
                    .align_y(Vertical::Center),
            ))
        } else {
            None
        };

        let add = mouse_area(pill(icon(ADD).size(P))).on_press((on_add)(media.id()));

        container(
            row!(badge, space::horizontal(), add)
                .padding(padding)
                .width(Length::Fill)
                .align_y(Vertical::Center),
        )
    };

    let bottom = {
        let bar = (!archived && media.in_progress()).then(|| {
            container(widget::progress_bar(0.0..=1.0, progress).girth(3))
                .padding([0.0, IMAGE_RADIUS])
        });

        let first = row!(space::horizontal(), unique.style(theme::text::slate))
            .align_y(Vertical::Center)
            .padding(padding);

        column!(first, bar).spacing(2)
    };

    let play = {
        responsive(move |parent| {
            let main = parent.width.min(parent.height);
            let size = (main * 0.25).max(45.0);

            let play = icon(PLAY).size(size).style(move |_| {
                let color = sample_text.unwrap_or(Color::WHITE).scale_alpha(icon_inter);
                text::Style {
                    color: Some(color),
                    selection: None,
                }
            });

            let play = container(play)
                .width(size * 1.25)
                .height(size * 1.25)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .style(move |_| {
                    let default = container::background(sample_color.unwrap_or(Color::BLACK));
                    let background = default
                        .background
                        .map(|background| background.scale_alpha(icon_inter));
                    let border = default.border.rounded(size * 2.0);

                    container::Style {
                        border,
                        background,
                        ..default
                    }
                });

            let play = mouse_area(play)
                .on_enter((on_hover)(media.id(), true))
                .on_press((on_play)(media.id()));

            row!(space::horizontal(), play, space::horizontal())
                .height(Length::FillPortion(2))
                .width(Length::Fill)
                .align_y(Vertical::Center)
        })
    };

    let content = mouse_area(
        column!(top, play, bottom)
            .width(Length::Fill)
            .height(Length::Fill),
    );

    match (on_select)(media.id()) {
        Some(message) => content.on_press(message),
        None => content,
    }
    .boxed()
}

pub fn card_title<'a, Message: 'a>(title: &'a str, hovered: bool) -> Element<'a, Message> {
    let title = marquee(title).size(P).font(medium_font()).toggle(hovered);
    container(title)
        .height(Length::Fit.max(20.0))
        .clip(true)
        .boxed()
}

pub fn card_details<'a, Message: 'a>(
    rating: Option<f32>,
    release: Option<String>,
) -> Element<'a, Message> {
    let ratings = ratings_short(rating);
    let release = release.map(|release| sized_medium(release, H8));

    row!(ratings, space::horizontal(), release)
        .width(Length::Fill)
        .align_y(Vertical::Center)
        .boxed()
}

pub fn card_poster_helper<'a, Message: 'a>(
    poster: &'a Image,
    scale: f32,
    now: Instant,
) -> impl Widget<Message> + 'a {
    let scale = if matches!(poster, Image::Ready { .. }) {
        scale
    } else {
        1.0
    };

    let view = move |handle: &Handle| {
        image(handle)
            .border_radius(IMAGE_RADIUS)
            .width(Length::Fill)
            .height(Length::Fill)
            .scale(scale)
            .content_fit(ContentFit::Fill)
    };

    match poster {
        Image::Ready { allocation } => view(allocation.handle()).boxed(),
        Image::Shown {
            allocation,
            fade_in,
        } => view(allocation.handle())
            .opacity(fade_in.interpolate(0.0, 1.0, now))
            .scale(scale * fade_in.interpolate(1.15, 1.0, now))
            .boxed(),
        Image::Loading(_) => skeleton(Length::Fill, Length::Fill),
        Image::Default => match DEFAULT_POSTER.as_ref() {
            Some(handle) => view(handle).boxed(),
            _ => skeleton(Length::Fill, Length::Fill),
        },
    }
}

pub fn card_scrim<'a, Message: 'a>() -> impl Widget<Message> + 'a {
    use iced::{Color, gradient::Linear};

    let fade = container(space())
        .width(Length::Fill)
        .height(Length::FillPortion(2))
        .style(|_| {
            let gradient = Linear::new(0.0)
                .add_stop(0.0, Color::BLACK.scale_alpha(0.75))
                .add_stop(0.2, Color::BLACK.scale_alpha(0.5))
                .add_stop(0.4, Color::BLACK.scale_alpha(0.25))
                .add_stop(1.0, Color::TRANSPARENT);

            container::Style {
                background: Some(gradient.into()),
                ..Default::default()
            }
        });

    column![space::vertical().height(Length::FillPortion(4)), fade]
        .width(Length::Fill)
        .height(Length::Fill)
}

pub struct List<'a, T, Message> {
    pub selected: bool,
    pub poster: &'a Image,
    pub item: T,
    pub title: Element<'a, Message>,
    pub ratings: Option<Element<'a, Message>>,
    pub synopsis: Option<Element<'a, Message>>,
    pub bottom: Option<Element<'a, Message>>,
    pub overlay: Option<Element<'a, Message>>,
}

impl<'a, T: Copy, Message: 'a + Clone> List<'a, T, Message> {
    pub fn view(
        self,
        now: Instant,
        on_select: impl Fn(T) -> Message + 'a,
        on_hover: impl Fn(T, bool) -> Message + 'a,
        on_show: impl Fn(T, bool) -> Message + 'a,
        on_play: impl Fn(T) -> Message + 'a,
    ) -> impl Widget<Message> + 'a {
        let details = row!(
            column!(
                self.title,
                self.ratings.unwrap_or_else(empty),
                self.synopsis.unwrap_or_else(empty),
                self.bottom.unwrap_or_else(empty)
            )
            .spacing(10)
        )
        .height(Length::Fill)
        .align_y(Vertical::Center);

        let details = container(details)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([5, 10]);

        let img = container(card_poster_helper(self.poster, 1.0, now)).width(LIST_WIDTH * 1.75);
        let img = mouse_area(img)
            .interaction(iced::mouse::Interaction::Pointer)
            .on_press((on_play)(self.item));

        let img = match self.overlay {
            Some(overlay) => stack![img, overlay].boxed(),
            None => img.boxed(),
        };

        let content = row!(img, details)
            .align_y(Vertical::Center)
            .height(LIST_HEIGHT);

        let selected = self.selected;
        let content = button(content)
            .padding(10)
            .style(move |theme, status| {
                let default = theme::button::subtle_inv(theme, status);
                let border = default.border;
                let border = if selected {
                    border
                        .width(SELECTED_WIDTH)
                        .color(theme.schema().primary.strong.color)
                } else {
                    border
                };

                button::Style { border, ..default }
            })
            .on_press((on_select)(self.item));

        let content = mouse_area(content)
            .on_exit((on_hover)(self.item, false))
            .on_enter((on_hover)(self.item, true));

        let content = item_sensor(
            content,
            (on_show)(self.item, true),
            (on_show)(self.item, false),
        );

        content
    }
}

pub fn list_overlay<'a, Message: 'a + Clone>(
    sample_color: Option<Color>,
    sample_text: Option<Color>,
    icon_inter: f32,
) -> Element<'a, Message> {
    responsive(move |parent| {
        let main = parent.width.min(parent.height);
        let size = (main * 0.25).max(45.0);

        let play = icon(PLAY).size(size).style(move |_| {
            let color = sample_text.unwrap_or(Color::WHITE).scale_alpha(icon_inter);
            text::Style {
                color: Some(color),
                selection: None,
            }
        });

        let play = container(play)
            .width(size * 1.25)
            .height(size * 1.25)
            .align_x(Horizontal::Center)
            .align_y(Vertical::Center)
            .style(move |_| {
                let default = container::background(sample_color.unwrap_or(Color::BLACK));
                let background = default
                    .background
                    .map(|background| background.scale_alpha(icon_inter));
                let border = default.border.rounded(size * 2.0);

                container::Style {
                    border,
                    background,
                    ..default
                }
            });

        row!(space::horizontal(), play, space::horizontal())
            .height(Length::FillPortion(2))
            .width(Length::Fill)
            .align_y(Vertical::Center)
    })
    .boxed()

    // let play = icon(PLAY)
    //     .size(size)
    //     .align_x(Horizontal::Center)
    //     .height(size)
    //     .style(move |_| {
    //         let color = Color::WHITE.scale_alpha(icon_inter);
    //         text::Style { color: Some(color) }
    //     });

    // let play = center(play)
    //     .width(icon_inter * size)
    //     .height(icon_inter * size)
    //     .style(move |theme| {
    //         let default = styles::container::dark(theme);
    //         let background = default
    //             .background
    //             .map(|background| background.scale_alpha(icon_inter));
    //         let border = default.border.rounded(IMAGE_RADIUS);
    //
    //         container::Style {
    //             border,
    //             background,
    //             ..default
    //         }
    //     });
    //
    // row!(space::horizontal(), play, space::horizontal())
    //     .height(Length::Fill)
    //     .width(Length::Fill)
    //     .align_y(Vertical::Center)
    //     .into()
}

pub fn list_title<'a, Message: 'a>(title: &'a str, hovered: bool) -> Element<'a, Message> {
    marquee(title)
        .toggle(hovered)
        .size(H6)
        .font(medium_font())
        .height(24.0)
        .boxed()
}

pub fn list_bottom<'a, T, Message: 'a + Clone>(
    id: T,
    status: models::media::Status,
    progress: f32,
    duration: String,
    unique: impl Widget<Message> + 'a,
    on_add: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message> {
    row!(
        self::status_progress(status, progress, None, false),
        self::duration(duration),
        unique,
        space::horizontal(),
        add_labelled(id, on_add)
    )
    .spacing(20.0)
    .align_y(Vertical::Center)
    .width(Length::Fill)
    .boxed()
}

pub struct Compact<'a, T, Message> {
    pub selected: bool,
    pub poster: &'a Image,
    pub item: T,
    pub title: Element<'a, Message>,
    pub ratings: Element<'a, Message>,
    pub progress: Option<Element<'a, Message>>,
    pub duration: Option<Element<'a, Message>>,
    pub recent: Option<Element<'a, Message>>,
}

impl<'a, T: Copy, Message: 'a + Clone> Compact<'a, T, Message> {
    pub fn view(
        self,
        now: Instant,
        on_hover: impl Fn(T, bool) -> Message + 'a,
        on_show: impl Fn(T, bool) -> Message + 'a,
        on_select: Message,
        on_play: Message,
    ) -> impl Widget<Message> + 'a {
        let img = compact_poster(self.poster, now, on_play);
        let name = self.title;
        let ratings = self.ratings;
        let progress = self.progress.unwrap_or_else(empty);
        let duration = self.duration.unwrap_or_else(empty);
        let recent = self.recent.unwrap_or_else(empty);

        let selected = self.selected;
        let content = button(
            row!(img, name, ratings, progress, duration, recent)
                .spacing(24.0)
                .align_y(Vertical::Center),
        )
        .padding(6)
        .on_press(on_select)
        .style(move |theme, status| {
            let default = theme::button::subtle_inv(theme, status);
            let border = default.border.width(1.0);
            let border = if selected {
                border
                    .width(SELECTED_WIDTH)
                    .color(theme.schema().primary.strong.color)
            } else {
                border.color(theme.schema().background.weak.color)
            };

            button::Style { border, ..default }
        });
        let content = mouse_area(content)
            .on_exit((on_hover)(self.item, false))
            .on_enter((on_hover)(self.item, true));

        let content = item_sensor(
            content,
            (on_show)(self.item, true),
            (on_show)(self.item, false),
        );

        content
    }
}

pub fn compact_poster<'a, Message: 'a + Clone>(
    poster: &'a Image,
    now: Instant,
    on_play: Message,
) -> impl Widget<Message> + 'a {
    let img = {
        let width = 44.0;
        let height = width * 3.0 / 2.0;
        let view = move |handle: &Handle| {
            image(handle)
                .border_radius(IMAGE_RADIUS)
                .width(width)
                .height(height)
                .content_fit(ContentFit::Cover)
        };

        match poster {
            Image::Ready { allocation } => view(allocation.handle()).boxed(),
            Image::Shown {
                allocation,
                fade_in,
            } => view(allocation.handle())
                .opacity(fade_in.interpolate(0.0, 1.0, now))
                .scale(fade_in.interpolate(1.2, 1.0, now))
                .boxed(),
            Image::Default => match DEFAULT_POSTER.as_ref() {
                Some(handle) => view(handle).boxed(),
                None => skeleton(width, width),
            },
            Image::Loading(_) => skeleton(width, width),
        }
    };

    button(img)
        .style(theme::button::text)
        .padding(0)
        .on_press(on_play)
}

pub fn compact_title<'a, Message: 'a + Clone>(
    title: &'a str,
    hovered: bool,
) -> Element<'a, Message> {
    let name = marquee(title)
        .toggle(hovered)
        .size(P)
        .font(medium_font())
        .width(Length::Fill);

    container(name)
        .clip(true)
        .align_y(Vertical::Center)
        .height(24.0)
        .boxed()
}

pub fn compact_progress<'a, Message: 'a>(
    status: models::media::Status,
    progress: f32,
    in_progress: bool,
) -> Element<'a, Message> {
    let size = H7;

    let text = match status {
        models::media::Status::Archived => sized_medium("Archived", size)
            .style(theme::text::bw)
            .boxed(),
        _ => {
            if in_progress {
                let slider = widget::progress_bar(0.0..=1.0, progress).girth(3);

                let progress = mono_bold(format!("{:.0}%", progress * 100.0)).size(size);

                row!(slider, progress)
                    .align_y(Vertical::Center)
                    .spacing(8)
                    .boxed()
            } else {
                if progress > 0.98 {
                    sized_medium("Watched", size)
                        .style(theme::text::suw)
                        .boxed()
                } else {
                    sized_medium("Unwatched", size)
                        .style(theme::text::bw)
                        .boxed()
                }
            }
        }
    };

    container(text)
        .align_y(Vertical::Center)
        .width(150.0)
        .boxed()
}

pub fn compact_duration<'a, Message: 'a>(duration: String) -> Element<'a, Message> {
    container(sized_medium(duration, H7))
        .width(76.0)
        .height(24.0)
        .align_x(Horizontal::Right)
        .align_y(Vertical::Center)
        .boxed()
}

pub fn compact_recent<'a, Message: 'a>(recent: Option<String>) -> Element<'a, Message> {
    let recent = recent.unwrap_or(String::from("Never"));

    container(sized_medium(recent, H7))
        .height(24.0)
        .width(100.0)
        .align_x(Horizontal::Right)
        .align_y(Vertical::Center)
        .boxed()
}

pub fn background_animation() -> Animation<bool> {
    Animation::new(false)
        .duration(iced::time::Duration::from_millis(200))
        .easing(Easing::EaseInOut)
}

pub fn icon_animation() -> Animation<bool> {
    Animation::new(false)
        .duration(iced::time::Duration::from_millis(100))
        .easing(Easing::EaseInOut)
}

pub fn float_animation() -> Animation<bool> {
    Animation::new(false)
        .duration(iced::time::Duration::from_millis(150))
        .easing(Easing::EaseInOut)
}

pub fn image_poster<'a, Message: 'a>(
    poster: &'a Image,
    width: impl Into<Length>,
    height: impl Into<Length>,
    fit: ContentFit,
    now: Instant,
) -> Element<'a, Message> {
    let width = width.into();
    let height = height.into();

    let view = move |handle: &Handle| {
        image(handle)
            .border_radius(IMAGE_RADIUS)
            .height(height)
            .width(width)
            .content_fit(fit)
    };

    let empty = move || {
        container(empty())
            .height(height)
            .width(width)
            .style(move |theme| {
                let default = theme::container::dark(theme);
                let border = default.border.rounded(IMAGE_RADIUS);

                container::Style { border, ..default }
            })
            .boxed()
    };

    match poster {
        Image::Ready { allocation } => view(allocation.handle()).boxed(),
        Image::Shown {
            allocation,
            fade_in,
        } => view(allocation.handle())
            .opacity(fade_in.interpolate(0.0, 1.0, now))
            .scale(fade_in.interpolate(1.2, 1.0, now))
            .boxed(),
        Image::Loading(_) => empty(),
        Image::Default => match DEFAULT_POSTER.as_ref() {
            Some(handle) => view(handle).boxed(),
            _ => empty(),
        },
    }
}

pub fn item_sensor<'a, Message: 'a + Clone, W: Widget<Message> + 'a>(
    content: W,
    show: Message,
    hide: Message,
) -> sensor::Sensor<'a, (), Message, W> {
    sensor(content)
        // .delay(iced::time::milliseconds(100))
        .on_show(move |_| show.clone())
        .on_hide(hide)
}
