use super::{HomeMessage, shared::*};
use crate::theme::{self, Theme};
use crate::utils::typo;
use crate::utils::{Scroll, icons, scroll_to, scrollable, typo::*};
use crate::{Element, Widget};
use iced::{
    Color, Length, Task,
    alignment::Vertical,
    animation::Animation,
    task,
    time::Instant,
    widget::{self, button, column, container, grid, row, space, stack, text},
};

use registry::models::{self, Wish, WishId, WishKind};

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
}

#[derive(Debug, Clone)]
pub struct Wishlist {
    scroll: Scroll,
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

        (Self { scroll }, id)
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
        }
    }

    pub fn view<'a>(
        &self,
        wishlist: impl Iterator<Item = &'a WishThumbnail>,
        now: Instant,
    ) -> impl Widget<WishlistMessage> + 'a {
        let add = {
            let btn = button(typo::medium("New"))
                .style(theme::button::text_primary)
                .on_press(WishlistMessage::New);

            row!(space::horizontal(), btn)
        };

        let content = wishlist.map(|wish| wish.card(now));

        let content = grid(content)
            .spacing(16)
            .fluid(WishThumbnail::WIDTH)
            .height(grid::aspect_ratio(
                WishThumbnail::WIDTH,
                WishThumbnail::HEIGHT,
            ));

        let content = scrollable(container(content).padding(16))
            .auto_scroll(true)
            .height(Length::Fill)
            .id(self.scroll.id.clone())
            .on_scroll(WishlistMessage::Scroll);

        let content = column!(add, content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(10);

        content
    }

    pub fn update_scroll(&mut self) -> Task<()> {
        scroll_to(self.scroll.id.clone(), self.scroll.offset)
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
        let background_inter = if self.item.completed {
            1.0
        } else {
            self.background.interpolate(0.0, 1.0, now)
        };

        let card = Card {
            sample_color: self.sample_color,
            image_zoom: background_inter,
            selected: false,
            item: self.item.id,
            poster: &self.poster,
            title: card_title(&self.item.name, self.hovered),
            details: Some(self.card_details()),
            overlay: Some(self.card_overlay()),
            float_anim: (!self.item.completed).then_some(&self.float),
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
                WishKind::Show { seasons, .. } => {
                    ("show", sized_medium(format!("{seasons} seasons"), H8))
                }

                WishKind::Season { episodes, .. } => {
                    ("season", sized_medium(format!("{episodes} episodes"), H8))
                }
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

        let bottom = row!(space::horizontal(), bottom)
            .align_y(Vertical::Center)
            .padding(padding);

        let content = column!(top, space::vertical(), bottom);

        if self.item.completed {
            let curtain = container("")
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|theme: &Theme| {
                    let color = theme.schema().primary.weak.color.scale_alpha(0.5);

                    container::background(color)
                });

            stack![content, curtain].boxed()
        } else {
            content.boxed()
        }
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

        let primary_text = |theme: &Theme| text::Style {
            color: Some(theme.schema().primary.base.color),
            selection: None,
        };

        let poster = {
            let sample = self.sample_color.unwrap_or(Color::BLACK);
            container(image_poster(
                &self.poster,
                Length::Fill,
                Length::Shrink,
                ContentFit::Contain,
                now,
            ))
            .height(Length::Fit.max(250))
            .style(move |_| {
                let mut style = container::background(sample);
                style.border = style.border.rounded(IMAGE_RADIUS);

                style
            })
        };

        let name = {
            let tag = match &self.item.kind {
                WishKind::Movie { .. } => "movie",
                WishKind::Show { .. } => "show",
                WishKind::Season { .. } => "season",
                WishKind::Episode { .. } => "episode",
            };

            let color = self.sample_color;
            let tag = sized_bold(tag, H8).color_maybe(color);

            let name = sized_medium(&self.item.name, H6).selectable(true);

            column!(tag, name).spacing(4)
        };

        let details = {
            let details = match &self.item.kind {
                WishKind::Movie { tags, .. } => tags_row(tags),
                WishKind::Show { tags, .. } => tags_row(tags),
                WishKind::Season { number, .. } => {
                    h8(format!("Season {number}")).style(primary_text).boxed()
                }

                WishKind::Episode { season, number, .. } => {
                    h8(format!("Season {season} Episode {number}"))
                        .style(primary_text)
                        .boxed()
                }
            };

            let rating = ratings(self.item.rating, true);

            column!(details, rating).spacing(4)
        };

        let title = column!(name, details).spacing(8);

        let overview = {
            let overview = container(regular(&self.item.synopsis).selectable(true))
                .height(Length::Fit.max(300));

            scrollable(overview)
        };

        let actions = {
            let edit = icon_button(icons::RENAME, "Edit", |theme| text::Style {
                color: Some(theme.schema().secondary.base.color),
                selection: None,
            })
            .on_press(WishlistMessage::Edit(self.item.id));

            let complete = {
                let label = if self.item.completed {
                    "Done"
                } else {
                    "Pending"
                };

                let completed = self.item.completed;

                icon_button(icons::CHECK, label, move |theme| {
                    let schema = theme.schema();
                    let color = if completed {
                        schema.primary.base.color
                    } else {
                        schema.success.base.color
                    };

                    text::Style {
                        color: Some(color),
                        selection: None,
                    }
                })
                .on_press(WishlistMessage::Complete(self.item.id))
            };

            let delete_name = match &self.item.kind {
                WishKind::Movie { .. } | WishKind::Show { .. } => self.item.name.clone(),
                WishKind::Season { number, .. } => format!("{} Season {number}", self.item.name),
                WishKind::Episode { season, number, .. } => {
                    format!("{} S{season:02}{number:02}", self.item.name)
                }
            };

            let delete = icon_button(icons::DELETE, "Delete", |theme| text::Style {
                color: Some(theme.schema().danger.base.color),
                selection: None,
            })
            .on_press(WishlistMessage::Delete(self.item.id, delete_name));

            row!(complete, edit, delete)
                .spacing(20)
                .align_y(Vertical::Center)
        };

        let content = column!(poster, title, overview, actions).spacing(36);

        content
    }
}

fn tags_row<'a, Message: 'a>(tags: &'a [String]) -> Element<'a, Message> {
    let separator = || text("•").line_height(1.0).size(H6);
    let len = 3;

    let mut res = vec![];
    let tag_len = tags.len().min(len);

    for (i, tag) in tags.iter().enumerate().take(len) {
        let tag = h8(tag).style(|theme: &Theme| text::Style {
            color: Some(theme.schema().primary.base.color),
            selection: None,
        });

        res.push(tag);

        if i < tag_len - 1 {
            res.push(separator())
        }
    }

    row(res).align_y(Vertical::Center).spacing(3).boxed()
}

fn icon_button<'a, Message: 'a + Clone>(
    icon: char,
    label: &'a str,
    style: impl Fn(&Theme) -> text::Style + 'a,
) -> button::Button<'a, Message, impl Widget<Message>, Theme> {
    let icon = icons::icon(icon).size(P).style(style);

    button(
        row!(icon, typo::sized_medium(label, typo::H7))
            .spacing(10.0)
            .align_y(iced::alignment::Vertical::Center),
    )
    .padding([6, 12])
    .style(theme::button::subtle)
}
