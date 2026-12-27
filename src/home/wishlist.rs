use super::{HomeMessage, new_wish::SelectionKind, shared::*};
use crate::theme::{self, Theme};
use crate::utils::{Scroll, icons, icons::*, scroll_to, scrollable, segment_container, typo::*};
use crate::{Element, Widget};
use iced::{
    Color, Length, Task,
    alignment::Vertical,
    animation::Animation,
    task,
    time::Instant,
    widget::{self, button, column, container, grid, row, rule, space, text},
};

use registry::models::{self, Wish, WishId, WishKind};

const TEXT_SIZE: f32 = H7;

#[derive(Debug, Clone)]
pub enum WishlistMessage {
    Scroll(scrollable::Scroll),
    Hover(WishId, bool),
    Shown(WishId, bool),
    New,
    Select(WishId),
    Edit(WishId),
    Complete(WishId),
    Delete(WishId, String),
    Filter(Option<SelectionKind>),
}

#[derive(Debug, Clone)]
pub struct Wishlist {
    scroll: Scroll,
    filter: Option<SelectionKind>,
}

impl Wishlist {
    pub fn boot() -> (Self, Task<WishlistMessage>) {
        let (new, id) = Self::new();
        let scroll = scroll_to(id, scrollable::AbsoluteOffset::<f32>::default());

        (new, scroll)
    }

    fn new() -> (Self, widget::Id) {
        let scroll = Scroll::new();
        let id = scroll.id.clone();

        (
            Self {
                scroll,
                filter: None,
            },
            id,
        )
    }

    pub fn update(&mut self, message: WishlistMessage) -> Option<HomeMessage> {
        match message {
            WishlistMessage::Complete(wish) => Some(HomeMessage::WishCompletion(wish)),
            WishlistMessage::Delete(id, name) => {
                Some(HomeMessage::OpenView(super::ViewMessage::RemoveWish {
                    id,
                    name,
                }))
            }
            WishlistMessage::Hover(id, is_hovered) => {
                let msg = HomeMessage::WishHovered(id, is_hovered);
                Some(msg)
            }
            WishlistMessage::Shown(_, _) => None,
            WishlistMessage::Scroll(scroll) => {
                self.scroll.offset = scroll.destination().absolute_offset();
                None
            }
            WishlistMessage::New => Some(HomeMessage::OpenView(super::ViewMessage::Wish(None))),
            WishlistMessage::Edit(id) => {
                Some(HomeMessage::OpenView(super::ViewMessage::Wish(Some(id))))
            }
            WishlistMessage::Select(id) => {
                Some(HomeMessage::OpenView(super::ViewMessage::WishModal(id)))
            }
            WishlistMessage::Filter(kind) => {
                self.filter = kind;
                None
            }
        }
    }

    pub fn update_scroll(&mut self) -> Task<()> {
        scroll_to(self.scroll.id.clone(), self.scroll.offset)
    }

    fn filter(&self) -> impl Widget<WishlistMessage> {
        let options = std::iter::once(None).chain(SelectionKind::VARIANTS.into_iter().map(Some));

        let options = options
            .map(|option| {
                let selected = self.filter.as_ref() == option;
                let content = sized_medium(
                    option.map(SelectionKind::to_str).unwrap_or("All"),
                    TEXT_SIZE,
                );

                segment_btn(content, WishlistMessage::Filter(option.copied()), selected)
            })
            .flatten()
            .skip(1);

        let content = row(options).align_y(Vertical::Center);

        segment_container(content)
    }

    fn toolbar(&self) -> impl Widget<WishlistMessage> {
        let add = {
            let label = sized_medium("Add wish", TEXT_SIZE);
            let icon = icon(ADD).size(TEXT_SIZE);

            let content = row!(icon, label).spacing(4).align_y(Vertical::Center);
            button(content)
                .padding([5, 12])
                .on_press(WishlistMessage::New)
        };

        row!(space::horizontal(), self.filter(), add)
            .spacing(12)
            .padding(iced::padding::bottom(6))
    }

    fn grid<'a>(
        &self,
        label: &'a str,
        wishes: Vec<&'a WishThumbnail>,
        now: Instant,
    ) -> impl Widget<WishlistMessage> {
        let n = wishes.len();

        if n == 0 {
            return None;
        }

        let label = {
            let label = sized_medium(label, H6);
            let n = sized_medium(format!("{n} wishes"), H7).style(theme::text::bw);
            let label = row([label, n]).spacing(16).align_y(Vertical::Center);

            column!(label, rule::horizontal(1.0))
                .padding([0, 8])
                .spacing(4)
        };

        let content = grid(wishes.iter().map(|wish| wish.card(now)))
            .spacing(16)
            .fluid(WishThumbnail::WIDTH)
            .height(grid::aspect_ratio(
                WishThumbnail::WIDTH,
                WishThumbnail::HEIGHT,
            ));

        let content = column!(label, content).spacing(2);

        Some(content)
    }

    pub fn view<'a>(
        &'a self,
        wishlist: &'a [WishThumbnail],
        now: Instant,
    ) -> impl Widget<WishlistMessage> + 'a {
        let mut done = vec![];
        let mut pending = vec![];

        for wish in wishlist {
            if !filter(&wish.item.kind, self.filter) {
                continue;
            }

            if wish.item.completed {
                done.push(wish)
            } else {
                pending.push(wish)
            }
        }

        let content = column!(
            self.grid("Wanted", pending, now),
            self.grid("Got it", done, now),
        )
        .padding(iced::padding::right(16))
        .spacing(16);

        let content = container(
            scrollable(
                container(content).padding(iced::padding::horizontal(6).left(16).top(5).bottom(16)),
            )
            .height(Length::Fill)
            .id(self.scroll.id.clone())
            .on_scroll(WishlistMessage::Scroll),
        );

        let content = column!(self.toolbar(), content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(iced::padding::right(6));

        content
    }
}

#[derive(Debug, Clone)]
pub struct WishThumbnailTask {
    pub id: WishId,
    pub kind: ThumbnailTaskKind,
}

#[derive(Debug, Clone)]
pub struct WishThumbnail {
    poster: Image,
    sample_text: Option<Color>,
    sample_color: Option<Color>,
    background: Animation<bool>,
    icon: Animation<bool>,
    float: Animation<bool>,
    _tasks: task::Handle,
    hovered: bool,
    pub item: Box<Wish>,
}

impl WishThumbnail {
    pub const WIDTH: f32 = CARD_WIDTH;
    pub const HEIGHT: f32 = CARD_HEIGHT;

    pub fn new(wish: Wish) -> (Self, Task<WishThumbnailTask>) {
        let id = wish.id;

        let (poster, task) = Image::load(wish.poster.as_ref());
        let (task, handle) = task
            .map(move |kind| WishThumbnailTask { id, kind })
            .abortable();
        let handle = handle.abort_on_drop();

        let (sample_color, sample_text) = match wish.poster.as_ref() {
            Some(poster) => (
                poster.get_main().map(to_color),
                poster.get_accent().map(to_color),
            ),
            None => (None, None),
        };

        let new = Self {
            poster,
            sample_color,
            sample_text,
            background: background_animation(),
            icon: icon_animation(),
            float: float_animation(),
            item: Box::new(wish),
            hovered: false,
            _tasks: handle,
        };

        (new, task)
    }

    pub fn is_animating(&self, now: Instant) -> bool {
        let poster = match &self.poster {
            Image::Shown { fade_in, .. } => fade_in.is_animating(now),
            _ => false,
        };

        self.background.is_animating(now)
            || self.icon.is_animating(now)
            || self.float.is_animating(now)
            || poster
    }

    pub fn go_mut(&mut self, new_state: bool, at: Instant) {
        self.hovered = new_state;
        self.background.go_mut(new_state, at);
        self.icon.go_mut(new_state, at);
        self.float.go_mut(new_state, at);
    }

    pub fn task(&mut self, task: ThumbnailTaskKind, now: Instant) {
        match task {
            ThumbnailTaskKind::Samples { main, accent } => {
                self.sample_color = Some(main);
                self.sample_text = Some(accent);
            }
            ThumbnailTaskKind::Image(Ok(allocation)) => {
                self.poster = Image::Shown {
                    allocation,
                    fade_in: fade_in(now),
                };
            }
            ThumbnailTaskKind::Image(Err(error)) => {
                tracing::error!("Wish Thumbnail poster allocation error: \n{error}");
            }
        }
    }

    fn card(&self, now: Instant) -> impl Widget<WishlistMessage> {
        let background_inter = self.background.interpolate(0.0, 1.0, now);

        let card = Card {
            sample_color: self.sample_color,
            image_zoom: background_inter,
            selected: false,
            item: self.item.id,
            poster: &self.poster,
            title: card_title(&self.item.name, self.hovered),
            details: Some(self.card_details()),
            overlay: Some(self.card_overlay()),
            float_anim: Some(&self.float),
        };

        card.view(
            now,
            Self::WIDTH,
            Self::HEIGHT,
            |id| Some(WishlistMessage::Select(id)),
            WishlistMessage::Hover,
            WishlistMessage::Shown,
        )
    }

    fn card_overlay(&self) -> Element<'_, WishlistMessage> {
        let padding = [3, 6];
        let sample = self.sample_text;

        let (tag, bottom) =
            match &self.item.kind {
                WishKind::Movie { duration, .. } => {
                    let duration = if *duration > 0 {
                        models::duration_full(*duration)
                    } else {
                        String::default()
                    };
                    let duration = mono(duration).font(mono_medium_font()).size(H8).style(
                        move |theme: &Theme| {
                            if sample.is_some() {
                                text::Style {
                                    color: sample,
                                    selection: None,
                                }
                            } else {
                                text::Style {
                                    color: Some(theme.schema().primary.strong.text),
                                    selection: None,
                                }
                            }
                        },
                    );
                    ("movie", duration)
                }
                WishKind::Show { seasons, .. } => (
                    "show",
                    sized_medium(
                        format!("{seasons} season{}", if *seasons == 1 { "" } else { "s" }),
                        H8,
                    ),
                ),

                WishKind::Season { episodes, .. } => (
                    "season",
                    sized_medium(
                        format!(
                            "{episodes} episode{}",
                            if *episodes == 1 { "" } else { "s" }
                        ),
                        H8,
                    ),
                ),
                WishKind::Episode { duration, .. } => {
                    let duration = if *duration > 0 {
                        models::duration_full(*duration)
                    } else {
                        String::default()
                    };

                    let duration = mono(duration).font(mono_medium_font()).size(H8).style(
                        move |theme: &Theme| {
                            if sample.is_some() {
                                text::Style {
                                    color: sample,
                                    selection: None,
                                }
                            } else {
                                text::Style {
                                    color: Some(theme.schema().primary.strong.text),
                                    selection: None,
                                }
                            }
                        },
                    );
                    ("episode", duration)
                }
            };

        let tag = container(sized_bold(tag, H8).style(theme::text::slate))
            .padding([2, 8])
            .style(|theme| {
                let base = theme::container::text_slate(theme);

                container::Style {
                    background: base.background.map(|b| b.scale_alpha(0.6)),
                    border: base.border.rounded(4.0),
                    ..base
                }
            });

        let bottom = bottom.style(theme::text::slate);

        let top = row!(tag, space::horizontal())
            .align_y(Vertical::Center)
            .padding(padding);

        let complete = self.item.completed.then(|| {
            let text = sized_medium("Got it", H8 / RATIO);
            let icon = icon(CHECK).size(H8 / RATIO);
            let content = row!(icon, text).spacing(4).align_y(Vertical::Center);

            container(content)
                .padding([2, 6])
                .style(theme::container::sub)
        });

        let bottom = row!(complete, space::horizontal(), bottom)
            .align_y(Vertical::Center)
            .padding(padding);

        let content = column!(top, space::vertical(), bottom);

        content.boxed()
    }

    fn card_details(&self) -> Element<'_, WishlistMessage> {
        let ratings = ratings_short(self.item.rating);

        let right = match &self.item.kind {
            WishKind::Movie { .. } | WishKind::Show { .. } => {
                let release = self.item.release_year();
                sized_medium(release, H8)
            }

            WishKind::Season { number, .. } => {
                let season = format!("Season {number}");

                sized_medium(season, H8)
            }
            WishKind::Episode { season, number, .. } => {
                let episode = format!("S{season:02}E{number:02}");

                sized_medium(episode, H8)
            }
        };

        row!(ratings, space::horizontal(), right)
            .width(Length::Fill)
            .align_y(Vertical::Center)
            .boxed()
    }

    pub fn modal(&self, now: Instant) -> impl Widget<WishlistMessage> {
        use iced::ContentFit;

        let poster = image_poster(&self.poster, 200, 300, ContentFit::Contain, now);

        let name = {
            let tag = match &self.item.kind {
                WishKind::Movie { .. } => "MOVIE",
                WishKind::Show { .. } => "SHOW",
                WishKind::Season { .. } => "SEASON",
                WishKind::Episode { .. } => "EPISODE",
            };

            let tag = sized_medium(tag, H8 / RATIO).style(theme::text::bw);

            let name = sized_medium(&self.item.name, H6).selectable(true);

            column!(tag, name).spacing(2)
        };

        let details = {
            let color = |theme: &Theme| {
                let color = theme.schema().primary.base.color.scale_alpha(0.75);
                text::Style {
                    color: Some(color),
                    selection: None,
                }
            };

            let details = match &self.item.kind {
                WishKind::Movie { tags, .. } => tags_row(tags),
                WishKind::Show { tags, .. } => tags_row(tags),
                WishKind::Season { number, .. } => {
                    h8(format!("Season {number}")).style(color).boxed()
                }
                WishKind::Episode { season, number, .. } => {
                    h8(format!("Season {season} Episode {number}"))
                        .style(color)
                        .boxed()
                }
            };

            let rating = ratings(self.item.rating, true);

            column!(details, rating).spacing(4)
        };

        let title = column!(name, details);

        let overview = {
            let overview = scrollable(sized_regular(&self.item.synopsis, P).selectable(true))
                .width(450)
                .height(200);

            scrollable(overview)
        };

        let actions = {
            let edit =
                icon_button(icons::RENAME, "Edit").on_press(WishlistMessage::Edit(self.item.id));

            let complete = {
                let label = if self.item.completed {
                    "Mark wanted"
                } else {
                    "Mark done"
                };

                icon_button(icons::CHECK, label)
                    .on_press(WishlistMessage::Complete(self.item.id))
                    .style(theme::button::primary)
            };

            let delete_name = match &self.item.kind {
                WishKind::Movie { .. } | WishKind::Show { .. } => self.item.name.clone(),
                WishKind::Season { number, .. } => format!("{} Season {number}", self.item.name),
                WishKind::Episode { season, number, .. } => {
                    format!("{} S{season:02}E{number:02}", self.item.name)
                }
            };

            let delete = icon_button(icons::DELETE, "Delete")
                .on_press(WishlistMessage::Delete(self.item.id, delete_name))
                .style(theme::button::danger);

            row!(complete, edit, space::horizontal(), delete)
                .spacing(12)
                .align_y(Vertical::Center)
        };

        let content = column!(title, overview).spacing(12);

        let content = column!(content, actions).spacing(24);

        let content = row!(poster, content).spacing(16).width(650);

        content
    }
}

fn tags_row<'a, Message: 'a>(tags: &'a [String]) -> Element<'a, Message> {
    let separator = || text("•").line_height(1.0).size(H8).boxed();

    let tags = tags
        .into_iter()
        .take(3)
        .map(|tag| {
            let tag = h8(tag)
                .style(|theme: &Theme| text::Style {
                    color: Some(theme.schema().primary.base.color.scale_alpha(0.75)),
                    selection: None,
                })
                .boxed();

            [separator(), tag]
        })
        .flatten()
        .skip(1);

    row(tags).align_y(Vertical::Center).spacing(3).boxed()
}

fn icon_button<'a, Message: 'a + Clone>(
    icon: char,
    label: &'a str,
) -> button::Button<'a, Message, impl Widget<Message>, Theme> {
    let icon = icons::icon(icon).size(P);

    button(
        row!(icon, sized_medium(label, H7))
            .spacing(6.0)
            .align_y(iced::alignment::Vertical::Center),
    )
    .padding([6, 12])
    .style(theme::button::subtle)
}

fn segment_btn<'a, Message: 'a + Clone>(
    content: impl Widget<Message> + 'a,
    message: Message,
    selected: bool,
) -> [Element<'a, Message>; 2] {
    [
        rule::vertical(1.15).boxed(),
        button(content)
            .padding([4, 8])
            .on_press(message)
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
            .boxed(),
    ]
}

fn filter(wish: &WishKind, filter: Option<SelectionKind>) -> bool {
    let Some(filter) = filter else { return true };

    match (wish, filter) {
        (WishKind::Movie { .. }, SelectionKind::Movie) => true,
        (WishKind::Show { .. }, SelectionKind::Show) => true,
        (WishKind::Season { .. }, SelectionKind::Season) => true,
        (WishKind::Episode { .. }, SelectionKind::Episode) => true,
        _ => false,
    }
}
