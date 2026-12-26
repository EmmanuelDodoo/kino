use crate::utils::{dialog_actions, modal_container, picklist_handle, segment_container, typo::*};
use crate::{Element, Theme, Widget, app, theme};
use core::variants;
use devutils::source::SourceSet;
use iced::{
    Length, Task,
    alignment::{Horizontal, Vertical},
    widget::{self, button, column, operation, pick_list, row, rule, space, text_input},
};
use registry::models::wish::{Wish, WishId, WishKind};

const TEXT_SIZE: f32 = P;
const INPUT_PADDING: [u16; 2] = [6, 10];
const SPACING: u32 = 4;

variants! {
#[derive(Debug, Clone, Copy, PartialEq)]
    pub enum SelectionKind {
        Movie,
        Show,
        Season,
        Episode,
    }
}

impl SelectionKind {
    pub fn to_str(&self) -> &str {
        match self {
            SelectionKind::Movie => "Movie",
            SelectionKind::Show => "Show",
            SelectionKind::Season => "Season",
            SelectionKind::Episode => "Episode",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Name(String),
    Kind(SelectionKind),
    Source(SourceSet),
    Season(String),
    Episode(String),
    SourceId(String),
    Save,
    CloseModal,
}

#[derive(Debug, Clone)]
pub struct State {
    pub id: Option<WishId>,
    name: String,
    season: String,
    season_num: Option<u16>,
    episode: String,
    episode_num: Option<u16>,
    kind: SelectionKind,
    name_input: widget::Id,
    season_input: widget::Id,
    episode_input: widget::Id,
    source: SourceSet,
    source_id: String,
}

impl State {
    pub fn new(source: SourceSet) -> (Self, widget::Id) {
        let name = widget::Id::unique();

        (
            Self {
                id: None,
                name: String::default(),
                season: String::default(),
                episode: String::default(),
                season_num: None,
                episode_num: None,
                kind: SelectionKind::Movie,
                name_input: name.clone(),
                season_input: widget::Id::unique(),
                episode_input: widget::Id::unique(),
                source,
                source_id: String::default(),
            },
            name,
        )
    }

    pub fn edit(wish: &Wish) -> (Self, widget::Id) {
        let name_input = widget::Id::unique();

        let source = SourceSet::from_str(&wish.source);
        let (kind, season_num, episode_num) = match &wish.kind {
            WishKind::Movie { .. } => (SelectionKind::Movie, None, None),
            WishKind::Show { .. } => (SelectionKind::Show, None, None),
            WishKind::Season { number, .. } => (SelectionKind::Season, Some(*number), None),
            WishKind::Episode { season, number, .. } => {
                (SelectionKind::Episode, Some(*season), Some(*number))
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

    fn invalid_name(&self) -> bool {
        self.name.trim().is_empty()
    }

    fn invalid_episode(&self) -> bool {
        self.episode_num.is_none() || self.episode.trim().is_empty()
    }

    fn invalid_season(&self) -> bool {
        self.season_num.is_none() || self.season.trim().is_empty()
    }

    fn invalid(&self) -> bool {
        match self.kind {
            SelectionKind::Show | SelectionKind::Movie => self.invalid_name(),
            SelectionKind::Season => self.invalid_name() || self.invalid_season(),
            SelectionKind::Episode => {
                self.invalid_name() || self.invalid_season() || self.invalid_episode()
            }
        }
    }

    pub fn update(&mut self, message: Message, edit: Option<&Wish>) -> (Task<app::Message>, bool) {
        match message {
            Message::CloseModal => (Task::none(), true),
            Message::Name(name) => {
                self.name = name;
                (Task::none(), false)
            }
            Message::Kind(kind) => {
                self.kind = kind;
                (Task::none(), false)
            }
            Message::Source(source) => {
                self.source = source;
                (Task::none(), false)
            }
            Message::SourceId(id) => {
                self.source_id = id;
                (Task::none(), false)
            }
            Message::Season(season) => {
                self.season = season;
                let value = self.season.trim();

                if value.is_empty() {
                    return (Task::none(), false);
                }

                match value.parse::<u16>() {
                    Ok(value) => {
                        self.season_num = Some(value);
                        (Task::none(), false)
                    }
                    Err(error) => {
                        self.season_num = None;
                        let focus = operation::focus(self.season_input.clone());
                        let msg = app::Message::error(error, true).tasked();

                        (Task::batch([focus, msg]), false)
                    }
                }
            }
            Message::Episode(episode) => {
                self.episode = episode;
                let value = self.episode.trim();

                if value.is_empty() {
                    return (Task::none(), false);
                }

                match value.parse::<u16>() {
                    Ok(value) => {
                        self.episode_num = Some(value);
                        (Task::none(), false)
                    }
                    Err(error) => {
                        self.episode_num = None;
                        let focus = operation::focus(self.episode_input.clone());
                        let msg = app::Message::error(error, true).tasked();

                        (Task::batch([focus, msg]), false)
                    }
                }
            }
            Message::Save => {
                let wish_kind = || match self.kind {
                    SelectionKind::Movie => Ok(WishKind::movie()),
                    SelectionKind::Show => Ok(WishKind::show()),
                    SelectionKind::Season => {
                        let Some(season) = self.season_num else {
                            let msg = app::Message::error("Invalid season number", false).tasked();
                            let focus = operation::focus(self.season_input.clone());

                            return Err(Task::batch([focus, msg]));
                        };

                        Ok(WishKind::season(season))
                    }
                    SelectionKind::Episode => {
                        let Some(season) = self.season_num else {
                            let msg = app::Message::error("Invalid season number", false).tasked();
                            let focus = operation::focus(self.season_input.clone());

                            return Err(Task::batch([focus, msg]));
                        };

                        let Some(episode) = self.episode_num else {
                            let msg = app::Message::error("Invalid episode number", false).tasked();
                            let focus = operation::focus(self.episode_input.clone());

                            return Err(Task::batch([focus, msg]));
                        };

                        Ok(WishKind::episode(season, episode))
                    }
                };

                match self.id {
                    Some(id) => {
                        let Some(wish) = edit else {
                            return (Task::none(), false);
                        };

                        if self.invalid_name() {
                            let msg = app::Message::error("Invalid name", false).tasked();
                            let focus = operation::focus(self.name_input.clone());

                            return (Task::batch([focus, msg]), false);
                        }

                        let kind = match wish_kind() {
                            Ok(kind) => kind,
                            Err(error) => {
                                return (error, false);
                            }
                        };

                        let prev_source = (self.source.to_str() != wish.source)
                            .then(|| SourceSet::from_str(&wish.source));

                        let source_id = self.source.source_id(&self.source_id);

                        let msg = app::Message::Wish(app::WishMessage::Update {
                            wish: id,
                            name: self.name.clone(),
                            kind,
                            source: self.source,
                            prev_source,
                            source_id,
                        })
                        .tasked();

                        (msg, true)
                    }
                    None => {
                        if self.invalid_name() {
                            let msg = app::Message::error("Invalid name", false).tasked();
                            let focus = operation::focus(self.name_input.clone());

                            return (Task::batch([focus, msg]), false);
                        }

                        let kind = match wish_kind() {
                            Ok(kind) => kind,
                            Err(error) => {
                                return (error, false);
                            }
                        };

                        let source = self.source;
                        let source_id = self.source.source_id(&self.source_id);
                        let wish = app::Message::Wish(app::WishMessage::New {
                            name: self.name.clone(),
                            source,
                            kind,
                            source_id,
                        })
                        .tasked();

                        (wish, true)
                    }
                }
            }
        }
    }

    fn kind(&self) -> impl Widget<Message> {
        let label = sized_medium("Type", TEXT_SIZE).style(theme::text::bw);

        let options = SelectionKind::VARIANTS
            .into_iter()
            .map(|kind| {
                let selected = self.kind == *kind;
                let label = sized_medium(kind.to_str(), TEXT_SIZE);

                segment_btn(label, Message::Kind(*kind), selected)
            })
            .flatten()
            .skip(1);

        let content = row(options).align_y(Vertical::Center);

        let kinds = segment_container(content);

        column!(label, kinds).spacing(SPACING)
    }

    fn name(&self) -> impl Widget<Message> {
        let name = match self.kind {
            SelectionKind::Movie => "Movie title",
            _ => "Show title",
        };
        let is_valid_save =
            matches!(self.kind, SelectionKind::Show | SelectionKind::Movie) && !self.invalid_name();

        let label = sized_medium(name, TEXT_SIZE).style(theme::text::bw);

        let input_style = theme::text_input::required_secondary(self.invalid_name());

        let input = text_input("", &self.name)
            .id(self.name_input.clone())
            .on_input(Message::Name)
            .on_submit_maybe(is_valid_save.then_some(Message::Save))
            .font(regular_font())
            .padding(INPUT_PADDING)
            .size(TEXT_SIZE)
            .style(input_style)
            .width(Length::Fill);

        column!(label, input).spacing(SPACING)
    }

    fn child(&self) -> impl Widget<Message> {
        let padding = [3, 6];
        let width = 56;

        match self.kind {
            SelectionKind::Show | SelectionKind::Movie => None,
            SelectionKind::Season => {
                let label = sized_medium("Season", TEXT_SIZE).style(theme::text::bw);
                let input_style = theme::text_input::required_secondary(self.invalid_season());

                let input = text_input("", &self.season)
                    .id(self.season_input.clone())
                    .on_input(Message::Season)
                    .align_x(Horizontal::Right)
                    .font(regular_font())
                    .size(TEXT_SIZE)
                    .padding(padding)
                    .style(input_style)
                    .width(width);

                Some(column!(label, input).spacing(SPACING).boxed())
            }
            SelectionKind::Episode => {
                let season = {
                    let label = sized_medium("Season", TEXT_SIZE).style(theme::text::bw);
                    let input_style = theme::text_input::required_secondary(self.invalid_season());

                    let input = text_input("", &self.season)
                        .id(self.season_input.clone())
                        .on_input(Message::Season)
                        .align_x(Horizontal::Right)
                        .font(regular_font())
                        .size(TEXT_SIZE)
                        .padding(padding)
                        .style(input_style)
                        .width(width);

                    column!(label, input).spacing(SPACING)
                };

                let episode = {
                    let label = sized_medium("Episode", TEXT_SIZE).style(theme::text::bw);
                    let input_style = theme::text_input::required_secondary(self.invalid_episode());

                    let input = text_input("", &self.episode)
                        .id(self.episode_input.clone())
                        .on_input(Message::Episode)
                        .align_x(Horizontal::Right)
                        .font(regular_font())
                        .size(TEXT_SIZE)
                        .padding(padding)
                        .style(input_style)
                        .width(56);

                    column!(label, input).spacing(SPACING)
                };

                Some(
                    row!(season, episode)
                        .spacing(80)
                        .align_y(Vertical::Center)
                        .boxed(),
                )
            }
        }
    }

    fn source(&self) -> impl Widget<Message> {
        let source = {
            let label = sized_medium("Look up on", TEXT_SIZE).style(theme::text::bw);
            let handle = picklist_handle(TEXT_SIZE);

            let source = pick_list(Some(self.source), SourceSet::VARIANTS, |source| {
                source.to_str().to_owned()
            })
            .style(theme::pick_list::default)
            .font(regular_font())
            .on_select(Message::Source)
            .handle(handle)
            .width(250)
            .padding([5, 10])
            .text_size(TEXT_SIZE);

            column!(label, source).spacing(SPACING)
        };

        let id = {
            let label = {
                let label = sized_medium("ID", TEXT_SIZE).style(theme::text::bw);
                let opt = sized_medium("(optional)", TEXT_SIZE / RATIO).style(theme::text::bw);

                row!(label, opt).spacing(4).align_y(Vertical::Center)
            };

            let input = text_input("", &self.source_id)
                .on_input(Message::SourceId)
                .style(theme::text_input::secondary)
                .font(regular_font())
                .size(TEXT_SIZE)
                .padding(INPUT_PADDING)
                .width(250);

            column!(label, input).spacing(SPACING)
        };

        row!(source, space::horizontal(), id).align_y(Vertical::Center)
    }

    pub fn view(&self) -> impl Widget<Message> {
        let header = sized_medium("Add wish", TEXT_SIZE * RATIO);

        let kind = self.kind();

        let actions = column!(dialog_actions(
            (!self.invalid()).then_some(Message::Save),
            Message::CloseModal
        ))
        .align_x(Horizontal::Center)
        .width(Length::Fill);

        let content = column!(kind, self.name(), self.child(), self.source())
            .spacing(12)
            .padding(iced::padding::bottom(20));

        let content = column!(header, content, actions).spacing(10);

        modal_container(content).padding([12, 20]).width(550)
    }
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
