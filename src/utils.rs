use std::path::{Path, PathBuf};

use crate::config::SubtitleDescription;
pub use length::InterpolableLength;
pub mod collection_add;
pub mod icons;
pub mod search;
pub mod typo;
use crate::theme::{self, Theme};
use crate::{Element, Widget};
pub use scrollable::scrollable;
pub use tooltip::tooltip;

pub fn scroll_to<T>(
    id: impl Into<iced::widget::Id>,
    offset: impl Into<iced::widget::scrollable::AbsoluteOffset<Option<f32>>>,
) -> iced::Task<T> {
    iced::widget::operation::scrollable::scroll_to(
        id,
        offset,
        iced::widget::operation::Animation::Instant,
    )
}

pub fn toggler<'a, Message, Theme: iced::widget::toggler::Catalog>(
    is_checked: bool,
) -> widgets::toggler::Toggler<'a, Message, Theme> {
    widgets::toggler::Toggler::new(is_checked).size(typo::H6)
}

/// Returns an empty [`iced::Element`].
pub fn empty<'a, Message: 'a>() -> Element<'a, Message> {
    iced::widget::Space::new().width(0).height(0).boxed()
}

pub trait Optional<T: Sized> {
    fn option(self) -> Option<T>;
}

impl<T: Sized> Optional<T> for T {
    fn option(self) -> Option<T> {
        Some(self)
    }
}

impl<T: Sized + Optional<T>> Optional<T> for Option<T> {
    fn option(self) -> Option<T> {
        self
    }
}

pub fn dialog_actions<'a, Message: 'a + Clone>(
    save_msg: impl Optional<Message>,
    cancel_msg: impl Optional<Message>,
) -> impl Widget<Message> + 'a {
    use iced::widget::button;

    let save = button(typo::medium("Save"))
        .style(theme::styles::button::primary)
        .on_press_maybe(save_msg.option());
    let cancel = button(typo::medium("Cancel"))
        .style(theme::styles::button::neutral)
        .on_press_maybe(cancel_msg.option());

    dialog_buttons(save, cancel)
}

pub fn dialog_buttons<'a, Message: 'a + Clone, P: Widget<Message> + 'a, C: Widget<Message> + 'a>(
    primary: iced::widget::Button<'a, Message, P, Theme>,
    cancel: iced::widget::Button<'a, Message, C, Theme>,
) -> impl Widget<Message> + 'a {
    use iced::widget::{row, space};
    let padding = [6, 12];

    row!(
        space::horizontal(),
        cancel.padding(padding),
        primary.padding(padding),
        space::horizontal()
    )
    .spacing(60)
    .width(iced::Length::Fill)
    .align_y(iced::alignment::Vertical::Center)
}

pub fn path_container<'a, Message>(
    path: impl iced::widget::text::IntoFragment<'a>,
    text_size: f32,
    rtl: bool,
) -> iced::widget::Container<'a, impl Widget<Message>, Theme> {
    use iced::widget::text;
    let ellipsis = if rtl {
        text::Ellipsis::Start
    } else {
        text::Ellipsis::End
    };

    let path = widgets::marquee(path)
        .size(text_size)
        .ellipsis(ellipsis)
        .font(typo::mono_font())
        .direction(rtl);

    iced::widget::container(path)
        .width(iced::Length::Fit.max(250))
        .style(|theme: &Theme| {
            let color = theme.schema().secondary.weak.color;
            let default = theme::styles::container::transparent(theme);
            let border = default.border.color(color).width(1.0);

            iced::widget::container::Style { border, ..default }
        })
        .padding([4, 8])
}

pub fn modal_container<'a, Message: 'a>(
    content: impl Widget<Message>,
) -> iced::widget::Container<'a, impl Widget<Message>, Theme> {
    use iced::alignment::{Horizontal, Vertical};
    use iced::widget::container;

    container(content)
        .padding([8, 12])
        .style(|theme: &Theme| {
            let schema = theme.schema();
            let base = theme::styles::container::bb(theme);

            container::Style {
                border: base.border.width(0.75).color(schema.neutral.weak.color),
                ..base
            }
        })
        .clip(true)
        .align_y(Vertical::Center)
        .align_x(Horizontal::Center)
}

pub fn picklist_handle(size: f32) -> iced::widget::pick_list::Handle {
    use iced::widget::{pick_list, text};

    let up = pick_list::Icon {
        font: icons::FONT,
        code_point: icons::CHEV_UP,
        size: Some(size.into()),
        line_height: Some(text::LineHeight::Relative(1.0)),
        shaping: text::Shaping::Basic,
    };

    let down = pick_list::Icon {
        font: icons::FONT,
        code_point: icons::CHEV_DOWN,
        size: Some(size.into()),
        line_height: Some(text::LineHeight::Relative(1.0)),
        shaping: text::Shaping::Basic,
    };

    pick_list::Handle::Dynamic {
        closed: down,
        open: up,
    }
}

pub fn input_actions<'a, Message: 'a + Clone>(
    value: impl iced::widget::text::IntoFragment<'a>,
    sub: impl Optional<Message>,
    add: impl Optional<Message>,
    size: f32,
) -> impl Widget<Message> + 'a {
    use iced::Length;
    use iced::alignment::{Horizontal, Vertical};
    use iced::widget::{button, container, row, rule};
    use typo::*;

    let style = |theme: &Theme, status: button::Status| {
        let base = theme::button::subtle_inv(theme, status);

        button::Style {
            background: None,
            ..base
        }
    };

    let vert = || rule::vertical(1.15).boxed();

    let padding = [3, 8];
    let sub = button(sized_medium("-", size))
        .padding(padding)
        .style(style)
        .on_press_maybe(sub.option())
        .boxed();
    let add = button(sized_medium("+", size))
        .padding(padding)
        .style(style)
        .on_press_maybe(add.option())
        .boxed();

    let value = container(sized_medium(value, size / typo::RATIO))
        .align_x(Horizontal::Center)
        .padding([4, 10])
        .width(Length::Fit.min(56))
        .boxed();

    let content = [sub, vert(), value, vert(), add];

    let content = row(content).align_y(Vertical::Center);

    segment_container(content)
}

pub fn sample_colors<'a, Message: 'a + Clone>(
    samples: impl IntoIterator<Item = iced::Color>,
    on_press: impl Fn(String) -> Message + 'a,
    current: Option<iced::Color>,
    size: u32,
) -> impl Widget<Message> + 'a {
    use iced::{
        Color,
        alignment::Vertical,
        widget::{button, container, row, space},
    };

    let is_equal = move |value: Color| {
        current
            .map(|current| Color { a: 1.0, ..current } == Color { a: 1.0, ..value })
            .unwrap_or_default()
    };

    let samples =
        samples.into_iter().map(|color| {
            button(
                container(container(space()).width(size).height(size).style(
                    move |theme: &Theme| {
                        let default = theme::container::text(theme);

                        container::Style {
                            background: Some(color.into()),
                            ..default
                        }
                    },
                ))
                .padding(3)
                .style(move |theme| {
                    if is_equal(color) {
                        let default = theme::container::text(theme);
                        let border = default
                            .border
                            .width(1.0)
                            .rounded(default.border.radius * 1.414)
                            .color(theme.schema().primary.base.color);

                        container::Style { border, ..default }
                    } else {
                        theme::container::transparent(theme)
                    }
                }),
            )
            .padding(0)
            .style(theme::button::text)
            .on_press(on_press(color.to_string()))
        });

    row(samples).align_y(Vertical::Center).spacing(6)
}

pub fn trim_path(path: &Path, components: usize) -> String {
    let path = path
        .components()
        .rev()
        .take(components)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<PathBuf>();
    let path = path.display().to_string();
    path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
}

pub fn draw_subtitles<'a, Message: 'a>(
    subtitles: &'a str,
    description: &'a SubtitleDescription,
    scale: f32,
) -> impl Widget<Message> + 'a {
    use iced::alignment::{Horizontal, Vertical};
    use iced::font::Font;
    use iced::widget::container;

    let SubtitleDescription {
        size,
        color,
        font,
        background_color,
    } = description;

    let size = ((*size as f32) * scale).max(5.0);
    let font = Font::with_family(font.as_str());

    let content = typo::regular(subtitles)
        .size(size)
        .color(*color)
        .font(font)
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center);

    let subtitles = container(content)
        .align_y(Vertical::Center)
        .padding([4, 10])
        .style(move |theme| {
            let base = theme::styles::container::transparent(theme);
            let border = base.border.rounded(5);

            container::Style {
                background: Some((*background_color).into()),
                text_color: None,
                border,
                ..base
            }
        });

    subtitles
}

pub fn segment_container<'a, W>(content: W) -> iced::widget::Container<'a, W, Theme> {
    use iced::Length;
    use iced::widget::container;

    container(content)
        .padding([1, 1])
        .clip(true)
        .height(Length::Shrink)
        .style(|theme: &Theme| {
            let base = theme::container::transparent(theme);
            let color = theme.schema().neutral.base.color;

            container::Style {
                border: base.border.width(1.25).color(color).rounded(4),
                ..base
            }
        })
}

pub fn search_input<'a, Message: 'a + Clone>(
    query: &'a str,
    size: f32,
    on_input: impl Fn(String) -> Message + 'a,
    on_clear: impl Optional<Message>,
    placeholder: impl Optional<&'a str>,
    width: impl Into<iced::Length>,
    id: impl Optional<iced::widget::Id>,
) -> impl Widget<Message> + 'a {
    use iced::widget::{button, row, space, stack, text_input};
    use iced::{Length, alignment::Vertical};

    let on_clear = on_clear.option().map(|on_clear| {
        button(icons::icon(icons::CANCEL).size(size))
            .padding(0)
            .on_press(on_clear)
            .style(theme::button::text)
    });

    let has_clear = on_clear.is_some();

    let v_padding = 5.0;
    let h_padding = 5.0;
    let padding = iced::padding::vertical(v_padding)
        .left(h_padding + (size * 1.5))
        .right(if has_clear {
            (size * 1.25) + h_padding
        } else {
            h_padding
        });

    let placeholder = placeholder.option().unwrap_or("Search...");
    let input = text_input(placeholder, query)
        .on_input(on_input)
        .width(width)
        .size(size)
        .font(typo::medium_font())
        .padding(padding);

    let input = match id.option() {
        Some(id) => input.id(id),
        None => input,
    };

    let search = icons::icon(icons::SEARCH).size(size);

    let icons = row!(search, space::horizontal(), on_clear)
        .height(Length::Fill)
        .padding([v_padding, h_padding])
        .align_y(Vertical::Center);

    stack![input, icons]
}

pub mod scrollable {
    use crate::Theme;
    pub use iced::widget::scrollable::*;

    pub fn scrollable<'a, Message, W>(
        content: W,
    ) -> iced::widget::Scrollable<'a, Message, W, Theme> {
        iced::widget::scrollable(content)
            .auto_scroll(true)
            .direction(iced::widget::scrollable::Direction::Vertical(scrollbar()))
    }

    pub fn scrollbar() -> iced::widget::scrollable::Scrollbar {
        iced::widget::scrollable::Scrollbar::new()
            .width(5)
            .scroller_width(5)
    }
}

#[derive(Debug, Clone)]
pub struct Scroll {
    pub id: iced::widget::Id,
    pub offset: iced::widget::operation::scrollable::AbsoluteOffset,
}

impl Scroll {
    pub fn new() -> Self {
        Self {
            id: iced::widget::Id::unique(),
            offset: iced::widget::operation::scrollable::AbsoluteOffset::default(),
        }
    }

    pub fn scroll_to(&self) -> iced::Task<crate::app::Message> {
        scroll_to(self.id.clone(), self.offset)
    }
}

impl Default for Scroll {
    fn default() -> Self {
        Self::new()
    }
}

fn _convert_color_str(input: &str) -> Option<u32> {
    if input.is_empty() {
        return None;
    }

    let input = input.trim();

    let color = if input.contains(",") {
        let values = input
            .trim_start_matches("rgb(")
            .trim_end_matches(")")
            .split(",")
            .enumerate()
            .filter_map(|(idx, value)| {
                if idx != 3 {
                    value.trim().parse::<u8>().ok()
                } else {
                    match value.trim().parse::<u8>().ok() {
                        Some(alpha) => Some(alpha),
                        None => {
                            let alpha = value.trim().parse::<f32>().ok()?;
                            let alpha = alpha.max(0.0);

                            Some((255.0 * alpha).trunc() as u8)
                        }
                    }
                }
            })
            .collect::<Vec<u8>>();

        if values.len() < 3 || values.len() > 4 {
            return None;
        }

        let r = *values.first()? as u32;
        let g = *values.get(1)? as u32;
        let b = *values.get(2)? as u32;
        let a = values.get(3).copied().unwrap_or(255) as u32;

        (r << 24) | (g << 16) | (b << 8) | a
    } else if input.contains("#") {
        u32::from_str_radix(input.trim_start_matches("#"), 16).ok()?
    } else {
        u32::from_str_radix(input.trim(), 16).ok()?
    };

    Some(color)
}

fn _u32_to_rgba(color: u32) -> iced::Color {
    let r = (color & 0xff000000) >> 24;
    let g = (color & 0x00ff0000) >> 16;
    let b = (color & 0x0000ff00) >> 8;
    let a = color & 0xff;

    let a = (a as f32) / 255.0;

    iced::color!(r as u8, g as u8, b as u8, a)
}

/// Duration as a String in format `00:00:00`
pub fn duration_string(duration: u64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        duration / 3600,
        (duration % 3600) / 60,
        (duration % 3600) % 60,
    )
}

pub fn rand_u32() -> u32 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .subsec_millis()
}

#[derive(Debug)]
pub struct FontState {
    pub state: widgets::font_selection::State,
    pub selected: Option<iced::font::Family>,
}

impl FontState {
    pub fn new(fonts: Vec<iced::font::Family>, default: &String) -> Self {
        let selected = fonts
            .iter()
            .find(|family| family.to_string() == *default)
            .copied();
        let state = widgets::font_selection::State::new(fonts);

        Self { state, selected }
    }
}

pub mod tooltip {
    use super::typo;
    use crate::Widget;
    use crate::theme;
    use iced::widget::{self, container, text};

    pub fn tooltip<'a, Message: 'a>(
        content: impl Widget<Message>,
        label: impl text::IntoFragment<'a>,
    ) -> widget::Tooltip<impl Widget<Message>, impl Widget<Message>> {
        use iced::Length;
        use iced::Shadow;
        use iced::widget::tooltip;

        tooltip(
            content,
            container(typo::sized_medium(label, typo::H8))
                .clip(true)
                .width(Length::Fit.max(350))
                .height(Length::Fit.max(100))
                .padding([5, 10])
                .style(|theme: &crate::Theme| {
                    let schema = theme.schema();
                    let color = schema.neutral.strong.color;
                    let default = theme::styles::container::nw(theme);
                    let shadow = Shadow {
                        color,
                        blur_radius: schema.radii.boxes,
                        offset: [0.0, 0.0].into(),
                    };

                    container::Style { shadow, ..default }
                }),
        )
        .delay(iced::time::Duration::from_millis(500))
        .gap(2.0)
    }
}

mod length {
    use iced::animation::Interpolable;

    #[derive(Debug, Clone, Copy)]
    pub struct InterpolableLength(pub iced::Length);

    impl InterpolableLength {
        // todo: FillPortion(0) takes the entire length. Otherwise this would ideally
        // be set to it
        pub const FILL_ZERO: Self = Self(iced::Length::FillPortion(1));
        pub const FIXED_ZERO: Self = Self(iced::Length::Fixed(0.0));
    }

    impl Interpolable for InterpolableLength {
        fn interpolated(&self, other: Self, ratio: f32) -> Self {
            match (self.0, other.0) {
                (iced::Length::Fixed(x), iced::Length::Fixed(y)) => {
                    let value = x.interpolated(y, ratio);
                    Self(iced::Length::Fixed(value))
                }
                (iced::Length::FillPortion(x), iced::Length::FillPortion(y)) => {
                    let value = ((x as f32).interpolated(y as f32, ratio)).round();

                    Self(iced::Length::FillPortion(value as u16))
                }
                _ => other,
            }
        }
    }

    impl From<iced::Length> for InterpolableLength {
        fn from(value: iced::Length) -> Self {
            Self(value)
        }
    }

    impl From<InterpolableLength> for iced::Length {
        fn from(value: InterpolableLength) -> Self {
            value.0
        }
    }

    impl From<i8> for InterpolableLength {
        fn from(value: i8) -> Self {
            Self((value as f32).into())
        }
    }

    impl From<u16> for InterpolableLength {
        fn from(value: u16) -> Self {
            Self((value as f32).into())
        }
    }
    impl From<i16> for InterpolableLength {
        fn from(value: i16) -> Self {
            Self((value as f32).into())
        }
    }

    impl From<f32> for InterpolableLength {
        fn from(value: f32) -> Self {
            Self((value).into())
        }
    }
}
