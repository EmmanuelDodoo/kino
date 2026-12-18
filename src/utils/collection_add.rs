use super::{dialog_actions, modal_container, search};
use super::{icons::*, scrollable, typo::*};
use crate::{Widget, app, theme};
use iced::{
    Length,
    alignment::{Horizontal, Vertical},
    widget::{button, checkbox, column, container, row, rule, space, text, text_input},
};
use registry::models::{CollectionId, ItemId, SimpleCollection};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum Message {
    Toggle(CollectionId),
    Search(String),
    New(String),
    Clear,
    Save,
}

#[derive(Debug, Clone)]
pub struct State {
    item: ItemId,
    collections: Vec<SimpleCollection>,
    // id -> (intially selected, current value)
    selections: HashMap<CollectionId, (bool, bool)>,
    search: search::Search,
    new: String,
}

impl State {
    pub fn new(item: impl Into<ItemId>) -> Self {
        Self {
            item: item.into(),
            collections: Vec::default(),
            selections: HashMap::default(),
            search: search::Search::default(),
            new: String::default(),
        }
    }

    pub fn fetched(&mut self, fetched: Vec<SimpleCollection>, memberships: Vec<CollectionId>) {
        let (selections, collections) = fetched
            .into_iter()
            .map(|c| ((c.id, (false, false)), c))
            .unzip();

        self.collections = collections;
        self.selections = selections;

        let entries = self.collections.iter().map(|c| search::Entry::new(&c.name));

        self.search.set_entries(entries);

        for m in memberships {
            if let Some((init, selected)) = self.selections.get_mut(&m) {
                *init = true;
                *selected = true;
            };
        }
    }

    pub fn push(&mut self, collection: SimpleCollection) {
        self.search
            .insert_entry(search::Entry::new(&collection.name));
        self.selections.insert(collection.id, (false, false));
        self.collections.push(collection);

        self.new.clear();
    }

    pub fn update(&mut self, message: Message) -> Option<app::Message> {
        match message {
            Message::Toggle(id) => {
                let Some((_, selected)) = self.selections.get_mut(&id) else {
                    return None;
                };

                *selected = !(*selected);

                None
            }
            Message::Search(search) => {
                self.search.set_query(search);
                None
            }
            Message::Save => {
                let collections = self.selections.iter().filter_map(|(id, (init, selected))| {
                    if init == selected {
                        None
                    } else {
                        Some((*id, *selected))
                    }
                });

                Some(app::Message::ToggleMembership {
                    item: self.item,
                    collections: collections.collect(),
                })
            }
            Message::Clear => {
                self.search.set_query("");
                None
            }
            Message::New(new) => {
                self.new = new;
                None
            }
        }
    }

    pub fn view<'a, T>(
        &'a self,
        theme: &'a theme::Theme,
        on_new: impl Fn(String) -> T + 'a,
        on_save: T,
        on_cancel: T,
    ) -> impl Widget<T> + 'a
    where
        T: 'static + Clone + From<Message>,
    {
        let title = sized_medium("Add to Collection", H6);

        let search = {
            let input = text_input("Find a collection", self.search.query())
                .font(regular_font())
                .on_input(Message::Search);

            let close = button(icon(CANCEL))
                .padding(0)
                .on_press(Message::Clear)
                .style(theme::button::text);

            row!(icon(SEARCH), input, close)
                .align_y(Vertical::Center)
                .spacing(12)
        }
        .map(T::from);

        let collections = self.search.hits().iter().filter_map(|hit| {
            let c = self.collections.get(hit.index())?;
            let (init, selected) = self.selections.get(&c.id)?;

            Some(btn(c, hit, *init, *selected, theme))
        });

        let collections = column(collections).spacing(8.0);

        let collections = scrollable(collections)
            .height(Length::Fit.max(300))
            .spacing(2.0);

        let collections = container(collections).map(T::from);

        let new = {
            let input = text_input("Create a new collection...", &self.new)
                .font(regular_font())
                .on_input(|value| T::from(Message::New(value)))
                .on_submit_maybe((!self.new.is_empty()).then_some(on_new(self.new.clone())));

            let btn = button(sized_medium("Create", H7))
                .padding([5, 8])
                .on_press_maybe((!self.new.is_empty()).then_some(on_new(self.new.clone())))
                .style(theme::button::text_primary_2);

            row!(input, btn).align_y(Vertical::Center).spacing(8)
        };

        let collections = column!(
            search,
            collections,
            rule::horizontal(1.0),
            new,
            rule::horizontal(1.0),
        )
        .spacing(12.0)
        .align_x(Horizontal::Right);

        let actions = dialog_actions(on_save, on_cancel);

        let content = column!(title, collections, actions).spacing(24);

        modal_container(content)
            .width(Length::Fit.max(525))
            .padding([20, 24])
    }
}

fn btn(
    collection: &SimpleCollection,
    hit: &search::Hit,
    init: bool,
    selected: bool,
    theme: &theme::Theme,
) -> impl Widget<Message> {
    let size = P;
    let unicode = Icon::new(collection.icon).unicode();
    let icon = icon(unicode).size(size);

    let name = {
        use iced::widget::{span, text::Rich};

        let segments = search::segments(&collection.name, hit.ranges(0))
            .into_iter()
            .map(|(text, matched)| {
                span(text)
                    .color_maybe(matched.then_some(theme.schema().accent.weak.color))
                    .font(if matched {
                        bold_italic_font()
                    } else {
                        regular_font()
                    })
            });

        Rich::from_iter(segments)
    }
    .ellipsis(text::Ellipsis::End)
    .on_link_click(move |_: ()| Message::Toggle(collection.id))
    .height(Length::Fit.max(20.0));

    let tag = (init != selected)
        .then_some(if selected { "add" } else { "remove" })
        .map(|value| {
            row!(
                space::horizontal(),
                container(sized_medium(value, H8)).padding([2, 6]).style(
                    move |theme: &theme::Theme| {
                        let schema = theme.schema();
                        let base = theme::container::bordered(theme);

                        let color = if selected {
                            schema.success
                        } else {
                            schema.danger
                        };
                        let color = color.base.color;

                        container::Style {
                            text_color: Some(color.into()),
                            border: base.border.color(color),
                            ..base
                        }
                    }
                )
            )
        });

    let content = row!(icon, name, tag)
        .spacing(6)
        .align_y(Vertical::Center)
        .width(Length::Fill);

    let check = checkbox(selected)
        .size(H6)
        .on_toggle(|_| Message::Toggle(collection.id));

    container(
        button(row!(check, content).align_y(Vertical::Center).spacing(12.0))
            .padding([8, 8])
            .on_press(Message::Toggle(collection.id))
            .style(move |theme, status| {
                if selected {
                    theme::button::subtle_2(theme, status)
                } else {
                    theme::button::text_hover(theme, status)
                }
            }),
    )
    .clip(true)
    .style(theme::container::bordered)
}
