use crate::app::Message;
use crate::config::{Config, HomeAction, PlayerAction, SettingsAction};
use crate::db::Operation;
use crate::theme;
use crate::utils::{
    self, Optional, dialog_actions, empty, modal_container, path_container, picklist_handle,
    trim_path, typo::*,
};
use crate::{Theme, Widget};
use iced::{
    Length, Task,
    alignment::{Horizontal, Vertical},
    font::Family,
    widget::{button, center_x, column, container, pick_list, row, rule, space, text},
};
use registry::models::{Directory, MediaType};
use std::path::{Path, PathBuf};
use widgets::keyboard::{KeyPress, key_area};

use crate::Element;
mod bindings;
mod general;
mod player;

const PADDING: [f32; 2] = [20.0, 24.0];
const TEXT_SIZE: f32 = P;
const INPUT_WIDTH: f32 = 56.0;
const SPACING: f32 = 6.0;
const INPUT_PADDING: [f32; 2] = [3.5, 5.0];
const LIST_PADDING: [f32; 2] = [5.0, 10.0];
const SECTION_SPACING: f32 = 16.0;
const PAGE_WIDTH: f32 = 1000.0;
const HEADER_WIDTH: f32 = PAGE_WIDTH * 1.15;
const SCROLL_SPACING: f32 = 24.0;

#[derive(Debug, Clone, Copy)]
pub enum KeyAction {
    General(Option<HomeAction>),
    Video(Option<PlayerAction>),
    Settings(Option<SettingsAction>),
}

impl KeyAction {
    fn none(&self) -> Self {
        match self {
            Self::Video(_) => Self::Video(None),
            Self::General(_) => Self::General(None),
            Self::Settings(_) => Self::Settings(None),
        }
    }

    fn is_some(&self) -> bool {
        matches!(
            self,
            Self::Video(Some(_)) | Self::Settings(Some(_)) | Self::General(Some(_))
        )
    }

    fn label(&self) -> Option<String> {
        match self {
            Self::Video(action) => action.map(|action| action.label().to_owned()),
            Self::General(action) => action.map(|action| action.label().to_owned()),
            Self::Settings(action) => action.map(|action| action.label().to_owned()),
        }
    }
}

impl From<HomeAction> for KeyAction {
    fn from(value: HomeAction) -> Self {
        Self::General(Some(value))
    }
}

impl From<PlayerAction> for KeyAction {
    fn from(value: PlayerAction) -> Self {
        Self::Video(Some(value))
    }
}

impl From<SettingsAction> for KeyAction {
    fn from(value: SettingsAction) -> Self {
        Self::Settings(Some(value))
    }
}

#[derive(Debug, Clone)]
enum Modal {
    FolderSelection {
        path: PathBuf,
        kind: MediaType,
    },
    CaptureKey {
        action: KeyAction,
        key: Option<KeyPress>,
        conflict: KeyAction,
    },
}

#[derive(Debug, Clone)]
struct ModalState {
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

    fn close(&mut self) -> Task<Message> {
        if self.modal.is_none() {
            Task::done(Message::Back)
        } else {
            self.open = false;
            Task::none()
        }
    }

    fn take(&mut self) -> Option<Modal> {
        self.open = false;
        self.modal.take()
    }

    fn as_ref(&self) -> Option<&Modal> {
        self.modal.as_ref()
    }

    fn as_mut(&mut self) -> Option<&mut Modal> {
        self.modal.as_mut()
    }

    fn view(&self) -> Option<(&Modal, bool)> {
        self.as_ref().map(|modal| (modal, self.open))
    }

    fn capturing_key(&self) -> bool {
        matches!(self.modal, Some(Modal::CaptureKey { .. }))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub enum Page {
    #[default]
    General,
    Video,
    Keybinds,
}

#[derive(Debug, Clone, Copy)]
pub enum FolderSelectionMessage {
    Cancel,
    Reselect,
    Kind(MediaType),
    Submit,
}

#[derive(Debug, Clone)]
pub enum SettingsMessage {
    Goto(Page),
    General(general::Message),
    Player(player::Message),
    Bindings(bindings::Message),
    Save,
    Cancel,
    FolderSelected(Option<PathBuf>),
    FolderSelection(FolderSelectionMessage),
    KeyAction(KeyAction),
    SaveKeyBinding,
    ModalToggled(bool),
    CaptureKey(KeyPress),
    None,
}

#[derive(Debug)]
pub struct Settings {
    config_span_writer: Option<tracing_appender::non_blocking::WorkerGuard>,

    page: Page,
    modal: ModalState,
    general: Box<general::State>,
    player: Box<player::State>,
    bindings: Box<bindings::State>,
}

impl Settings {
    pub fn boot(config: Config, fonts: Vec<Family>) -> (Self, Task<Message>) {
        let mut new = Self::new(config, fonts);
        let scroll = new.update_scroll();
        let dirs = Task::done(Message::FetchDirectories);

        let tasks = Task::batch([scroll, dirs]);

        (new, tasks)
    }

    fn new(config: Config, fonts: Vec<Family>) -> Self {
        let Config {
            video,
            general,
            keystore,
            span_writer,
        } = config;
        let general = general::State::new(general);
        let player = player::State::new(video, fonts);
        let bindings = bindings::State::new(keystore);

        Self {
            config_span_writer: span_writer,
            general: Box::new(general),
            player: Box::new(player),
            bindings: Box::new(bindings),
            page: Page::default(),
            modal: ModalState::none(),
        }
    }

    pub fn update(&mut self, message: SettingsMessage) -> Task<Message> {
        match message {
            SettingsMessage::None => Task::none(),
            SettingsMessage::Goto(page) => self.goto(page),
            SettingsMessage::ModalToggled(opened) => {
                if opened {
                    self.update_scroll()
                } else {
                    self.close_modal()
                }
            }
            SettingsMessage::Cancel => self.cancel(),
            SettingsMessage::Save => Task::done(Message::SaveSettings),
            SettingsMessage::General(gsg) => self.general.update(gsg),
            SettingsMessage::Player(psg) => self.player.update(psg),
            SettingsMessage::Bindings(bsg) => {
                let Some(action) = self.bindings.update(bsg) else {
                    return Task::none();
                };
                let modal = Modal::CaptureKey {
                    conflict: action.none(),
                    action,
                    key: None,
                };

                self.modal.open(modal);
                self.update_scroll()
            }
            SettingsMessage::KeyAction(action) => {
                if let Some(Modal::CaptureKey { action: old, .. }) = self.modal.as_mut() {
                    *old = action
                }

                Task::none()
            }
            SettingsMessage::SaveKeyBinding => {
                let Some(Modal::CaptureKey {
                    action,
                    key,
                    conflict: _unused,
                }) = self.modal.take()
                else {
                    return Task::none();
                };

                match action {
                    KeyAction::General(action) => {
                        if let Some((action, key)) = action.zip(key) {
                            self.bindings.insert_home(key, action);
                        }
                    }
                    KeyAction::Video(action) => {
                        if let Some((action, key)) = action.zip(key) {
                            self.bindings.insert_player(key, action);
                        }
                    }
                    KeyAction::Settings(action) => {
                        if let Some((action, key)) = action.zip(key) {
                            self.bindings.insert_settings(key, action);
                        }
                    }
                }

                self.update_scroll()
            }
            SettingsMessage::CaptureKey(key) => {
                self.captured_key(key);
                Task::none()
            }
            SettingsMessage::FolderSelected(folder) => {
                let Some(folder) = folder else {
                    return Task::none();
                };

                let modal = Modal::FolderSelection {
                    path: folder,
                    kind: MediaType::Movies,
                };

                self.modal.open(modal);

                self.update_scroll()
            }
            SettingsMessage::FolderSelection(fsg) => match fsg {
                FolderSelectionMessage::Cancel => self.cancel(),
                FolderSelectionMessage::Reselect => pick_task(),
                FolderSelectionMessage::Kind(new) => {
                    if let Some(Modal::FolderSelection { kind, .. }) = self.modal.as_mut() {
                        *kind = new;
                    }

                    Task::none()
                }
                FolderSelectionMessage::Submit => {
                    let Some(Modal::FolderSelection { path, kind }) = self.modal.take() else {
                        return self.update_scroll();
                    };

                    let path = path.canonicalize().unwrap().display().to_string();
                    let path = path
                        .strip_prefix(r"\\?\")
                        .map(ToOwned::to_owned)
                        .unwrap_or(path);

                    if self.general.contains_dir(&path) {
                        return self.update_scroll();
                    }

                    self.general.push_dir(path, kind);

                    self.update_scroll()
                }
            },
        }
    }

    pub fn view(&self) -> Element<'_, SettingsMessage> {
        let content = container(
            row!(self.side(), self.content_area())
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(4),
        );

        match self.modal.view() {
            None => content.boxed(),
            Some((view, opened)) => {
                let modal = |overlay| {
                    widgets::modal(content, overlay)
                        .on_blur(SettingsMessage::Cancel)
                        .toggle(opened)
                        .on_complete(SettingsMessage::ModalToggled)
                        .center()
                        .boxed()
                };

                match view {
                    Modal::FolderSelection { path, kind } => {
                        let overlay = draw_folder_selection(path, kind);

                        modal(overlay)
                    }
                    Modal::CaptureKey {
                        action,
                        key,
                        conflict,
                    } => {
                        let overlay = draw_capture_key(action, key, conflict);
                        modal(overlay)
                    }
                }
            }
        }
    }

    fn side(&self) -> Element<'_, SettingsMessage> {
        let header = {
            let text = h4("Settings");

            container(text).padding([5, 10]).align_y(Vertical::Center)
        };

        let options = column!(
            side_button(
                "General",
                SettingsMessage::Goto(Page::General),
                matches!(self.page, Page::General)
            ),
            side_button(
                "Video Player",
                SettingsMessage::Goto(Page::Video),
                matches!(self.page, Page::Video)
            ),
            side_button(
                "Key Bindings",
                SettingsMessage::Goto(Page::Keybinds),
                matches!(self.page, Page::Keybinds)
            ),
        )
        .spacing(20);

        let content = column!(header, space::vertical().height(20.0), options)
            .padding(iced::Padding::ZERO.left(12))
            .width(275.0)
            .height(Length::Fill);

        let content = container(content);

        content.boxed()
    }

    fn content_area(&self) -> impl Widget<SettingsMessage> {
        let top = match self.page {
            Page::General => self.general.top().map(SettingsMessage::General).boxed(),
            Page::Video => self.player.top().map(SettingsMessage::Player).boxed(),
            Page::Keybinds => self.bindings.top().map(SettingsMessage::Bindings).boxed(),
        };

        let top = center_x(
            column!(top, horizontal_rule())
                .spacing(8)
                .width(HEADER_WIDTH),
        );

        let content = match self.page {
            Page::General => self.general.view().map(SettingsMessage::General).boxed(),
            Page::Video => self
                .player
                .view(self.theme_ref())
                .map(SettingsMessage::Player)
                .boxed(),
            Page::Keybinds => self
                .bindings
                .view(self.theme_ref())
                .map(SettingsMessage::Bindings)
                .boxed(),
        };


        let actions = dialog_actions(SettingsMessage::Save, SettingsMessage::Cancel);

        let content = column!(top, content, actions)
            .height(Length::Fill)
            .spacing(16)
            .padding([40, 80]);

        container(content)
            .clip(true)
            .height(Length::Fill)
            .width(Length::Fill)
    }

    fn update_scroll(&mut self) -> Task<Message> {
        match self.page {
            Page::General => self.general.update_scroll(),
            Page::Video => self.player.update_scroll(),
            Page::Keybinds => self.bindings.update_scroll(),
        }
    }

    fn close_modal(&mut self) -> Task<Message> {
        match self.modal.take() {
            None => Task::done(Message::Back),
            Some(Modal::FolderSelection { .. }) | Some(Modal::CaptureKey { .. }) => {
                self.update_scroll()
            }
        }
    }

    fn cancel(&mut self) -> Task<Message> {
        self.modal.close()
    }

    fn goto(&mut self, page: Page) -> Task<Message> {
        self.general.clear_search();
        self.player.clear_search();
        self.bindings.clear_search();
        self.page = page;

        self.update_scroll()
    }

    fn walk_up(&mut self) -> Task<Message> {
        let new = match self.page {
            Page::General => Page::Keybinds,
            Page::Video => Page::General,
            Page::Keybinds => Page::Video,
        };

        self.goto(new)
    }

    fn walk_down(&mut self) -> Task<Message> {
        let new = match self.page {
            Page::General => Page::Video,
            Page::Video => Page::Keybinds,
            Page::Keybinds => Page::General,
        };

        self.goto(new)
    }

    fn captured_key(&mut self, key: KeyPress) {
        if let Some(Modal::CaptureKey {
            key: old,
            action,
            conflict,
        }) = self.modal.as_mut()
        {
            match action {
                KeyAction::Video(new) => {
                    let new = new.as_ref();
                    let current = self.bindings.get_player(&key);

                    *conflict = if current.is_some() && current != new {
                        KeyAction::Video(current.cloned())
                    } else {
                        action.none()
                    };
                }
                KeyAction::General(new) => {
                    let new = new.as_ref();
                    let current = self.bindings.get_home(&key);

                    *conflict = if current.is_some() && current != new {
                        KeyAction::General(current.cloned())
                    } else {
                        action.none()
                    };
                }
                KeyAction::Settings(new) => {
                    let new = new.as_ref();
                    let current = self.bindings.get_settings(&key);

                    *conflict = if current.is_some() && current != new {
                        KeyAction::Settings(current.cloned())
                    } else {
                        action.none()
                    };
                }
            };

            *old = Some(key);
        }
    }

    pub fn capturing_key(&self) -> bool {
        self.modal.capturing_key()
    }

    pub fn search(&self) -> Task<Message> {
        match self.page {
            Page::General => self.general.focus_search(),
            Page::Video => self.player.focus_search(),
            Page::Keybinds => self.bindings.focus_search(),
        }
    }

    pub fn action(&mut self, action: SettingsAction) -> Task<Message> {
        match action {
            SettingsAction::Cancel => self.cancel(),
            SettingsAction::Up => self.walk_up(),
            SettingsAction::Down => self.walk_down(),
            SettingsAction::Search => self.search(),
        }
    }

    pub fn fetched_directories(&mut self, dirs: Vec<Directory>) {
        self.general.fetched_directories(dirs);
    }

    pub fn save(
        self,
    ) -> (
        Config,
        impl Iterator<Item = (Directory, Option<Operation>, bool, bool)>,
    ) {
        let (general, directories) = self.general.save();
        let video = self.player.save();
        let keystore = self.bindings.save();
        let config = Config {
            general,
            video,
            keystore,
            span_writer: self.config_span_writer,
        };

        (config, directories)
    }

    pub fn theme_ref(&self) -> &Theme {
        self.general.theme_ref()
    }
}

fn side_button<'a>(
    value: &'a str,
    message: SettingsMessage,
    current: bool,
) -> Element<'a, SettingsMessage> {
    let text = bold(value);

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
            .on_press(message),
    )
    .clip(true)
    .height(Length::Fit.max(48.0))
    .boxed()
}

async fn pick_folder() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .pick_folder()
        .await
        .map(|handle| handle.path().to_path_buf())
}

fn pick_task() -> Task<Message> {
    Task::perform(pick_folder(), |folder| {
        Message::Settings(SettingsMessage::FolderSelected(folder))
    })
}

fn draw_folder_selection<'a>(path: &'a Path, kind: &'a MediaType) -> Element<'a, SettingsMessage> {
    let size = TEXT_SIZE;

    let header = label(
        "Add media folder",
        "Kino scans this folder and keeps it in your library.",
    );

    let folder = {
        let path = trim_path(path, 3);

        let path = path_container(path, size / RATIO, true).width(Length::Fill);

        let label = sized_medium("Folder", size);

        let reselect = button(sized_medium("Browse...", size))
            .padding([5, 12])
            .on_press(SettingsMessage::FolderSelection(
                FolderSelectionMessage::Reselect,
            ))
            .style(theme::button::subtle_2);

        let path = row!(path, reselect).align_y(Vertical::Center).spacing(8);

        column!(label, path).spacing(2)
    };

    let kind = {
        let header = sized_medium("Contains", size);

        let kinds = {
            let height = 80;
            let is_movie = *kind == MediaType::Movies;
            let active = |theme: &Theme, status: button::Status| {
                let schema = theme.schema();
                let base = theme::button::primary(theme, status);
                let border = base.border.width(1.250).color(schema.primary.weak.color);
                let background = schema.primary.weak.color.scale_alpha(0.15);

                button::Style {
                    background: Some(background.into()),
                    text_color: schema.background.base.text,
                    border,
                    ..base
                }
            };

            let inactive = |theme: &Theme, status| {
                let schema = theme.schema();
                let base = theme::button::text(theme, status);
                let border = base.border.width(1.250).color(schema.background.weak.color);

                button::Style {
                    text_color: schema.background.base.text,
                    border,
                    ..base
                }
            };

            let movie = button(label("Movies", "Each video file is a film"))
                .height(height)
                .on_press(FolderSelectionMessage::Kind(MediaType::Movies))
                .padding([8, 12])
                .style(if is_movie { active } else { inactive });

            let shows = button(label(
                "TV shows",
                "Each subfolder is a show, with seasons inside",
            ))
            .height(height)
            .on_press(FolderSelectionMessage::Kind(MediaType::Shows))
            .padding([8, 12])
            .style(if is_movie { inactive } else { active });

            row!(movie, shows).spacing(16)
        };

        column!(header, kinds).spacing(4)
    }
    .map(SettingsMessage::FolderSelection);

    let actions = center_x(dialog_actions(
        SettingsMessage::FolderSelection(FolderSelectionMessage::Submit),
        SettingsMessage::FolderSelection(FolderSelectionMessage::Cancel),
    ));

    let content = column!(header, folder, kind, actions).spacing(24);

    modal_container(content)
        .width(550)
        .padding([12, 20])
        .boxed()
}

fn draw_capture_key<'a>(
    action: &'a KeyAction,
    keypress: &'a Option<KeyPress>,
    conflict: &'a KeyAction,
) -> Element<'a, SettingsMessage> {
    let size = TEXT_SIZE;

    let header = {
        let description = action
            .label()
            .map(|label| format!("Openend from \"{label}\""));
        label("Add shortcut".to_owned(), description)
    };

    let is_modifier = keypress
        .as_ref()
        .map(|key| key.is_modifier())
        .unwrap_or_default();
    let key = match keypress {
        Some(keypress) => {
            let keypress = captured_label(keypress).boxed();
            container(keypress)
        }
        None => container(sized_regular("Press a Key", size).boxed()),
    }
    .center_x(Length::Fill)
    .center_y(40)
    .height(80)
    .width(Length::Fill)
    .padding([2, 4])
    .style(move |theme: &Theme| {
        let color = if is_modifier {
            theme.schema().primary.base.color
        } else {
            theme.schema().secondary.strong.color
        };
        let default = theme::container::transparent(theme);
        let border = default.border.color(color).width(1.5);

        container::Style { border, ..default }
    });

    let key = key_area(key).on_press(|key| Some(SettingsMessage::CaptureKey(key)));

    let has_conflict = conflict.is_some();

    let conflict = {
        fn to_conflict<T: std::fmt::Display>(action: T) -> impl Widget<SettingsMessage> {
            medium(format!(
                "Conflicts with \"{action}\". Adding it here removes it from there."
            ))
            .size(TEXT_SIZE / RATIO)
            .style(theme::text::warning)
        }

        match conflict {
            KeyAction::General(Some(action)) => to_conflict(action).boxed(),
            KeyAction::Video(Some(action)) => to_conflict(action).boxed(),
            KeyAction::Settings(Some(action)) => to_conflict(action).boxed(),
            _ => empty(),
        }
    };

    let key = column!(key).spacing(4.0);

    let key = if has_conflict {
        key.push(conflict)
    } else {
        key
    };

    let (action, set_action) = {
        let label = label("Action", None);
        let padding = [5, 12];

        let (lst, set): (Element<'_, SettingsMessage>, bool) = match action {
            KeyAction::General(selected) => (
                pick_list(*selected, HomeAction::VARIANTS, ToString::to_string)
                    .style(theme::pick_list::default)
                    .font(regular_font())
                    .on_select(|action| {
                        SettingsMessage::KeyAction(KeyAction::General(Some(action)))
                    })
                    .handle(picklist_handle(size))
                    .padding(padding)
                    .text_size(size)
                    .boxed(),
                selected.is_some(),
            ),
            KeyAction::Video(selected) => (
                pick_list(*selected, PlayerAction::VARIANTS, ToString::to_string)
                    .style(theme::pick_list::default)
                    .on_select(|action| SettingsMessage::KeyAction(KeyAction::Video(Some(action))))
                    .font(regular_font())
                    .handle(picklist_handle(size))
                    .padding(padding)
                    .text_size(size)
                    .boxed(),
                selected.is_some(),
            ),
            KeyAction::Settings(selected) => (
                pick_list(*selected, SettingsAction::VARIANTS, ToString::to_string)
                    .style(theme::pick_list::default)
                    .font(regular_font())
                    .on_select(|action| {
                        SettingsMessage::KeyAction(KeyAction::Settings(Some(action)))
                    })
                    .handle(picklist_handle(size))
                    .padding(padding)
                    .text_size(size)
                    .boxed(),
                selected.is_some(),
            ),
        };

        (column!(label, lst).spacing(4.0), set)
    };

    let set = set_action && keypress.as_ref().map(|key| !key.is_modifier()).unwrap_or_default();

    let content = column!(header, key, action).spacing(24);

    let btns = {
        let save = if has_conflict { "Reassign" } else { "Save" };

        let save = button(medium(save))
            .style(theme::styles::button::primary)
            .on_press_maybe(set.then_some(SettingsMessage::SaveKeyBinding));

        let cancel = button(medium("Cancel"))
            .style(theme::styles::button::neutral)
            .on_press(SettingsMessage::Cancel);

        utils::dialog_buttons(save, cancel)
    };

    let content = column!(content, btns).spacing(40);

    modal_container(content)
        .width(500)
        .padding([12, 20])
        .boxed()
}

fn label<'a, Message: 'a, T: text::IntoFragment<'a>>(
    label: T,
    description: impl Optional<T>,
) -> impl Widget<Message> {
    let description = description
        .option()
        .map(|description| sized_medium(description, TEXT_SIZE / RATIO).style(theme::text::bw));

    column!(sized_medium(label, TEXT_SIZE), description)
        .spacing(2)
        .width(Length::Fit.max(450))
}

fn section_label<'a>(label: impl text::IntoFragment<'a>) -> text::Text<'a, Theme> {
    sized_bold(label, TEXT_SIZE)
}

fn section<'a, Message: 'a>(
    label: &'a str,
    content: impl Widget<Message> + 'a,
) -> Element<'a, Message> {
    let header = section_label(label);

    let content = container(content)
        .padding(PADDING)
        .style(theme::container::bw);

    column!(header, content).spacing(SPACING).boxed()
}

fn horizontal_rule<'a, Message: 'a>() -> Element<'a, Message> {
    rule::horizontal(1.0).boxed()
}

fn toggler<'a, Message: 'a + Clone>(is_checked: bool) -> widgets::Toggler<'a, Message, Theme> {
    utils::toggler(is_checked).style(theme::toggler::primary_inv)
}

pub fn segmented<'a, Message: 'a + Clone, T: iced::widget::text::IntoFragment<'a>>(
    options: impl IntoIterator<Item = (T, Message, bool)>,
) -> impl Widget<Message> + 'a {
    let options = options
        .into_iter()
        .map(|(label, on_select, selected)| {
            let content = button(sized_medium(label, H7))
                .padding([6, 10])
                .on_press(on_select)
                .style(move |theme: &Theme, status| {
                    let radius = theme.schema().radii.fields * 0.4;
                    let base = if selected {
                        theme::button::subtle_primary(theme, status)
                    } else {
                        theme::button::subtle_2(theme, status)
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
    crate::utils::input_actions(value, sub, add, TEXT_SIZE)
}

fn captured_label<'a>(key: &KeyPress) -> impl Widget<SettingsMessage> + 'a {
    let label = if key.is_modifier() {
        key.modifiers.map(|modifier| format!("{modifier} + ..."))
    } else {
        Some(key.label())
    };

    let content = label.map(|label| mono(label).size(TEXT_SIZE));

    let content = container(content)
        .padding([4, 10])
        .style(|theme| {
            let default = theme::container::bordered(theme);
            let border = default.border.width(1.5);

            container::Style { border, ..default }
        })
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center);

    content
}

pub fn segmented_label<'a, Message: 'a>(
    label: &'a str,
    ranges: &[std::ops::Range<usize>],
    description: Option<(&'a str, &[std::ops::Range<usize>])>,
    theme: &Theme,
) -> impl Widget<Message> + 'a {
    use iced::widget::{span, text::Rich};

    fn segments<'a, Message: 'a>(
        text: &'a str,
        ranges: &[std::ops::Range<usize>],
        theme: &Theme,
        description: bool,
    ) -> iced::widget::text::Rich<'a, (), Message, Theme> {
        let color = |matched: bool| {
            if matched {
                Some(theme.schema().accent.weak.color)
            } else {
                description.then(|| theme::text::bw(theme).color).flatten()
            }
        };

        let segments = utils::search::segments(text, ranges)
            .into_iter()
            .map(|(text, matched)| {
                span(text)
                    .size(if description {
                        TEXT_SIZE / RATIO
                    } else {
                        TEXT_SIZE
                    })
                    .color_maybe(color(matched))
                    .font(if matched {
                        medium_italic_font()
                    } else {
                        medium_font()
                    })
            });

        Rich::<'_, (), Message, Theme>::from_iter(segments)
    }

    let label = segments(label, ranges, theme, false);

    let description =
        description.map(|(description, ranges)| segments(description, ranges, theme, true));

    column!(label, description)
        .spacing(2)
        .width(Length::Fit.max(450))
}

fn search_input<'a, Message: 'a + Clone>(
    query: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    on_clear: impl Optional<Message>,
    id: impl Optional<iced::widget::Id>,
) -> impl Widget<Message> + 'a {
    utils::search_input(
        query,
        TEXT_SIZE,
        on_input,
        on_clear,
        "Search settings...",
        400,
        id,
    )
}
