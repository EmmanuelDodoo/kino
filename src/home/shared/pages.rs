use super::{Icon, ratings_short};
use crate::utils::{Scroll, scrollable, trim_path};
use crate::utils::{icons::*, typo::*};
use crate::{
    Element, Widget,
    theme::{self, Theme},
};
use iced::{
    Color, Length, Padding,
    alignment::Vertical,
    widget::{self, button, column, container, grid, responsive, row, rule, space, text},
};
use registry::models::{self, Audio, CollectionId, SimpleCollection, Subtitle, VideoInfo};
use widgets::marquee;
const PAGE_CARD_CONTAINER: fn(&Theme) -> container::Style = theme::container::bb;

pub fn page_image<'a, Message: 'a>(
    f: impl Fn(f32, f32) -> Element<'a, Message> + 'a,
) -> impl Widget<Message> + 'a {
    responsive(move |size| {
        let img_height = size.height * 0.85;
        let ratio = 2.0 / 3.0;
        f(img_height * ratio, img_height)
    })
    .width(Length::Shrink)
}

pub fn page_tags<'a, Message: 'a + Clone, T: text::IntoFragment<'a>>(
    values: impl IntoIterator<Item = (T, Option<Message>)>,
) -> widget::Row<impl Widget<Message> + 'a> {
    let separator = || text("•").line_height(1.0).size(H7).boxed();

    let values = values
        .into_iter()
        .flat_map(|(value, message)| {
            let value = text(value).size(H8).font(bold_italic_font());

            let value = match message {
                Some(message) => button(value)
                    .padding(0)
                    .style(theme::button::text_primary)
                    .on_press(message)
                    .boxed(),
                None => value.boxed(),
            };

            [separator(), value]
        })
        .skip(1);

    row(values).spacing(4).align_y(Vertical::Center)
}

pub fn page_breadcrumb<'a, Message: 'a + Clone>(
    parents: impl IntoIterator<Item = (String, Message)>,
) -> impl Widget<Message> + 'a {
    let separator = || sized_medium("›", H7).boxed();

    let items = parents
        .into_iter()
        .flat_map(|(label, message)| {
            // todo: great place for an underline
            let link = button(sized_medium(label, H8))
                .padding(0)
                .on_press(message)
                .style(theme::button::text_primary);

            [separator(), link.boxed()]
        })
        .skip(1);

    row(items).spacing(8).align_y(Vertical::Center)
}

pub fn page_header<'a, Message: 'a + Clone>(
    header: impl Widget<Message> + 'a,
    on_play: Message,
    on_collection: Message,
    on_edit: Message,
    rescan: Option<Message>,
    in_progress: bool,
) -> impl Widget<Message> + 'a {
    fn btn<'a, Message: 'a + Clone>(
        unicode: char,
        label: &'a str,
        message: Message,
    ) -> widget::Button<'a, Message, impl Widget<Message> + 'a, Theme> {
        button(
            row!(icon(unicode).size(H7), sized_medium(label, H7))
                .spacing(8)
                .align_y(Vertical::Center),
        )
        .padding([8, 18])
        .style(theme::button::subtle_2)
        .on_press(message)
    }

    let play_label = if in_progress { "Resume" } else { "Play" };

    let play = btn(PLAY, play_label, on_play).style(theme::button::primary);

    let actions = row!(
        play,
        btn(ADD_COLLECTION, "Add to collection", on_collection),
        rescan.map(|msg| btn(REFRESH, "Rescan Files", msg)),
        btn(VIDEO_CONFIG, "Edit", on_edit),
    )
    .clip(true)
    .align_y(Vertical::Center)
    .spacing(8);

    column!(header, actions).spacing(20)
}

pub fn page_details<'a, Message: 'a>(
    rating: Option<f32>,
    release: Option<impl text::IntoFragment<'a>>,
    unique: Option<impl text::IntoFragment<'a>>,
    status: models::media::Status,
) -> widget::Row<impl Widget<Message> + 'a> {
    let rating = ratings_short(rating);
    let release = release.map(|release| sized_medium(release, H7).boxed());
    let duration = unique.map(|unique| sized_medium(unique, H7).boxed());

    let status = if matches!(status, models::media::Status::Archived) {
        Some(sized_medium("Archived", H7).boxed())
    } else {
        None
    };

    let elems = [release, Some(rating), duration, status]
        .into_iter()
        .filter_map(|elem| elem)
        .flat_map(|elem| {
            let vert = container(rule::vertical(2.0)).height(H8).clip(true).boxed();
            [vert, elem]
        })
        .skip(1);

    row(elems).spacing(8).align_y(Vertical::Center)
}

pub fn page_title<'a, Message: 'a>(
    top: impl Widget<Message> + 'a,
    title: impl text::IntoFragment<'a>,
    details: impl Widget<Message> + 'a,
) -> widget::Column<impl Widget<Message> + 'a> {
    let title = sized_bold(title, H1)
        .width(Length::FillPortion(10))
        .selectable(true);

    column!(top, title, details).spacing(4.0)
}

pub fn page_overview<'a, Message: 'a>(
    overview: &'a str,
) -> Option<widget::Container<'a, impl Widget<Message>, Theme>> {
    if overview.is_empty() {
        return None;
    }

    let synopsis = regular(overview).selectable(true);

    Some(
        container(scrollable(synopsis).spacing(4.0))
            .width(Length::Fit.max(750))
            .height(Length::Fit.max(500)),
    )
}

pub fn page_video<'a, Message: 'a>(
    video: Option<&'a VideoInfo>,
    audio: Option<&'a Audio>,
    subtitle: Option<&'a Subtitle>,
) -> Option<impl Widget<Message> + 'a> {
    if video.is_none() && audio.is_none() && subtitle.is_none() {
        return None;
    }

    let color = move |th: &Theme| {
        let base = PAGE_CARD_CONTAINER(th);
        text::Style {
            color: base.text_color.map(|color| color.scale_alpha(0.9)),
            selection: None,
        }
    };

    fn chip<'a, Message: 'a>(value: String) -> impl Widget<Message> + 'a {
        container(sized_medium(value, H8))
            .height(Length::Fit.max(24))
            .width(Length::Fit.max(350))
            .padding([3, 8])
            .style(|theme| {
                let base = theme::container::transparent(theme);

                container::Style {
                    border: base
                        .border
                        .width(1.0)
                        .color(theme.schema().secondary.weak.color),
                    ..base
                }
            })
    }

    fn known(value: &str) -> Option<String> {
        (!value.is_empty() && !value.eq_ignore_ascii_case("unknown")).then_some(value.to_owned())
    }

    fn channels(n: u32) -> String {
        match n {
            1 => "Mono".into(),
            2 => "2.0".into(),
            6 => "5.1".into(),
            8 => "7.1".into(),
            n => format!("{n} ch"),
        }
    }

    let video = video
        .map(|video| {
            [
                Some(video.resolution()),
                video.codec.clone(),
                (video.framerate > 0.0).then(|| format!("{:.1} fps", video.framerate)),
            ]
        })
        .into_iter()
        .flatten();

    let audio = audio
        .map(|audio| {
            [
                audio
                    .lang
                    .as_deref()
                    .and_then(known)
                    .map(|lang| format!("{lang} audio")),
                audio.codec.clone(),
                Some(channels(audio.channels)),
                // (audio.bitrate > 0).then(|| format!("{:.1} kbps", audio.bitrate as f32 / 1000.0)),
            ]
        })
        .into_iter()
        .flatten();

    let sub_path = subtitle.and_then(|sub| match &sub.kind {
        registry::models::SubtitleKind::Loaded { path, .. } => Some(path),
        _ => None,
    });

    let sub = subtitle
        .map(|sub| {
            [
                known(&sub.lang).map(|lang| format!("{lang} subtitle")),
                known(&sub.title),
                sub_path.is_some().then(|| format!("External Subtitle")),
            ]
        })
        .into_iter()
        .flatten();

    let content = video
        .chain(audio)
        .chain(sub)
        .flatten()
        .map(chip)
        .collect::<Vec<_>>();

    if content.is_empty() {
        return None;
    }

    let content = row(content).spacing(6).align_y(Vertical::Center).wrap();

    let sub_path = sub_path.map(|path| {
        marquee(trim_path(path, 3))
            .size(H8)
            .direction(true)
            .font(medium_font())
            .ellipsis(text::Ellipsis::Start)
            .style(color)
    });

    let header = sized_medium("FILE", H8).style(color);

    let content = column!(header, content, sub_path).spacing(10);

    let content = container(content)
        .width(Length::Fit.max(425))
        .padding([12, 18])
        .clip(true)
        .style(PAGE_CARD_CONTAINER);

    Some(content)
}

pub fn page_collections<'a, Message: 'a + Clone>(
    memberships: &'a [SimpleCollection],
    goto: impl Fn(CollectionId) -> Message + 'a + Clone,
) -> Option<impl Widget<Message> + 'a> {
    if memberships.is_empty() {
        return None;
    }

    pub fn draw_collection_tab<'a, Message: 'a + Clone>(
        collection: &'a SimpleCollection,
        on_press: impl Fn(CollectionId) -> Message + 'a,
    ) -> impl Widget<Message> + 'a {
        let size = H7;
        let unicode = Icon::new(collection.icon).unicode();
        let icon = icon(unicode).size(size);
        let text = sized_medium(&collection.name, size)
            .height(Length::Fit.max(24))
            .width(Length::Fit.max(250));

        let content = row!(icon, text)
            .align_y(Vertical::Center)
            .spacing(6.0)
            .padding([8, 16]);

        button(container(content).clip(true))
            .style(theme::button::background)
            .padding(0)
            .on_press((on_press)(collection.id))
    }

    let content = grid(
        memberships
            .into_iter()
            .map(|collection| draw_collection_tab(collection, goto.clone())),
    )
    .spacing(12.0)
    .fluid(250)
    .height(Length::Shrink);

    let label = sized_medium("COLLECTIONS", H8);

    let content = scrollable(content)
        .direction(scrollable::Direction::Horizontal(scrollable::scrollbar()))
        .spacing(4.0);

    let content = column!(label, content).spacing(4);

    Some(content)
}

pub fn page_nav<'a, Message: 'a + Clone>(
    on_prev: Option<Message>,
    on_next: Message,
) -> widget::Row<impl Widget<Message> + 'a> {
    let size = H3;
    let color = |theme: &Theme| text::Style {
        color: Some(theme.schema().primary.base.color),
        selection: None,
    };

    let theme = theme::button::background;

    let prev = button(icon(CHEV_RIGHT).size(size).style(color))
        .style(theme)
        .on_press_maybe(on_prev);

    let next = button(icon(CHEV_LEFT).size(size).style(color))
        .style(theme)
        .on_press(on_next);

    row!(space::horizontal(), prev, next, space::horizontal())
        .spacing(40)
        .align_y(Vertical::Center)
}

pub fn page_data<'a, Message: 'a>(
    added: String,
    count: u32,
    recent: Option<String>,
    comments: u32,
) -> impl Widget<Message> + 'a {
    fn item<'a, Message: 'a>(label: &'a str, value: String) -> impl Widget<Message> {
        column!(
            sized_medium(label, H8).style(|theme| {
                let base = PAGE_CARD_CONTAINER(theme);
                text::Style {
                    color: base.text_color.map(|color| color.scale_alpha(0.85)),
                    selection: None,
                }
            }),
            sized_medium(value, H7)
        )
        .spacing(0)
    }

    let title = sized_medium("ACTIVITY", H8).style(|theme| {
        let base = PAGE_CARD_CONTAINER(theme);
        text::Style {
            color: base.text_color.map(|color| color.scale_alpha(0.9)),
            selection: None,
        }
    });

    let content = [
        Some(item("Added", added)),
        Some(item(
            "Last watched",
            recent.unwrap_or(String::from("Never")),
        )),
        (count > 0).then(|| item("Times watched", count.to_string())),
        (comments > 0).then(|| item("Comments", comments.to_string())),
    ];

    let content = row(content).spacing(44);

    let content = column!(title, content).spacing(12);

    container(content)
        .padding([12, 18])
        .clip(true)
        .style(PAGE_CARD_CONTAINER)
}

pub fn page_layout<'a, Message: 'a>(
    content: impl Widget<Message> + 'a,
    img: impl Widget<Message> + 'a,
    scroll: &Scroll,
    on_scroll: impl Fn(scrollable::Scroll) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let h_padding = 40.0;
    let r_padding_inner = 35.0;

    let content = container(content).padding(Padding::ZERO.left(40.0).right(r_padding_inner));

    let content = scrollable(content)
        .auto_scroll(true)
        .spacing(8.0)
        .id(scroll.id.clone())
        .on_scroll(on_scroll);

    let content = row!(img, content).spacing(0);

    container(content)
        .padding(
            Padding::new(20.0)
                .left(h_padding)
                .right(h_padding - r_padding_inner),
        )
        .height(Length::FillPortion(4))
        .width(Length::Fill)
}

pub fn page_fade<'a, Message: 'a>(
    angle: f32,
    stops: &'a [(f32, f32)],
) -> impl Widget<Message> + 'a {
    use iced::gradient::Linear;

    container(space())
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| {
            let bg = Color::BLACK;
            let gradient = stops.iter().fold(Linear::new(angle), |g, &(at, alpha)| {
                g.add_stop(at, Color { a: alpha, ..bg })
            });

            container::Style {
                background: Some(gradient.into()),
                ..Default::default()
            }
        })
}
