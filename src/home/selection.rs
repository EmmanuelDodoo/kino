use super::shared::IMAGE_RADIUS;
use super::{EpisodeItem, MovieItem, SeasonItem, ShowItem};
use crate::utils::{Optional, icons::*, scrollable, typo::*};
use crate::{Widget, app, theme};
use iced::{
    ContentFit, Length, Task,
    alignment::Vertical,
    widget::{button, column, container, image, popover, row, space},
};

use registry::models::{ItemId, Media, media};

#[derive(Debug, Clone, Copy)]
pub enum Message {
    // todo
    // Reorder(ItemId),
    // CollectionAdd,
    Select(ItemId),
    Remove(ItemId),
    Popover,
    Clear,
    Cancel,
    Play,
    None,
}

#[derive(Debug, Clone)]
pub struct State {
    items: Vec<Item>,
    expanded: bool,
}

impl State {
    pub fn new() -> Self {
        Self {
            items: Vec::default(),
            expanded: false,
        }
    }

    pub fn selected_movie(&self, movie: &mut MovieItem) {
        movie.selected = self
            .items
            .iter()
            .any(|item| item.id == movie.item.id.into());
    }

    pub fn selected_show(&self, show: &mut ShowItem) {
        show.selected = self.items.iter().any(|item| item.id == show.item.id.into());
    }

    pub fn selected_season(&self, season: &mut SeasonItem) {
        season.selected = self
            .items
            .iter()
            .any(|item| item.id == season.item.id.into());
    }

    pub fn selected_episode(&self, episode: &mut EpisodeItem) {
        episode.selected = self
            .items
            .iter()
            .any(|item| item.id == episode.item.id.into());
    }

    fn select(&mut self, item: ItemId, state: &mut super::State) {
        let new = !self.items.iter().any(|i| i.id == item);

        match (item, state) {
            (ItemId::Movie(id), super::State::Recent { movies, .. })
            | (ItemId::Movie(id), super::State::Movies(movies))
            | (ItemId::Movie(id), super::State::Collection { movies, .. })
            | (ItemId::Movie(id), super::State::Directory { movies, .. }) => {
                if let Some(media) = movies.iter_mut().find(|item| item.item.id == id) {
                    let archived = matches!(media.item.status, media::Status::Archived);

                    if !archived {
                        if new {
                            self.items.push(Item::from_movie(media));
                        } else {
                            self.items.retain(|selected| selected.id != item);
                        }

                        media.selected = new;
                    }
                }
            }
            (ItemId::Show(id), super::State::Recent { shows, .. })
            | (ItemId::Show(id), super::State::Shows(shows))
            | (ItemId::Show(id), super::State::Collection { shows, .. })
            | (ItemId::Show(id), super::State::Directory { shows, .. }) => {
                if let Some(media) = shows.iter_mut().find(|item| item.item.id == id) {
                    let archived = matches!(media.item.status, media::Status::Archived);

                    if !archived {
                        if new {
                            self.items.push(Item::from_show(media));
                        } else {
                            self.items.retain(|selected| selected.id != item);
                        }

                        media.selected = new;
                    }
                }
            }
            (ItemId::Season(id), super::State::Show { seasons, .. })
            | (ItemId::Season(id), super::State::Collection { seasons, .. }) => {
                if let Some(media) = seasons.iter_mut().find(|item| item.item.id == id) {
                    let archived = matches!(media.item.status, media::Status::Archived);

                    if !archived {
                        if new {
                            self.items.push(Item::from_season(media));
                        } else {
                            self.items.retain(|selected| selected.id != item);
                        }

                        media.selected = new;
                    }
                }
            }
            (ItemId::Episode(id), super::State::Season { episodes, .. })
            | (ItemId::Episode(id), super::State::Collection { episodes, .. }) => {
                if let Some(media) = episodes.iter_mut().find(|item| item.item.id == id) {
                    let archived = matches!(media.item.status, media::Status::Archived);

                    if !archived {
                        if new {
                            self.items.push(Item::from_episode(media));
                        } else {
                            self.items.retain(|selected| selected.id != item);
                        }

                        media.selected = new;
                    }
                }
            }
            (_, super::State::Loading)
            | (_, super::State::Recent { .. })
            | (_, super::State::Shows(_))
            | (_, super::State::Movies(_))
            | (_, super::State::Collections(_))
            | (_, super::State::Wishlist(_))
            | (_, super::State::Movie { .. })
            | (_, super::State::Show { .. })
            | (_, super::State::Season { .. })
            | (_, super::State::Episode { .. })
            | (_, super::State::Directory { .. }) => {}
        }

        if self.items.is_empty() {
            self.expanded = false;
        }
    }

    fn clear(&self, state: &mut super::State) {
        match state {
            super::State::Loading
            | super::State::Collections(_)
            | super::State::Wishlist(_)
            | super::State::Movie { .. }
            | super::State::Episode { .. } => {}
            super::State::Recent { movies, shows } => {
                for media in movies {
                    media.selected = false;
                }
                for media in shows {
                    media.selected = false;
                }
            }
            super::State::Movies(movies) => {
                for media in movies {
                    media.selected = false;
                }
            }
            super::State::Shows(shows) => {
                for media in shows {
                    media.selected = false;
                }
            }
            super::State::Show { seasons, .. } => {
                for media in seasons {
                    media.selected = false;
                }
            }
            super::State::Season { episodes, .. } => {
                for media in episodes {
                    media.selected = false;
                }
            }
            super::State::Collection {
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
            super::State::Directory { movies, shows, .. } => {
                for media in movies {
                    media.selected = false;
                }
                for media in shows {
                    media.selected = false;
                }
            }
        }
    }

    pub fn update(
        &mut self,
        msg: Message,
        state: &mut super::State,
    ) -> Option<(bool, Task<app::Message>)> {
        match msg {
            Message::Select(item) => {
                self.select(item, state);

                None
            }
            Message::Cancel => {
                self.clear(state);

                Some((false, Task::none()))
            }
            Message::Play => {
                let items = self.items.iter().map(|item| item.id).collect();
                let play = app::Message::PlayItems(items).tasked();

                Some((true, play))
            }
            Message::Popover => {
                self.expanded = !self.expanded;

                None
            }
            Message::Clear => {
                self.clear(state);
                self.items.clear();
                self.expanded = false;
                None
            }
            Message::Remove(id) => {
                self.select(id, state);
                self.items.retain(|item| item.id != id);

                None
            }
            Message::None => None,
        }
    }

    fn popover(&self) -> impl Widget<Message> {
        let items = self.items.iter().enumerate().map(|(n, item)| {
            let size = H7;
            let n = sized_medium(n+1, size).style(theme::text::primary);
            let image = {
                let width = 36.0;
                let height = width * 3.0 / 2.0;

                item.image.as_ref().map(|handle| {
                    image(handle)
                        .border_radius(IMAGE_RADIUS)
                        .width(width)
                        .height(height)
                        .content_fit(ContentFit::Cover)
                })
            };

            let name = {
                let name = sized_medium(&item.name, size).height(20);
                let extra = sized_medium(&item.extra, size / RATIO).style(theme::text::bw);

                column!(name, extra).spacing(2).width(300)
            };

            let remove = button(icon(CANCEL).size(size).style(theme::text::bw))
                .padding([2, 4])
                .style(theme::button::text)
                .on_press(Message::Remove(item.id));

            let content = row!(n, image, name, remove)
                .spacing(12)
                .align_y(Vertical::Center);

            content
        });

        let items = scrollable(column(items).spacing(8))
            .height(Length::Fit.max(300))
            .spacing(1);

        let label = sized_medium("PLAY QUEUE", H7).style(theme::text::bw);

        column!(label, items).spacing(8)
    }

    pub fn view(&self) -> impl Widget<Message> {
        let size = H7;
        let padding = [10, 18];
        let style = |theme: &theme::Theme| {
            let base = theme::container::bw(theme);

            container::Style {
                border: base
                    .border
                    .width(0.75)
                    .color(theme.schema().neutral.weak.color),
                ..base
            }
        };

        let play = {
            let content = row!(icon(PLAY).size(size), sized_medium("Play", size),)
                .spacing(6)
                .align_y(Vertical::Center);

            let content = button(content)
                .padding([5, 12])
                .on_press_maybe((!self.items.is_empty()).then_some(Message::Play))
                .style(theme::button::primary);

            content
        };

        let cancel = btn("Cancel", Message::Cancel);

        let clear = btn("Clear", Message::Clear);

        // let collection = btn(
        //     "Add to collection",
        //     (!self.items.is_empty()).then_some(Message::CollectionAdd),
        // );

        let items = {
            let items = sized_medium(format!("{} selected", self.items.len()), size);
            let icon = icon(if self.expanded { CHEV_DOWN } else { CHEV_UP }).size(size);
            let items = row!(items, icon).spacing(8).align_y(Vertical::Center);

            let bottom = sized_medium("click play on media to add it", H8).style(theme::text::bw);
            let content = button(column!(items, bottom))
                .on_press_maybe((!self.items.is_empty()).then_some(Message::Popover))
                .padding(0)
                .width(200)
                .style(theme::button::text);
            let content = container(content).width(410);

            popover(
                content,
                self.expanded
                    .then(|| container(self.popover()).padding(padding).style(style)),
            )
            .position(popover::Position::Top)
            .gap(16)
            .on_close(Message::None)
        };

        let content = row!(items, space::horizontal(), clear, cancel, play)
            .spacing(8.0)
            .align_y(Vertical::Center);

        let content = container(content).padding(padding).style(style);

        let content = container(content)
            .width(Length::Fill)
            .padding(iced::Padding::new(10.0).left(super::SIDEBAR_WIDTH));

        content
    }
}

#[derive(Debug, Clone)]
struct Item {
    id: ItemId,
    name: String,
    image: Option<image::Handle>,
    extra: String,
}

impl Item {
    fn from_movie(item: &MovieItem) -> Self {
        Self {
            id: item.item.id.into(),
            name: item.item.name().to_owned(),
            image: item.get_poster(),
            extra: item.item.duration_full(),
        }
    }

    fn from_episode(item: &EpisodeItem) -> Self {
        Self {
            id: item.item.id.into(),
            name: item.item.name().to_owned(),
            image: item.get_poster(),
            extra: item.item.duration_full(),
        }
    }

    fn from_show(item: &ShowItem) -> Self {
        let seasons = item.item.seasons;

        let extra = format!("{} season{}", seasons, if seasons == 1 { "" } else { "s" });

        Self {
            id: item.item.id.into(),
            name: item.item.name().to_owned(),
            image: item.get_poster(),
            extra,
        }
    }

    fn from_season(item: &SeasonItem) -> Self {
        let episodes = item.item.episodes;

        let extra = format!(
            "{} episode{}",
            episodes,
            if episodes == 1 { "" } else { "s" }
        );

        Self {
            id: item.item.id.into(),
            name: item.item.name().to_owned(),
            image: item.get_poster(),
            extra,
        }
    }
}

fn btn<'a>(
    label: &'a str,
    message: impl Optional<Message>,
) -> button::Button<'a, Message, impl Widget<Message> + 'a, theme::Theme> {
    button(sized_medium(label, H7))
        .padding([6, 14])
        .on_press_maybe(message.option())
        .style(|theme, status| {
            let base = theme::button::subtle_3(theme, status);

            button::Style {
                border: base
                    .border
                    .width(0.15)
                    .color(theme.schema().neutral.weak.color),
                ..base
            }
        })
}
