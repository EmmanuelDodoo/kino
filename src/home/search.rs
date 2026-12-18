use super::HomeMessage;
use super::shared::{DEFAULT_POSTER, IMAGE_RADIUS};
use crate::utils::icons::*;
use crate::utils::typo::*;
use crate::utils::{empty, modal_container};
use crate::{
    Element, Widget, app,
    theme::{self, Theme},
};
use iced::{
    ContentFit, Length, Subscription, Task,
    alignment::{Horizontal, Vertical},
    time::{Duration, Instant},
    widget::{
        self, button, column, container, image, image::Handle, markdown, mouse_area, operation,
        row, rule, space, text, text_input,
    },
    window,
};
use registry::filter::SearchFilter;
use registry::models::{CollectionId, ItemId, SearchItem};
use widgets::{keyboard, marquee};

#[derive(Debug, Clone)]
pub enum Message {
    Search(String),
    Searching,
    ClearFilter,
    Move(i8),
    Enter,
    CtrlEnter,
    Hover(usize),
}

#[derive(Debug)]
pub struct State {
    items: Vec<SearchView>,
    collection: Option<CollectionId>,
    selected: usize,
    search: String,
    last_edit: Option<Instant>,
    filter: Option<SearchFilter>,
    text_input: widget::Id,
}

impl State {
    pub fn new(collection: Option<CollectionId>) -> (Self, widget::Id) {
        let input = widget::Id::unique();
        let new = Self {
            items: vec![],
            selected: 0,
            collection,
            search: String::default(),
            last_edit: None,
            filter: None,
            text_input: input.clone(),
        };

        (new, input)
    }

    pub fn load_items(&mut self, items: Vec<SearchView>) {
        self.selected = 0;
        self.items = items;
    }

    pub fn load(&mut self) -> Task<app::Message> {
        self.last_edit = None;

        if self.search.trim().is_empty() {
            self.items.clear();
            return Task::none();
        }

        Task::done(app::Message::LoadSearch(self.search.clone(), self.filter))
    }

    pub fn subscription(&self) -> Subscription<app::Message> {
        if self.last_edit.is_some() {
            window::frames()
                .map(|_| app::Message::Home(HomeMessage::SearchMessage(Message::Searching)))
        } else {
            Subscription::none()
        }
    }

    pub fn update(&mut self, message: Message, now: Instant) -> Task<app::Message> {
        match message {
            Message::Search(mut search) => {
                self.last_edit = Some(now);

                let filter = search
                    .find(":")
                    .and_then(|pos| SearchFilter::new(&search[0..pos]).map(|filter| (pos, filter)));

                match filter {
                    Some((pos, filter)) => {
                        search.replace_range(0..=pos, "");
                        self.filter = Some(filter);
                        self.search = search;

                        operation::focus(self.text_input.clone())
                    }
                    None => match self.filter {
                        Some(filter) if search.is_empty() && self.search.is_empty() => {
                            self.filter = None;

                            self.search = filter.to_str().to_owned();

                            operation::focus(self.text_input.clone()).chain(
                                operation::text_input::move_cursor_to_end(self.text_input.clone()),
                            )
                        }
                        _ => {
                            self.search = search;

                            Task::none()
                        }
                    },
                }
            }
            Message::ClearFilter => {
                self.filter = None;

                let focus = operation::focus(self.text_input.clone()).chain(
                    operation::text_input::move_cursor_to_end(self.text_input.clone()),
                );

                Task::batch([self.load(), focus])
            }
            Message::Searching => {
                if self
                    .last_edit
                    .map(|last_edit| now.duration_since(last_edit) < Duration::from_millis(500))
                    .unwrap_or_default()
                {
                    return Task::none();
                }

                if self.last_edit.is_none() {
                    return Task::none();
                }

                self.load()
            }
            Message::Move(step) => {
                self.selected = ((self.selected as isize + step as isize).max(0) as usize)
                    .min(self.items.len().saturating_sub(1));

                Task::none()
            }
            Message::Enter => {
                let Some(id) = self.items.get(self.selected).map(|view| view.item.id) else {
                    return Task::none();
                };

                let msg = match self.collection {
                    Some(collection) => HomeMessage::AddCollection(id, collection),
                    None => HomeMessage::Goto(id.into()),
                };

                Task::done(app::Message::Home(msg))
            }
            Message::CtrlEnter => {
                let Some(id) = self.items.get(self.selected).map(|view| view.item.id) else {
                    return Task::none();
                };

                Task::done(app::Message::Home(HomeMessage::Play(id)))
            }
            Message::Hover(idx) => {
                self.selected = idx.min(self.items.len().saturating_sub(1));

                Task::none()
            }
        }
    }

    pub fn view<'a>(
        &'a self,
        theme: &Theme,
        close_binding: Option<&keyboard::key::KeyPress>,
    ) -> impl Widget<HomeMessage> + 'a {
        let is_collection = self.collection.is_some();
        let bottom = (!self.items.is_empty()).then(|| {
            let items = column(self.items.iter().enumerate().map(|(idx, item)| {
                item.view(
                    theme,
                    self.collection,
                    !is_collection,
                    idx == self.selected,
                    idx,
                )
                .boxed()
            }))
            .spacing(10);

            let instr = {
                let size = H8;
                let spacing = 4;

                let close = close_binding.map(|binding| {
                    row!(kbd(binding.label(), size), sized_medium("close", size))
                        .spacing(spacing)
                        .align_y(Vertical::Center)
                });

                let mov = row!(
                    kbd("\u{2191}", size),
                    kbd("\u{2193}", size),
                    sized_medium("move", size)
                )
                .spacing(spacing)
                .align_y(Vertical::Center);

                let enter = row!(
                    kbd("Enter", size),
                    sized_medium(if is_collection { "add" } else { "open" }, size)
                )
                .spacing(spacing)
                .align_y(Vertical::Center);

                let c_enter = (!is_collection).then(|| {
                    row!(
                        kbd("Ctrl", size),
                        kbd("Enter", size),
                        sized_medium("play", size)
                    )
                    .spacing(spacing)
                    .align_y(Vertical::Center)
                });

                row!(mov, enter, c_enter, space::horizontal(), close)
                    .spacing(16)
                    .align_y(Vertical::Center)
            };

            column!(rule::horizontal(1.0), items, rule::horizontal(1.0), instr).spacing(8)
        });

        let input = {
            let filter = self.filter.map(|filter| {
                let content = row!(medium(filter.to_str()), icon(CANCEL))
                    .align_y(Vertical::Center)
                    .spacing(4.0);

                button(content)
                    .on_press(HomeMessage::SearchMessage(Message::ClearFilter))
                    .style(theme::button::text_primary_2)
            });

            let size = H6;

            let input = text_input(
                "Search media, or type \"movie:\" or \"show:\" ",
                &self.search,
            )
            .id(self.text_input.clone())
            .size(size)
            .font(regular_font())
            .on_input(|search| HomeMessage::SearchMessage(Message::Search(search)))
            .on_submit(HomeMessage::SearchMessage(Message::Enter))
            .style(|theme, status| {
                let default = theme::text_input::default(theme, status);
                let border = default.border.color(theme.schema().neutral.base.color);

                text_input::Style { border, ..default }
            });

            let input = row!(filter, input).spacing(8).align_y(Vertical::Center);

            row!(icon(SEARCH), input)
                .align_y(Vertical::Center)
                .spacing(12)
        };

        let content = column!(input, bottom).spacing(16);

        keyboard::key_area(
            modal_container(content)
                .padding([12, 12])
                .width(Length::Fit.max(600))
                .height(Length::Shrink)
                .style(|theme: &Theme| {
                    let schema = theme.schema();
                    let base = theme::styles::container::bs(theme);

                    container::Style {
                        border: base.border.width(0.5).color(schema.neutral.weak.color),
                        ..base
                    }
                }),
        )
        .capture(!self.items.is_empty())
        .on_press(on_press)
    }
}

#[derive(Debug)]
pub struct SearchView {
    pub item: SearchItem,
    snippet: markdown::Content,
    poster: Option<Handle>,
}

impl SearchView {
    pub fn new(item: SearchItem) -> Self {
        let poster = match &item.poster {
            Some(poster) => Some(Handle::from_path(poster)),
            None => DEFAULT_POSTER.clone(),
        };
        Self {
            snippet: markdown::Content::parse(&item.snippet),
            item,
            poster,
        }
    }

    fn poster<'a, Message: 'a>(&self) -> Element<'a, Message> {
        let width = 60.0;
        let height = 3.0 * width / 2.0;

        match &self.poster {
            Some(handle) => image(handle)
                .border_radius(IMAGE_RADIUS)
                .width(width)
                .height(height)
                .content_fit(ContentFit::Cover)
                .boxed(),
            None => container(empty())
                .width(width)
                .height(height)
                .style(theme::container::dark)
                .boxed(),
        }
    }

    pub fn view<'a>(
        &'a self,
        theme: &Theme,
        collection: Option<CollectionId>,
        set_play: bool,
        selected: bool,
        index: usize,
    ) -> impl Widget<HomeMessage> + 'a {
        let name = {
            let name = marquee(&self.item.name)
                .size(H6)
                .font(bold_font())
                .style(|theme: &Theme| {
                    let color = theme.schema().background.strong.text;
                    text::Style {
                        color: Some(color),
                        selection: None,
                    }
                })
                .width(Length::Fill);
            container(name).clip(true).height(Length::Fit.max(24.0))
        };

        let snippet = {
            let settings = markdown::Settings::with_text_size(P);

            iced::Widget::map(
                markdown::view(self.snippet.items(), settings, theme.clone()),
                move |_| HomeMessage::None,
            )
        };

        let meta = {
            let media = match self.item.id {
                ItemId::Show(_) => "Show",
                ItemId::Movie(_) => "Movie",
                ItemId::Season(_) => "Season",
                ItemId::Episode(_) => "Episode",
            };

            let tags = self
                .item
                .tags
                .iter()
                .take(3)
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            let meta = if tags.is_empty() {
                media.to_owned()
            } else {
                format!("{media} • {tags}")
            };

            sized_regular(meta, H8).style(theme::text::bw)
        };

        let content = column!(name, meta, snippet).spacing(0.0);

        let play = set_play.then(|| {
            let size = H1 * 1.25;
            let play = container(icon(PLAY).size(H3))
                .width(size)
                .height(size)
                .align_x(Horizontal::Center)
                .align_y(Vertical::Center)
                .style(move |theme| {
                    let default = theme::container::pw(theme);
                    let background = default.background;
                    let border = default.border.rounded(size * 2.0);

                    container::Style {
                        border,
                        background,
                        ..default
                    }
                });

            button(play)
                .on_press(HomeMessage::Play(self.item.id))
                .padding(0)
                .style(theme::button::text)
        });

        let content = row!(self.poster(), content, play)
            .align_y(Vertical::Center)
            .spacing(16);

        let content = container(content).width(Length::Fill);

        let on_press = match collection {
            Some(id) => HomeMessage::AddCollection(self.item.id.into(), id),
            None => HomeMessage::Goto(self.item.id.into()),
        };

        let content = button(content)
            .style(move |theme, status| {
                let default = theme::button::subtle;

                if !selected {
                    return default(theme, status);
                }

                let base = default(theme, button::Status::Hovered);
                let border = base
                    .border
                    .width(0.75)
                    .color(theme.schema().primary.base.color);

                button::Style { border, ..base }
            })
            .padding([8, 8])
            .on_press(on_press);

        mouse_area(content).on_enter(HomeMessage::SearchMessage(Message::Hover(index)))
    }
}

fn kbd<'a, Message: 'a>(value: impl text::IntoFragment<'a>, size: f32) -> impl Widget<Message> {
    let content = mono(value).size(size);

    container(content)
        .padding([4, 8])
        .style(|theme: &Theme| {
            let schema = theme.schema();
            let border = iced::border::width(1.75)
                .rounded(schema.radii.boxes)
                .color(schema.neutral.base.color);

            container::Style {
                border,
                ..Default::default()
            }
        })
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
}

fn on_press(key: keyboard::key::KeyPress) -> Option<HomeMessage> {
    use iced::keyboard::key::Named;

    let command = key.modifiers.map(|m| m.command()).unwrap_or_default();

    match key.key {
        iced::keyboard::Key::Named(Named::Enter) if command => Some(Message::CtrlEnter),
        iced::keyboard::Key::Named(Named::Enter) => Some(Message::Enter),
        iced::keyboard::Key::Named(Named::ArrowUp) => Some(Message::Move(-1)),
        iced::keyboard::Key::Named(Named::ArrowDown) => Some(Message::Move(1)),
        _ => None,
    }
    .map(HomeMessage::SearchMessage)
}
