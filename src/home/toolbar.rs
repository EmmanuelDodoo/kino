use crate::config::Layout;
use crate::utils::{icons::*, segment_container, typo::*};
use crate::{
    Element, Widget, app,
    theme::{self, Theme},
};
use iced::{
    Length, Task,
    alignment::{Horizontal, Vertical},
    widget::{button, column, container, popover, row, rule, space, text_input},
};
use registry::{
    filter::{self, Filter},
    sort::{Sort, SortKind},
};

const TEXT_SIZE: f32 = H7;
const PADDING: [u16; 2] = [4, 8];

#[derive(Debug, Clone)]
pub enum FilterMessage {
    Mode(filter::FilterMode),
    Clear,
    Progress(filter::Progress),
    Duration(Option<filter::Duration>),
    RatingKind(filter::RatingKind),
    RatingComp,
    ReleaseYear(String),
    ReleaseComp,
}

#[derive(Debug, Clone, Copy)]
pub enum SortMessage {
    AddSort(SortKind),
    RemoveSort(SortKind),
    ReverseSort(SortKind),
    Clear,
    ToggleReverse,
}

#[derive(Debug, Clone)]
pub enum Message {
    ToggleLayout,
    ToggleSort,
    ToggleFilter,
    Filter(FilterMessage),
    Sort(SortMessage),
    Layout(Layout),
    Random,
}

#[derive(Debug, Clone)]
pub struct State {
    layout: Layout,
    sort: Sort,
    filters: Filter,
    show_sorts: bool,
    show_filters: bool,
}

impl State {
    pub fn new(layout: Layout, filters: Filter, sort: Sort) -> Self {
        Self {
            layout,
            sort,
            filters,
            show_filters: false,
            show_sorts: false,
        }
    }

    pub fn update(&mut self, message: Message) -> Option<Task<app::Message>> {
        match message {
            Message::Filter(fsg) => {
                match fsg {
                    FilterMessage::Mode(mode) => {
                        self.filters.mode = mode;
                    }
                    FilterMessage::Progress(progress) => {
                        self.filters.progress = progress;
                    }
                    FilterMessage::Duration(duration) => {
                        self.filters.duration = duration;
                    }
                    FilterMessage::RatingKind(kind) => {
                        self.filters.rating.kind = kind;
                    }
                    FilterMessage::RatingComp => {
                        self.filters.rating.comp.toggle();
                    }
                    FilterMessage::ReleaseYear(year) => {
                        let year = year.trim();

                        if year.is_empty() {
                            self.filters.release = None;
                            return Some(Task::none());
                        }

                        let Ok(year) = year.parse::<i32>().map(|value| value.max(0)) else {
                            let msg = app::Message::error(format!("Invalid input: {year}"), true);
                            return Some(Task::done(msg));
                        };

                        match self.filters.release.as_mut() {
                            Some(release) => release.year = year,
                            None => {
                                self.filters.release = Some(filter::Release {
                                    year,
                                    comp: filter::Comp::default(),
                                })
                            }
                        }
                    }
                    FilterMessage::ReleaseComp => {
                        self.filters
                            .release
                            .as_mut()
                            .map(|release| release.comp.toggle());
                    }
                    FilterMessage::Clear => {
                        self.filters.clear();
                    }
                }

                Some(Task::none())
            }
            Message::Sort(ssg) => {
                match ssg {
                    SortMessage::AddSort(kind) => self.sort.push(kind),
                    SortMessage::RemoveSort(kind) => self.sort.remove(kind),
                    SortMessage::ReverseSort(kind) => self.sort.reverse_kind(kind),
                    SortMessage::Clear => self.sort.clear(),
                    SortMessage::ToggleReverse => self.sort.reverse(),
                }

                Some(Task::none())
            }
            Message::ToggleLayout => Some(self.layout_toggle()),
            Message::ToggleSort => {
                self.show_sorts = !self.show_sorts;
                None
            }
            Message::ToggleFilter => {
                self.show_filters = !self.show_filters;
                None
            }
            Message::Layout(layout) => {
                self.layout(layout);

                Some(Task::done(app::Message::Layout(self.layout)))
            }
            Message::Random => Some(Task::done(app::Message::Random)),
        }
    }

    pub fn layout(&mut self, layout: Layout) {
        self.layout = layout;
    }

    pub fn get_layout(&self) -> Layout {
        self.layout
    }

    pub fn get_filters(&self) -> Filter {
        self.filters
    }

    pub fn get_sort(&self) -> Sort {
        self.sort
    }

    fn layout_toggle(&mut self) -> Task<app::Message> {
        self.layout = match self.layout {
            Layout::Grid => Layout::List,
            Layout::List => Layout::Compact,
            Layout::Compact => Layout::Grid,
        };

        Task::done(app::Message::Layout(self.layout))
    }

    fn draw_layout(&self) -> impl Widget<Message> {
        let options = Layout::VARIANTS
            .into_iter()
            .map(|layout| {
                let selected = self.layout == *layout;

                let icon = icon(layout.icon()).size(TEXT_SIZE / RATIO);
                let label = sized_medium(layout.to_string(), TEXT_SIZE);

                let content = row!(icon, label).spacing(6).align_y(Vertical::Center);

                segment_btn(content, Message::Layout(*layout), selected)
            })
            .flatten()
            .skip(1);

        let content = row(options).align_y(Vertical::Center);

        segment_container(content)
    }

    fn draw_status(&self) -> impl Widget<FilterMessage> {
        let options = [
            (
                "Any",
                filter::Progress {
                    kind: filter::ProgressKind::Any,
                    comp: filter::Comp::Equal,
                },
            ),
            (
                "Not started",
                filter::Progress {
                    kind: filter::ProgressKind::Zero,
                    comp: filter::Comp::Equal,
                },
            ),
            (
                "In progress",
                filter::Progress {
                    kind: filter::ProgressKind::Complete,
                    comp: filter::Comp::Less,
                },
            ),
            (
                "Finished",
                filter::Progress {
                    kind: filter::ProgressKind::Complete,
                    comp: filter::Comp::Equal,
                },
            ),
        ]
        .into_iter()
        .map(|(label, progress)| {
            let selected = self.filters.progress == progress;

            segment_btn(
                sized_medium(label, TEXT_SIZE),
                FilterMessage::Progress(progress),
                selected,
            )
        })
        .flatten()
        .skip(1);

        let content = row(options).align_y(Vertical::Center);

        segment_container(content)
    }

    fn draw_length(&self) -> impl Widget<FilterMessage> {
        let options = [
            ("Any", None),
            (
                "< 1 hr",
                Some(filter::Duration {
                    secs: 3600,
                    comp: filter::Comp::Less,
                }),
            ),
            (
                "> 90 min",
                Some(filter::Duration {
                    secs: 5400,
                    comp: filter::Comp::Greater,
                }),
            ),
            (
                "> 2 hr",
                Some(filter::Duration {
                    secs: 7200,
                    comp: filter::Comp::Greater,
                }),
            ),
        ]
        .into_iter()
        .map(|(label, duration)| {
            let selected = self.filters.duration == duration;

            segment_btn(
                sized_medium(label, TEXT_SIZE),
                FilterMessage::Duration(duration),
                selected,
            )
        })
        .flatten()
        .skip(1);

        let content = row(options).align_y(Vertical::Center);

        segment_container(content)
    }

    fn draw_filter_mode(&self) -> impl Widget<FilterMessage> {
        let options = [
            ("All of these", filter::FilterMode::And),
            ("Any of these", filter::FilterMode::Or),
        ]
        .into_iter()
        .map(|(label, mode)| {
            let selected = self.filters.mode == mode;

            segment_btn(
                sized_medium(label, TEXT_SIZE),
                FilterMessage::Mode(mode),
                selected,
            )
        })
        .flatten()
        .skip(1);

        let content = row(options).align_y(Vertical::Center);

        segment_container(content)
    }

    fn draw_rating(&self) -> impl Widget<FilterMessage> {
        let comp = button(
            sized_medium(self.filters.rating.comp.label(), TEXT_SIZE).style(theme::text::primary),
        )
        .padding(0)
        .width(88)
        .style(theme::button::text)
        .on_press(FilterMessage::RatingComp);

        let rating = match self.filters.rating.kind {
            filter::RatingKind::Any => 0.0,
            filter::RatingKind::One => 1.0,
            filter::RatingKind::Two => 2.0,
            filter::RatingKind::Three => 3.0,
            filter::RatingKind::Four => 4.0,
            filter::RatingKind::Five => 5.0,
        };

        let rating = super::draws::rating_stars(Some(rating), |rating| {
            let rating = match rating {
                0 => filter::RatingKind::Any,
                1 => filter::RatingKind::One,
                2 => filter::RatingKind::Two,
                3 => filter::RatingKind::Three,
                4 => filter::RatingKind::Four,
                5 => filter::RatingKind::Five,
                _ => unreachable!("Rating never more than 5"),
            };

            FilterMessage::RatingKind(rating)
        });

        let clear = button(icon(CANCEL).size(TEXT_SIZE))
            .style(theme::button::text)
            .padding(0)
            .on_press(FilterMessage::RatingKind(filter::RatingKind::Any));

        row!(comp, rating, space::horizontal(), clear)
            .align_y(Vertical::Center)
            .spacing(10)
    }

    fn draw_released(&self) -> impl Widget<FilterMessage> {
        let comp = self
            .filters
            .release
            .as_ref()
            .map(|release| release.comp)
            .unwrap_or_default();
        let comp =
            button(sized_medium(comp.label().to_owned(), TEXT_SIZE).style(theme::text::primary))
                .padding(0)
                .width(88)
                .style(theme::button::text)
                .on_press(FilterMessage::ReleaseComp);

        let release = text_input(
            "year",
            self.filters
                .release
                .as_ref()
                .map(|release| release.year.to_string())
                .unwrap_or_default(),
        )
        .align_x(Horizontal::Right)
        .size(TEXT_SIZE)
        .padding([4, 10])
        .font(medium_font())
        .width(56)
        .on_input(FilterMessage::ReleaseYear);

        row!(comp, release,).align_y(Vertical::Center).spacing(10)
    }

    fn draw_sort(&self) -> impl Widget<SortMessage> {
        let sorts = SortKind::VISIBLE.into_iter().map(|kind| {
            let position = self.sort.position(kind);
            let asc = position.map(|(_, asc)| asc).unwrap_or(true);
            let selected = position.is_some();
            let msg = if selected {
                SortMessage::RemoveSort(kind)
            } else {
                SortMessage::AddSort(kind)
            };

            let pos = position.map(|(pos, _)| {
                sized_medium(pos + 1, TEXT_SIZE / (RATIO * RATIO)).style(theme::text::secondary)
            });
            let label = sized_medium(kind.label(), TEXT_SIZE);
            let desc = sized_medium(kind.desc(asc), TEXT_SIZE)
                .width(132)
                .align_x(Horizontal::Right);

            let reverse = position.map(|(_, asc)| {
                let unicode = if asc { UPS } else { DOWNS };
                button(
                    icon(unicode)
                        .size(TEXT_SIZE / RATIO)
                        .style(theme::text::secondary),
                )
                .on_press(SortMessage::ReverseSort(kind))
                .style(theme::button::text)
                .padding(0)
            });

            let content = row!(pos, label, space::horizontal(), desc, reverse)
                .spacing(6)
                .align_y(Vertical::Center)
                .width(300);

            button(content)
                .padding([4, 6])
                .on_press(msg)
                .style(if selected {
                    theme::button::text_primary_2
                } else {
                    theme::button::subtle_2
                })
        });

        let sorts = column(sorts).spacing(4);

        let header = {
            let header = sized_medium("SORT BY", TEXT_SIZE).style(theme::text::bw);
            let clear = button(sized_medium("Clear all", TEXT_SIZE / RATIO))
                .padding(0)
                .style(theme::button::text_primary)
                .on_press(SortMessage::Clear);

            row!(header, space::horizontal(), clear).align_y(Vertical::Center)
        };

        let content = column!(header, sorts).width(Length::Shrink).spacing(8);

        let content = container(content).padding([12, 12]).style(|theme| {
            let base = theme::container::bw(theme);

            container::Style {
                border: base
                    .border
                    .width(0.5)
                    .color(theme.schema().neutral.weak.color),
                ..base
            }
        });

        content
    }

    fn draw_filter(&self) -> impl Widget<FilterMessage> {
        let label_width = 120;

        let status = {
            let label = sized_medium("Status", TEXT_SIZE).width(label_width);
            let content = self.draw_status();

            row!(label, content).align_y(Vertical::Center)
        };

        let rating = {
            let label = sized_medium("Rating", TEXT_SIZE).width(label_width);
            let content = self.draw_rating();

            row!(label, content).align_y(Vertical::Center)
        };

        let release = {
            let label = sized_medium("Released", TEXT_SIZE).width(label_width);
            let content = self.draw_released();

            row!(label, content).align_y(Vertical::Center)
        };

        let duration = {
            let label = sized_medium("Length", TEXT_SIZE).width(label_width);
            let content = self.draw_length();

            row!(label, content).align_y(Vertical::Center)
        };

        let mode = {
            let label = sized_medium("Match", TEXT_SIZE).width(label_width);
            let content = self.draw_filter_mode();

            row!(label, content).align_y(Vertical::Center)
        };

        let content = column!(
            status,
            rule::horizontal(1.0),
            rating,
            rule::horizontal(1.0),
            duration,
            rule::horizontal(1.0),
            release,
            rule::horizontal(1.0),
            mode,
        )
        .spacing(6);

        let header = {
            let header = sized_medium("FILTER", TEXT_SIZE).style(theme::text::bw);
            let clear = button(sized_medium("Clear all", TEXT_SIZE / RATIO))
                .padding(0)
                .style(theme::button::text_primary)
                .on_press(FilterMessage::Clear);

            row!(header, space::horizontal(), clear).align_y(Vertical::Center)
        };

        let content = column!(header, content).width(425).spacing(10);

        let content = container(content).padding([12, 12]).style(|theme| {
            let base = theme::container::bw(theme);

            container::Style {
                border: base
                    .border
                    .width(0.5)
                    .color(theme.schema().neutral.weak.color),
                ..base
            }
        });

        content
    }

    pub fn view(&self) -> impl Widget<Message> {
        let filter = {
            let handle = if self.show_filters {
                CHEV_UP
            } else {
                CHEV_DOWN
            };
            let handle = icon(handle).size(TEXT_SIZE / RATIO);

            let content = row!(
                icon(FILTER).size(TEXT_SIZE / RATIO),
                sized_medium("Filter", TEXT_SIZE),
                handle,
            )
            .align_y(Vertical::Center)
            .spacing(6);

            let content = button(content)
                .padding(PADDING)
                .style(theme::button::subtle_2)
                .on_press(Message::ToggleFilter);

            popover(
                content,
                self.show_filters
                    .then(|| self.draw_filter().map(Message::Filter)),
            )
            .position(popover::Position::Bottom)
            .on_close(Message::ToggleFilter)
            .gap(8)
        };

        let sort = {
            let handle = if self.show_sorts { CHEV_UP } else { CHEV_DOWN };
            let handle = icon(handle).size(TEXT_SIZE / RATIO);

            let first = self.sort.first().map(|first| {
                let text = first.join(", ");

                sized_medium(text, TEXT_SIZE)
            });

            let content = row!(
                icon(SORT).size(TEXT_SIZE / RATIO),
                sized_medium("Sort:", TEXT_SIZE).style(theme::text::bw),
                first,
                handle,
            )
            .align_y(Vertical::Center)
            .spacing(6);

            let content = button(content)
                .padding(PADDING)
                .style(theme::button::subtle_2)
                .on_press(Message::ToggleSort);

            popover(
                content,
                self.show_sorts.then(|| self.draw_sort().map(Message::Sort)),
            )
            .position(popover::Position::Bottom)
            .on_close(Message::ToggleSort)
            .gap(8)
        };

        let layout = self.draw_layout();

        let random = button(
            row!(
                icon(RAND).size(TEXT_SIZE / RATIO),
                sized_medium("Random", TEXT_SIZE)
            )
            .align_y(Vertical::Center)
            .spacing(6),
        )
        .padding(PADDING)
        .style(theme::button::subtle_2)
        .on_press(Message::Random);

        let content = row!( filter, sort, space::horizontal(), layout, random)
            .spacing(12)
            .width(Length::Fill)
            .align_y(Vertical::Center);

        container(content)
            .padding([4, 8])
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
            .padding(PADDING)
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
