use super::*;
use crate::theme::{self, Theme};
use crate::utils::{
    dialog_actions, dialog_buttons, empty, icons, icons::*, modal_container, path_container,
    picklist_handle, scrollable, toggler, tooltip, trim_path, typo::*,
};
use crate::{Element, Widget};
use registry::models::collection::{
    CollectionView,
    triggers::{self, Comparison, DeleteTrigger, InsertTrigger},
};

use devutils::source::SourceSet;
use iced::{
    Length, Padding,
    alignment::{Horizontal, Vertical},
    time::Instant,
    widget::{
        button, center, checkbox, column, container, grid, pick_list, radio, row, rule, space,
        table, text, text_editor, text_input,
    },
};
use widgets::expandable;

const PADDING_5: Padding = Padding::new(5.0);

pub fn draw_config(config: &CollectionConfig) -> impl Widget<HomeMessage> {
    let width = 500;
    let spacing = 4;
    let padding = Padding::from([6, 6]);

    let icon_height = 40.0;
    let icon_width = 40.0;

    fn icon_btn<'a>(
        content: impl Widget<HomeMessage> + 'a,
        selected: bool,
        message: ConfigMessage,
        label: &'a str,
    ) -> impl Widget<HomeMessage> + 'a {
        tooltip(
            button(content)
                .padding([0, 0])
                .on_press(HomeMessage::CollectionConfig(message))
                .style(move |theme, status| {
                    if selected {
                        theme::button::text_primary_2(theme, status)
                    } else {
                        theme::button::subtle_2(theme, status)
                    }
                }),
            label,
        )
    }

    let name = {
        let label = sized_medium("Name", P);

        let value = config.name.as_str();
        let input_style = theme::text_input::required(config.empty_name);

        let input = text_input("", value)
            .id(config.name_input.clone())
            .on_input(|input| HomeMessage::CollectionConfig(ConfigMessage::Name(input)))
            .on_submit(HomeMessage::CollectionConfig(ConfigMessage::Save))
            .font(regular_font())
            .padding(padding)
            .style(input_style)
            .width(Length::Fill);

        column!(label, input).spacing(spacing)
    };

    let description = {
        let label = {
            let label = medium("Description");
            let extra = sized_medium("Optional", H7).style(theme::text::bw);

            row!(label, space::horizontal(), extra).align_y(Vertical::Center)
        };

        let content = &config.description;
        let editor = text_editor(content)
            .on_action(move |action| {
                HomeMessage::CollectionConfig(ConfigMessage::Description(action))
            })
            .placeholder("Shown under the title on the collection page")
            .font(regular_font())
            .padding(padding)
            .style(theme::text_editor::default)
            .height(Length::Fit.min(80).max(160));

        column!(label, editor).spacing(spacing)
    };

    let view = {
        let selected = config.view;

        let label = sized_medium("Visibility", P);

        let views = row(CollectionView::VARIANTS.into_iter().map(|view| {
            let label = view.to_string();

            let content = row!(icon(view_unicode(*view)).size(P), sized_medium(label, H7))
                .spacing(6)
                .align_y(Vertical::Center);

            button(content)
                .padding([6, 12])
                .on_press(HomeMessage::CollectionConfig(ConfigMessage::View(*view)))
                .style(move |theme, status| {
                    if *view == selected {
                        theme::button::text_primary_2(theme, status)
                    } else {
                        theme::button::subtle_2(theme, status)
                    }
                })
        }))
        .spacing(10)
        .align_y(Vertical::Center);

        column!(label, views).spacing(spacing)
    };

    let icons = {
        let selected = config.icon;

        let label = sized_medium("Icon", P);

        let icons = icons::Icon::all().into_iter().map(|value| {
            let content = center(icon(value.unicode()).size(P));

            icon_btn(
                content,
                value == selected,
                ConfigMessage::Icon(value),
                value.label(),
            )
        });

        let icons = grid(icons)
            .spacing(16)
            .fluid(icon_width)
            .height(grid::aspect_ratio(icon_width, icon_height));

        let icons = container(icons)
            .padding(padding)
            .style(move |theme: &Theme| {
                let color = theme.schema().neutral.base.color;
                let default = theme::container::transparent(theme);
                let border = default.border.color(color).width(0.75);

                container::Style { border, ..default }
            });

        column!(label, icons).spacing(spacing)
    };

    let actions = {
        column!(dialog_actions(
            (!config.empty_name).then_some(HomeMessage::CollectionConfig(ConfigMessage::Save)),
            HomeMessage::CloseModal
        ))
        .align_x(Horizontal::Center)
        .width(Length::Fill)
    };

    let is_new = config.id.is_none();
    let header = sized_bold(
        if is_new {
            "New collection"
        } else {
            "Edit collection"
        },
        H6,
    );

    let content = column!(name, description, view, icons,).spacing(16);

    let content = column!(header, content, actions).spacing(16);

    modal_container(content).width(width).padding([20, 20])
}

pub fn draw_delete_confirm<'a>(
    name: &'a str,
    message: HomeMessage,
) -> impl Widget<HomeMessage> + 'a {
    let title = h6("Confirm Deletion");

    let body = sized_medium(format!("Are you sure you want to delete \"{name}\""), P);

    let delete = button(medium("Delete"))
        .on_press(message)
        .style(theme::button::danger);

    let cancel = button(medium("Cancel"))
        .on_press(HomeMessage::CloseModal)
        .style(theme::button::primary);

    let actions = dialog_buttons(delete, cancel);

    let content = column!(title, body, actions)
        .spacing(40)
        .align_x(Horizontal::Center);

    modal_container(content).width(Length::Fit.max(500))
}

pub fn draw_collection_triggers<'a>(
    view_inserts: bool,
    itriggers: &'a [(bool, InsertTrigger, bool, String, String)],
    dtriggers: &'a [(bool, DeleteTrigger, bool, String, String)],
) -> impl Widget<HomeMessage> + 'a {
    let title = h6("Collection Rules");
    let text_size = P;
    let input_padding = [3.5, 5.0];

    fn label_maker<'a>(label: impl text::IntoFragment<'a>) -> text::Text<'a, Theme> {
        sized_medium(label, P)
    }

    let content = {
        let tabs = {
            let pop = {
                let text = "Auto-Populate";
                let text = if view_inserts {
                    bold(text)
                } else {
                    regular(text)
                };

                column!(
                    button(text)
                        .on_press(TriggerMessage::Tab)
                        .style(theme::button::text),
                    container(iced::widget::Space::new().width(88).height(2)).style(
                        if view_inserts {
                            theme::container::pb
                        } else {
                            theme::container::transparent
                        }
                    ),
                )
                .align_x(Horizontal::Center)
                .padding([3, 6])
                .spacing(0.0)
            };

            let remove = {
                let text = "Auto-Remove";
                let text = if !view_inserts {
                    bold(text)
                } else {
                    regular(text)
                };

                column!(
                    button(text)
                        .on_press(TriggerMessage::Tab)
                        .style(theme::button::text),
                    container(iced::widget::Space::new().width(88).height(2)).style(
                        if !view_inserts {
                            theme::container::pb
                        } else {
                            theme::container::transparent
                        }
                    ),
                )
                .align_x(Horizontal::Center)
                .padding([3, 6])
                .spacing(0.0)
            };

            row!(pop, remove).spacing(200)
        };

        let new = {
            let new = {
                let icon = icons::icon(icons::ADD).size(text_size * RATIO);
                let label = label_maker("New");

                row!(icon, label).spacing(8.0).align_y(Vertical::Center)
            };

            row!(
                space::horizontal(),
                button(new)
                    .on_press(if view_inserts {
                        TriggerMessage::AddInsert
                    } else {
                        TriggerMessage::AddDelete
                    })
                    .style(theme::button::text_primary)
            )
        };

        let triggers = if view_inserts {
            let triggers = itriggers.iter().map(|(open, trigger, roe, last, release)| {
                draw_insert_trigger(*open, trigger, roe, last, release, text_size, input_padding)
            });

            scrollable(column(triggers).spacing(12).padding(6)).boxed()
        } else {
            let triggers = dtriggers.iter().map(|(open, trigger, roe, last, release)| {
                draw_delete_trigger(*open, trigger, roe, last, release, text_size, input_padding)
            });

            scrollable(column(triggers).spacing(12).padding(6)).boxed()
        };

        column!(tabs, new, triggers)
            .height(Length::Fill)
            .spacing(12)
            .align_x(Horizontal::Center)
    };

    let actions = dialog_actions(
        HomeMessage::Trigger(TriggerMessage::Save),
        HomeMessage::CloseModal,
    );

    let content = column!(title, content.map(HomeMessage::Trigger), actions)
        .spacing(24)
        .align_x(Horizontal::Center);

    modal_container(content)
        .padding([16, 16])
        .width(700)
        .height(700)
}

pub fn draw_insert_trigger<'a>(
    open: bool,
    trigger: &'a InsertTrigger,
    roe: &bool,
    last: &'a str,
    release: &'a str,
    text_size: f32,
    input_padding: [f32; 2],
) -> impl Widget<TriggerMessage> + 'a {
    let id = trigger.id;
    let width = 200;
    let padding = [10, 12];

    let title = {
        let size = text_size;

        let kind = regular(trigger.media.to_string()).size(size / RATIO);

        let kind = container(kind).padding([1, 5]).style(|theme| {
            let default = theme::container::text_ps(theme);
            let border = default
                .border
                .color(default.text_color.unwrap_or_default())
                .width(0.75);

            container::Style { border, ..default }
        });

        let name = sized_medium(&trigger.name, size);

        let expand = if open { CHEV_DOWN } else { CHEV_LEFT };
        let expand = icons::icon(expand).size(size);

        let name = row!(expand, kind, name)
            .width(Length::Fill)
            .align_y(Vertical::Center)
            .spacing(6);

        let duplicate = button(icons::icon(COPY).size(size))
            .padding(0)
            .style(theme::button::text_primary)
            .on_press(TriggerMessage::DuplicateInsert(id));

        let remove = button(icons::icon(DELETE).size(size))
            .padding(0)
            .style(theme::button::text_danger)
            .on_press(TriggerMessage::RemoveInsert(id));

        row!(name, duplicate, remove,)
            .spacing(8)
            .align_y(Vertical::Center)
    };

    let name = {
        let name = sized_medium("Rule name", text_size);
        let input = text_input("", &trigger.name)
            .size(text_size)
            .on_input(move |name| TriggerMessage::NameInsert(id, name))
            .font(regular_font())
            .padding(input_padding)
            .width(Length::FillPortion(2));

        row!(name, space::horizontal().width(Length::Fill), input).align_y(Vertical::Center)
    };

    let media = {
        let label = sized_medium("Target Media", text_size);

        let options = if trigger.logic.tags.is_none() && trigger.logic.dir.is_none() {
            triggers::Media::VARIANTS
        } else {
            triggers::Media::ROOTS
        };

        let pick = pick_list(Some(trigger.media), options, ToString::to_string)
            .width(88.0)
            .on_select(move |media| TriggerMessage::MediaInsert(id, media))
            .padding([2, 5])
            .style(theme::pick_list::default)
            .handle(picklist_handle(text_size))
            .padding([5, 10])
            .font(regular_font())
            .text_size(text_size);

        row!(label, space::horizontal(), pick).align_y(Vertical::Center)
    };

    let roe = {
        let label = sized_medium("Run on existing media", text_size);
        let label = button(label)
            .padding(0)
            .style(theme::button::text)
            .on_press(TriggerMessage::ToggleROEInsert(id));
        let toggle = toggler(*roe)
            .on_toggle(move |checked| TriggerMessage::ROEInsert(id, checked))
            .style(theme::toggler::primary_inv);

        row!(label, space::horizontal(), toggle).align_y(Vertical::Center)
    };

    let generate = {
        let label = sized_medium("Generate Delete Rule", text_size / RATIO);

        button(label)
            .style(theme::button::subtle_inv)
            .on_press(TriggerMessage::GenerateDelete(id))
    };

    let cond = {
        let title = sized_medium("Conditions", text_size);
        let size = text_size / RATIO;
        let pick_padding = [2, 5];

        fn input<'a>(
            value: impl text::IntoFragment<'a>,
            size: f32,
            padding: impl Into<Padding>,
        ) -> text_input::TextInput<'a, LogicMessage, Theme> {
            text_input("", value)
                .align_x(Horizontal::Right)
                .size(size)
                .font(regular_font())
                .padding(padding)
                .width(160)
        }

        let name = {
            let label = sized_medium("Name contains", size).width(width);

            let (not, name) = trigger
                .logic
                .name
                .as_ref()
                .map(|(not, name)| (*not, name.as_str()))
                .unwrap_or((false, ""));
            let input = input(name, size, input_padding).on_input(LogicMessage::Name);

            let not = checkbox(not)
                .label("NOT")
                .text_size(size)
                .on_toggle(LogicMessage::NameComp)
                .size(size);

            row!(label, space::horizontal(), not, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let synopsis = {
            let label = sized_medium("Overview contains", size).width(width);

            let (not, synopsis) = trigger
                .logic
                .synopsis
                .as_ref()
                .map(|(not, synopsis)| (*not, synopsis.as_str()))
                .unwrap_or((false, ""));
            let input = input(synopsis, size, input_padding).on_input(LogicMessage::Synopsis);

            let not = checkbox(not)
                .label("NOT")
                .text_size(size)
                .on_toggle(LogicMessage::SynopsisComp)
                .size(size);

            row!(label, space::horizontal(), not, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let tags = {
            let label = sized_medium("Tags contain", size).width(width);

            let (not, tags) = trigger
                .logic
                .tags
                .as_ref()
                .map(|(not, tags)| (*not, tags.as_str()))
                .unwrap_or((false, ""));
            let input = input(tags, size, input_padding).on_input(LogicMessage::Tags);

            let not = checkbox(not)
                .label("NOT")
                .text_size(size)
                .on_toggle(LogicMessage::TagsComp)
                .size(size);

            row!(label, space::horizontal(), not, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let dir = {
            let label = sized_medium("Directory contains", size).width(width);

            let (not, dir) = trigger
                .logic
                .dir
                .as_ref()
                .map(|(not, dir)| (*not, dir.as_str()))
                .unwrap_or((false, ""));
            let input = input(dir, size, input_padding).on_input(LogicMessage::Dir);

            let not = checkbox(not)
                .label("NOT")
                .text_size(size)
                .on_toggle(LogicMessage::DirComp)
                .size(size);

            row!(label, space::horizontal(), not, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let last = {
            let label = sized_medium("Last watched", size).width(width);

            let comp = trigger
                .logic
                .last_watched
                .as_ref()
                .map(|(comp, _)| *comp)
                .unwrap_or_default();

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::LastComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let input = input(last, size, input_padding).on_input(LogicMessage::Last);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let duration = {
            let label = sized_medium("Duration", size).width(width);

            let (comp, duration) = trigger
                .logic
                .duration
                .as_ref()
                .map(|(comp, duration)| (*comp, *duration))
                .unwrap_or((Comparison::default(), 0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::DurationComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let duration = duration.to_string();
            let input = input(duration, size, input_padding).on_input(LogicMessage::Duration);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let progress = {
            let label = sized_medium("Progress", size).width(width);

            let (comp, progress) = trigger
                .logic
                .progress
                .as_ref()
                .map(|(comp, progress)| (*comp, *progress))
                .unwrap_or((Comparison::default(), 0.0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::ProgressComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let progress = format!("{progress:.2}");
            let input = input(progress, size, input_padding).on_input(LogicMessage::Progress);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let watch = {
            let label = sized_medium("Watch count", size).width(width);

            let (comp, count) = trigger
                .logic
                .watch_count
                .as_ref()
                .map(|(comp, count)| (*comp, *count))
                .unwrap_or((Comparison::default(), 0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::WatchComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let count = count.to_string();
            let input = input(count, size, input_padding).on_input(LogicMessage::Watch);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let release = {
            let label = sized_medium("Release date", size).width(width);

            let comp = trigger
                .logic
                .release
                .as_ref()
                .map(|(comp, _)| *comp)
                .unwrap_or_default();

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::ReleaseComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let input = input(release, size, input_padding).on_input(LogicMessage::Release);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let rating = {
            let label = sized_medium("Rating", size).width(width);

            let (comp, rating) = trigger
                .logic
                .rating
                .as_ref()
                .map(|(comp, rating)| (*comp, *rating))
                .unwrap_or((Comparison::default(), 0.0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::RatingComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let rating = format!("{rating:.2}");
            let input = input(rating, size, input_padding).on_input(LogicMessage::Rating);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let comment = {
            let label = sized_medium("Comments", size).width(width);

            let (comp, count) = trigger
                .logic
                .comment
                .as_ref()
                .map(|(comp, count)| (*comp, *count))
                .unwrap_or((Comparison::default(), 0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::CommentComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let count = count.to_string();
            let input = input(count, size, input_padding).on_input(LogicMessage::Comment);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        column!(
            title, name, synopsis, tags, dir, last, duration, progress, watch, release, rating,
            comment
        )
        .spacing(4.0)
        .align_x(Horizontal::Center)
    };

    let content = column!(
        rule::horizontal(1.0),
        name,
        media,
        roe,
        generate,
        cond.map(move |lsg| TriggerMessage::LogicInsert(id, lsg))
    )
    .spacing(8);

    let content = expandable(title, content)
        .width(Length::Fill)
        .expanded(open)
        .spacing(8)
        .on_expand(move |expand| TriggerMessage::ToggleExpandInsert(id, expand));

    let content = container(content)
        .style(theme::container::bw)
        .padding(padding);

    content
}

pub fn draw_delete_trigger<'a>(
    open: bool,
    trigger: &'a DeleteTrigger,
    roe: &bool,
    last: &'a str,
    release: &'a str,
    text_size: f32,
    input_padding: [f32; 2],
) -> impl Widget<TriggerMessage> + 'a {
    let id = trigger.id;
    let width = 200;
    let padding = [10, 12];

    let title = {
        let size = text_size;

        let kind = regular(trigger.media.to_string()).size(size / RATIO);
        let kind = container(kind).padding([1, 5]).style(|theme| {
            let default = theme::container::text_ps(theme);
            let border = default
                .border
                .color(default.text_color.unwrap_or_default())
                .width(0.75);

            container::Style { border, ..default }
        });

        let name = sized_medium(&trigger.name, size);

        let expand = if open { CHEV_DOWN } else { CHEV_LEFT };
        let expand = icons::icon(expand).size(size);

        let name = row!(expand, kind, name)
            .width(Length::Fill)
            .align_y(Vertical::Center)
            .spacing(6);

        let duplicate = button(icons::icon(COPY).size(size))
            .padding(0)
            .style(theme::button::text_primary)
            .on_press(TriggerMessage::DuplicateDelete(id));

        let remove = button(icons::icon(DELETE).size(size))
            .padding(0)
            .style(theme::button::text_danger)
            .on_press(TriggerMessage::RemoveDelete(id));

        row!(name, duplicate, remove,)
            .spacing(8)
            .align_y(Vertical::Center)
    };

    let name = {
        let name = sized_medium("Rule name", text_size);
        let input = text_input("", &trigger.name)
            .size(text_size)
            .on_input(move |name| TriggerMessage::NameDelete(id, name))
            .font(regular_font())
            .padding(input_padding)
            .width(Length::FillPortion(2));

        row!(name, space::horizontal().width(Length::Fill), input).align_y(Vertical::Center)
    };

    let media = {
        let label = sized_medium("Target Media", text_size);

        let options = if trigger.logic.tags.is_none() && trigger.logic.dir.is_none() {
            triggers::Media::VARIANTS
        } else {
            triggers::Media::ROOTS
        };

        let pick = pick_list(Some(trigger.media), options, ToString::to_string)
            .width(88.0)
            .style(theme::pick_list::default)
            .on_select(move |media| TriggerMessage::MediaDelete(id, media))
            .padding([2, 5])
            .handle(picklist_handle(text_size))
            .font(regular_font())
            .padding([5, 10])
            .text_size(text_size);

        row!(label, space::horizontal(), pick).align_y(Vertical::Center)
    };

    let roe = {
        let label = sized_medium("Run on existing media", text_size);
        let label = button(label)
            .padding(0)
            .style(theme::button::text)
            .on_press(TriggerMessage::ToggleROEDelete(id));
        let toggle = toggler(*roe)
            .on_toggle(move |checked| TriggerMessage::ROEDelete(id, checked))
            .style(theme::toggler::primary_inv);

        row!(label, space::horizontal(), toggle).align_y(Vertical::Center)
    };

    let cond = {
        let title = sized_medium("Conditions", text_size);
        let size = text_size / RATIO;
        let pick_padding = [2, 5];

        fn input<'a>(
            value: impl text::IntoFragment<'a>,
            size: f32,
            padding: impl Into<Padding>,
        ) -> text_input::TextInput<'a, LogicMessage, Theme> {
            text_input("", value)
                .size(size)
                .font(regular_font())
                .padding(padding)
                .align_x(Horizontal::Right)
                .width(160)
        }

        let name = {
            let label = sized_medium("Name contains", size).width(width);

            let (not, name) = trigger
                .logic
                .name
                .as_ref()
                .map(|(not, name)| (*not, name.as_str()))
                .unwrap_or((false, ""));
            let input = input(name, size, input_padding).on_input(LogicMessage::Name);

            let not = checkbox(not)
                .label("NOT")
                .text_size(size)
                .on_toggle(LogicMessage::NameComp)
                .size(size);

            row!(label, space::horizontal(), not, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let synopsis = {
            let label = sized_medium("Overview contains", size).width(width);

            let (not, synopsis) = trigger
                .logic
                .synopsis
                .as_ref()
                .map(|(not, synopsis)| (*not, synopsis.as_str()))
                .unwrap_or((false, ""));
            let input = input(synopsis, size, input_padding).on_input(LogicMessage::Synopsis);

            let not = checkbox(not)
                .label("NOT")
                .text_size(size)
                .on_toggle(LogicMessage::SynopsisComp)
                .size(size);

            row!(label, space::horizontal(), not, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let tags = {
            let label = sized_medium("Tags contain", size).width(width);

            let (not, tags) = trigger
                .logic
                .tags
                .as_ref()
                .map(|(not, tags)| (*not, tags.as_str()))
                .unwrap_or((false, ""));
            let input = input(tags, size, input_padding).on_input(LogicMessage::Tags);

            let not = checkbox(not)
                .label("NOT")
                .text_size(size)
                .on_toggle(LogicMessage::TagsComp)
                .size(size);

            row!(label, space::horizontal(), not, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let dir = {
            let label = sized_medium("Directory contains", size).width(width);

            let (not, dir) = trigger
                .logic
                .dir
                .as_ref()
                .map(|(not, dir)| (*not, dir.as_str()))
                .unwrap_or((false, ""));
            let input = input(dir, size, input_padding).on_input(LogicMessage::Dir);

            let not = checkbox(not)
                .label("NOT")
                .text_size(size)
                .on_toggle(LogicMessage::DirComp)
                .size(size);

            row!(label, space::horizontal(), not, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let last = {
            let label = sized_medium("Last watched", size).width(width);

            let comp = trigger
                .logic
                .last_watched
                .as_ref()
                .map(|(comp, _)| *comp)
                .unwrap_or_default();

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::LastComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let input = input(last, size, input_padding).on_input(LogicMessage::Last);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let duration = {
            let label = sized_medium("Duration", size).width(width);

            let (comp, duration) = trigger
                .logic
                .duration
                .as_ref()
                .map(|(comp, duration)| (*comp, *duration))
                .unwrap_or((Comparison::default(), 0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .on_select(LogicMessage::DurationComp)
                .style(theme::pick_list::default)
                .padding(pick_padding)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let duration = duration.to_string();
            let input = input(duration, size, input_padding).on_input(LogicMessage::Duration);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let progress = {
            let label = sized_medium("Progress", size).width(width);

            let (comp, progress) = trigger
                .logic
                .progress
                .as_ref()
                .map(|(comp, progress)| (*comp, *progress))
                .unwrap_or((Comparison::default(), 0.0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::ProgressComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let progress = format!("{progress:.2}");
            let input = input(progress, size, input_padding).on_input(LogicMessage::Progress);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let watch = {
            let label = sized_medium("Watch count", size).width(width);

            let (comp, count) = trigger
                .logic
                .watch_count
                .as_ref()
                .map(|(comp, count)| (*comp, *count))
                .unwrap_or((Comparison::default(), 0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::WatchComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let count = count.to_string();
            let input = input(count, size, input_padding).on_input(LogicMessage::Watch);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let release = {
            let label = sized_medium("Release date", size).width(width);

            let comp = trigger
                .logic
                .release
                .as_ref()
                .map(|(comp, _)| *comp)
                .unwrap_or_default();

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::ReleaseComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let input = input(release, size, input_padding).on_input(LogicMessage::Release);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let rating = {
            let label = sized_medium("Rating", size).width(width);

            let (comp, rating) = trigger
                .logic
                .rating
                .as_ref()
                .map(|(comp, rating)| (*comp, *rating))
                .unwrap_or((Comparison::default(), 0.0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::RatingComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let rating = format!("{rating:.2}");
            let input = input(rating, size, input_padding).on_input(LogicMessage::Rating);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        let comment = {
            let label = sized_medium("Comments", size).width(width);

            let (comp, count) = trigger
                .logic
                .comment
                .as_ref()
                .map(|(comp, count)| (*comp, *count))
                .unwrap_or((Comparison::default(), 0));

            let comp = pick_list(Some(comp), Comparison::VARIANTS, ToString::to_string)
                .padding(pick_padding)
                .style(theme::pick_list::default)
                .on_select(LogicMessage::CommentComp)
                .handle(picklist_handle(text_size))
                .font(regular_font())
                .text_size(text_size);

            let count = count.to_string();
            let input = input(count, size, input_padding).on_input(LogicMessage::Comment);

            row!(label, space::horizontal(), comp, input)
                .spacing(6.0)
                .align_y(Vertical::Center)
        };

        column!(
            title, name, synopsis, tags, dir, last, duration, progress, watch, release, rating,
            comment
        )
        .spacing(4.0)
        .align_x(Horizontal::Center)
    };

    let content = column!(
        rule::horizontal(1.0),
        name,
        media,
        roe,
        cond.map(move |lsg| TriggerMessage::LogicDelete(id, lsg))
    )
    .spacing(8);

    let content = expandable(title, content)
        .width(Length::Fill)
        .expanded(open)
        .spacing(8)
        .on_expand(move |expand| TriggerMessage::ToggleExpandDelete(id, expand));

    let content = container(content)
        .style(theme::container::bw)
        .padding(padding);

    content
}

pub fn draw_wishlist<'a>(state: &'a WishNewState) -> impl Widget<HomeMessage> + 'a {
    let width = 550;
    let height = 325;
    let size = P;
    let padding = Padding::from([6, 6]);

    let name = {
        let name = match state.kind {
            WishKindSelection::Movie => "Movie name",
            _ => "Show name",
        };
        let is_root = matches!(
            state.kind,
            WishKindSelection::Show | WishKindSelection::Movie
        );

        let label = medium(name);

        let input_style = theme::text_input::required(state.invalid_name());

        let input = text_input("", state.name())
            .id(state.name_input.clone())
            .on_input(|input| HomeMessage::WishViewMessage(WishViewMessage::Name(input)))
            .on_submit_maybe(is_root.then_some(HomeMessage::WishViewMessage(WishViewMessage::Save)))
            .font(regular_font())
            .padding(padding)
            .size(P)
            .style(input_style)
            .width(Length::Fill);

        column!(label, input).spacing(3)
    };

    let extra: Option<Element<'_, HomeMessage>> = match state.kind {
        WishKindSelection::Show | WishKindSelection::Movie => None,
        WishKindSelection::Season => {
            let label = medium("Season number:");
            let input_style = theme::text_input::required(state.invalid_season());

            let input = text_input("", state.season())
                .id(state.season_input.clone())
                .on_input(|input| HomeMessage::WishViewMessage(WishViewMessage::Season(input)))
                .align_x(Horizontal::Right)
                .font(regular_font())
                .size(P)
                .padding([4, 6])
                .style(input_style)
                .width(40.0);

            Some(
                row!(label, input)
                    .spacing(12.0)
                    .align_y(Vertical::Center)
                    .boxed(),
            )
        }
        WishKindSelection::Episode => {
            let padding = [4, 6];

            let season = {
                let label = medium("Season number:");
                let input_style = theme::text_input::required(state.invalid_season());

                let input = text_input("", state.season())
                    .id(state.season_input.clone())
                    .on_input(|input| HomeMessage::WishViewMessage(WishViewMessage::Season(input)))
                    .font(regular_font())
                    .align_x(Horizontal::Right)
                    .size(P)
                    .padding(padding)
                    .style(input_style)
                    .width(40.0);

                row!(label, input).spacing(12.0).align_y(Vertical::Center)
            };

            let episode = {
                let label = medium("Episode number:");
                let input_style = theme::text_input::required(state.invalid_episode());

                let input = text_input("", state.episode())
                    .id(state.episode_input.clone())
                    .on_input(|input| HomeMessage::WishViewMessage(WishViewMessage::Episode(input)))
                    .size(P)
                    .align_x(Horizontal::Right)
                    .font(regular_font())
                    .padding(padding)
                    .style(input_style)
                    .width(40.0);

                row!(label, input).spacing(12.0).align_y(Vertical::Center)
            };

            Some(
                row!(season, episode)
                    .spacing(40)
                    .align_y(Vertical::Center)
                    .boxed(),
            )
        }
    };

    let source = {
        let label = medium("Source:");
        let handle = picklist_handle(size);

        let source = pick_list(Some(state.source), SourceSet::VARIANTS, |source| {
            source.to_str().to_owned()
        })
        .style(theme::pick_list::default)
        .font(regular_font())
        .on_select(|kind| HomeMessage::WishViewMessage(WishViewMessage::Source(kind)))
        .handle(handle)
        .padding([5, 10])
        .text_size(size);

        row!(label, space::horizontal(), source)
            .spacing(40.0)
            .align_y(Vertical::Center)
    };

    let kind = {
        let label = medium("Media Type:");
        let handle = picklist_handle(size);

        let kind = pick_list(Some(state.kind), WishKindSelection::VARIANTS, |kind| {
            match kind {
                WishKindSelection::Movie => "Movie",
                WishKindSelection::Show => "Show",
                WishKindSelection::Season => "Season",
                WishKindSelection::Episode => "Episode",
            }
            .to_owned()
        })
        .style(theme::pick_list::default)
        .font(regular_font())
        .on_select(|kind| HomeMessage::WishViewMessage(WishViewMessage::Kind(kind)))
        .handle(handle)
        .padding([5, 10])
        .text_size(size);

        row!(label, space::horizontal(), kind)
            .spacing(40.0)
            .align_y(Vertical::Center)
    };

    let id = {
        let label = medium("Source Id (optional):");

        let input = text_input("", &state.source_id)
            .on_input(|input| HomeMessage::WishViewMessage(WishViewMessage::SourceId(input)))
            .align_x(Horizontal::Right)
            .style(theme::text_input::default)
            .font(regular_font())
            .size(P)
            .padding([4, 6])
            .width(80.0);

        row!(label, space::horizontal(), input).align_y(Vertical::Center)
    };

    let actions = column!(dialog_actions(
        HomeMessage::WishViewMessage(WishViewMessage::Save),
        HomeMessage::CloseModal
    ))
    .align_x(Horizontal::Center)
    .width(Length::Fill);

    let content = column!(name, extra, kind, source, id).spacing(16.0);

    let content = column!(content, actions).spacing(20.0);

    modal_container(content)
        .width(width)
        .height(Length::Fit.max(height))
}

pub fn draw_wish<'a>(wish: &'a WishThumbnail, now: Instant) -> impl Widget<HomeMessage> + 'a {
    modal_container(wish.modal(now).map(HomeMessage::Wishlist))
        .width(450)
        .padding([8, 12])
        .align_y(Vertical::Top)
}

pub fn draw_movie_edit<'a>(
    state: &'a MovieEditState,
    videos: &'a [VideoInfo],
    audio: &'a [Audio],
    subs: &'a [Subtitle],
    dirs: impl Iterator<Item = &'a Directory>,
) -> impl Widget<HomeMessage> + 'a {
    let name = media_name(&state.placeholder, state.name(), MovieEditMessage::Name);

    let overview = media_overview(&state.overview, MovieEditMessage::Overview);

    let ratings = media_rating(
        &state.ratings,
        MovieEditMessage::Rating,
        MovieEditMessage::Rate,
    );

    let watched = media_mark(state.watched, MovieEditMessage::MarkWatched);

    let archive = media_archive(state.archive, MovieEditMessage::Archive);

    let videos = draw_videos(videos, state.selected_video, MovieEditMessage::Video);

    let audio = draw_audio(audio, state.selected_audio, MovieEditMessage::Audio);

    let subtitles = draw_subs(
        subs,
        state.selected_sub,
        MovieEditMessage::Subtitle,
        MovieEditMessage::SubDelete,
    );

    let source = media_source(&state.source, Some(MovieEditMessage::Source));

    let source_id = media_source_id(state.source, &state.source_id, MovieEditMessage::SourceId);

    let refetch = media_icon_btn(REFRESH, "Refetch metadata").on_press(MovieEditMessage::Refetch);

    let remove = media_delete_btn(MovieEditMessage::Remove);

    let poster = media_image(
        "Poster",
        state.poster.as_deref(),
        MovieEditMessage::PickPoster,
    );

    let backdrop = media_image(
        "Backdrop",
        state.backdrop.as_deref(),
        MovieEditMessage::PickBackdrop,
    );

    let dir = media_dir_select(
        dirs,
        state.dir,
        MovieEditMessage::Directory,
        state.expanded_dirs(),
        MovieEditMessage::DirExpanded,
    );

    let path = media_path(&state.path, MovieEditMessage::PickPath);

    let content = column!(
        media_section("DETAILS", [name.boxed(), overview.boxed(), ratings.boxed()]),
        media_section("STATUS", [watched.boxed(), archive.boxed()]),
        media_section(
            "PLAYBACK",
            [videos.boxed(), audio.boxed(), subtitles.boxed()]
        ),
        media_section("ARTWORK", [poster.boxed(), backdrop.boxed()]),
        media_section(
            "METADATA",
            [source.boxed(), source_id.boxed(), refetch.boxed()]
        ),
        media_section("FILE", [dir.boxed(), path.boxed()]),
        rule::horizontal(1.0),
        remove
    )
    .spacing(32);

    media_layout(
        content.map(HomeMessage::MovieEdit),
        HomeMessage::MovieEdit(MovieEditMessage::Save),
    )
}

pub fn draw_show_edit<'a>(
    state: &'a ShowEditState,
    dirs: impl Iterator<Item = &'a Directory>,
) -> impl Widget<HomeMessage> + 'a {
    let name = media_name(&state.placeholder, state.name(), ShowEditMessage::Name);

    let overview = media_overview(&state.overview, ShowEditMessage::Overview);

    let ratings = media_rating(
        &state.ratings,
        ShowEditMessage::Rating,
        ShowEditMessage::Rate,
    );

    let watched = media_mark(state.watched, ShowEditMessage::MarkWatched);

    let archive = media_archive(state.archive, ShowEditMessage::Archive);

    let source = media_source(&state.source, Some(ShowEditMessage::Source));

    let source_id = media_source_id(state.source, &state.source_id, ShowEditMessage::SourceId);

    let refetch = media_icon_btn(REFRESH, "Refetch metadata").on_press(ShowEditMessage::Refetch);

    let remove = media_delete_btn(ShowEditMessage::Remove);

    let poster = media_image(
        "Poster",
        state.poster.as_deref(),
        ShowEditMessage::PickPoster,
    );

    let backdrop = media_image(
        "Backdrop",
        state.backdrop.as_deref(),
        ShowEditMessage::PickBackdrop,
    );

    let dir = media_dir_select(
        dirs,
        state.dir,
        ShowEditMessage::Directory,
        state.dirs_expanded,
        ShowEditMessage::DirExpanded,
    );

    let path = media_path(&state.path, ShowEditMessage::PickPath);

    let content = column!(
        media_section("DETAILS", [name.boxed(), overview.boxed(), ratings.boxed()]),
        media_section("STATUS", [watched.boxed(), archive.boxed()]),
        media_section("ARTWORK", [poster.boxed(), backdrop.boxed()]),
        media_section(
            "METADATA",
            [source.boxed(), source_id.boxed(), refetch.boxed()]
        ),
        media_section("FILE", [dir.boxed(), path.boxed()]),
        rule::horizontal(1.0),
        remove
    )
    .spacing(32);

    media_layout(
        content.map(HomeMessage::ShowEdit),
        HomeMessage::ShowEdit(ShowEditMessage::Save),
    )
}

pub fn draw_season_edit<'a>(state: &'a SeasonEditState) -> impl Widget<HomeMessage> + 'a {
    let name = media_name(&state.placeholder, state.name(), SeasonEditMessage::Name);

    let overview = media_overview(&state.overview, SeasonEditMessage::Overview);

    let ratings = media_rating(
        &state.ratings,
        SeasonEditMessage::Rating,
        SeasonEditMessage::Rate,
    );

    let watched = media_mark(state.watched, SeasonEditMessage::MarkWatched);

    let archive = media_archive(state.archive, SeasonEditMessage::Archive);

    let source = media_source(&state.source, None::<fn(_) -> SeasonEditMessage>);

    let source_id = media_source_id(state.source, &state.source_id, SeasonEditMessage::SourceId);

    let refetch = media_icon_btn(REFRESH, "Refetch metadata").on_press(SeasonEditMessage::Refetch);

    let remove = media_delete_btn(SeasonEditMessage::Remove);

    let poster = media_image(
        "Poster",
        state.poster.as_deref(),
        SeasonEditMessage::PickPoster,
    );

    let dir = media_dir(&state.dir);

    let path = media_path(&state.path, SeasonEditMessage::PickPath);

    let content = column!(
        media_section("DETAILS", [name.boxed(), overview.boxed(), ratings.boxed()]),
        media_section("STATUS", [watched.boxed(), archive.boxed()]),
        media_section("ARTWORK", [poster.boxed()]),
        media_section(
            "METADATA",
            [source.boxed(), source_id.boxed(), refetch.boxed()]
        ),
        media_section("FILE", [dir.boxed(), path.boxed()]),
        rule::horizontal(1.0),
        remove
    )
    .spacing(32);

    media_layout(
        content.map(HomeMessage::SeasonEdit),
        HomeMessage::SeasonEdit(SeasonEditMessage::Save),
    )
}

pub fn draw_episode_edit<'a>(
    state: &'a EpisodeEditState,
    videos: &'a [VideoInfo],
    audio: &'a [Audio],
    subs: &'a [Subtitle],
) -> impl Widget<HomeMessage> + 'a {
    let name = media_name(&state.placeholder, state.name(), EpisodeEditMessage::Name);

    let overview = media_overview(&state.overview, EpisodeEditMessage::Overview);

    let ratings = media_rating(
        &state.ratings,
        EpisodeEditMessage::Rating,
        EpisodeEditMessage::Rate,
    );

    let watched = media_mark(state.watched, EpisodeEditMessage::MarkWatched);

    let archive = media_archive(state.archive, EpisodeEditMessage::Archive);

    let videos = draw_videos(videos, state.selected_video, EpisodeEditMessage::Video);

    let audio = draw_audio(audio, state.selected_audio, EpisodeEditMessage::Audio);

    let subtitles = draw_subs(
        subs,
        state.selected_sub,
        EpisodeEditMessage::Subtitle,
        EpisodeEditMessage::SubDelete,
    );

    let source = media_source(&state.source, None::<fn(_) -> EpisodeEditMessage>);

    let source_id = media_source_id(state.source, &state.source_id, EpisodeEditMessage::SourceId);

    let refetch = media_icon_btn(REFRESH, "Refetch metadata").on_press(EpisodeEditMessage::Refetch);

    let dir = media_dir(&state.dir);

    let path = media_path(&state.path, EpisodeEditMessage::PickPath);

    let remove = media_delete_btn(EpisodeEditMessage::Remove);

    let poster = media_image(
        "Poster",
        state.poster.as_deref(),
        EpisodeEditMessage::PickPoster,
    );

    let content = column!(
        media_section("DETAILS", [name.boxed(), overview.boxed(), ratings.boxed()]),
        media_section("STATUS", [watched.boxed(), archive.boxed()]),
        media_section(
            "PLAYBACK",
            [videos.boxed(), audio.boxed(), subtitles.boxed()]
        ),
        media_section("ARTWORK", [poster.boxed()]),
        media_section(
            "METADATA",
            [source.boxed(), source_id.boxed(), refetch.boxed()]
        ),
        media_section("FILE", [dir.boxed(), path.boxed()]),
        rule::horizontal(1.0),
        remove
    )
    .spacing(32);

    media_layout(
        content.map(HomeMessage::EpisodeEdit),
        HomeMessage::EpisodeEdit(EpisodeEditMessage::Save),
    )
}

fn draw_videos<'a, Message: 'a + Clone, F>(
    videos: &'a [VideoInfo],
    selected: Option<VideoInfoId>,
    on_select: F,
) -> Option<impl Widget<Message> + 'a>
where
    F: Fn(VideoInfoId) -> Message + 'a + Clone,
{
    if videos.is_empty() {
        return None;
    }

    let to_string = |video: &VideoInfo| {
        [
            video.codec.clone(),
            Some(video.resolution()),
            (video.framerate > 0.0).then(|| format!("{:.1} fps", video.framerate)),
        ]
        .into_iter()
        .flatten()
        .flat_map(|value| [String::from(" • "), value])
        .skip(1)
        .collect::<String>()
    };

    let selected = selected.and_then(|id| videos.iter().find(|video| video.id == id));

    let list = pick_list(selected, videos, to_string).on_select(move |video| on_select(video.id));

    Some(media_playback_chips(
        "VIDEO",
        videos.len(),
        list,
        widget::void(),
    ))
}

fn draw_audio<'a, Message: 'a + Clone, F>(
    audio: &'a [Audio],
    selected: Option<AudioId>,
    on_select: F,
) -> Option<impl Widget<Message> + 'a>
where
    F: Fn(AudioId) -> Message + 'a + Clone,
{
    if audio.is_empty() {
        return None;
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

    let to_string = |audio: &Audio| {
        [
            audio.lang.as_deref().and_then(known),
            audio.codec.clone(),
            (audio.channels > 0).then(|| channels(audio.channels)),
        ]
        .into_iter()
        .flatten()
        .flat_map(|value| [String::from(" • "), value])
        .skip(1)
        .collect::<String>()
    };

    let selected = selected.and_then(|id| audio.iter().find(|audio| audio.id == id));

    let list = pick_list(selected, audio, to_string).on_select(move |audio| on_select(audio.id));

    Some(media_playback_chips(
        "AUDIO",
        audio.len(),
        list,
        widget::void(),
    ))
}

fn draw_subs<'a, Message: 'a + Clone, F>(
    subs: &'a [Subtitle],
    selected: Option<SubtitleId>,
    on_select: F,
    on_delete: impl Fn(SubtitleId) -> Message + 'a,
) -> Option<impl Widget<Message> + 'a>
where
    F: Fn(SubtitleId) -> Message + 'a + Clone,
{
    if subs.is_empty() {
        return None;
    }

    let to_string = |sub: &Subtitle| match &sub.kind {
        registry::models::SubtitleKind::Embedded => {
            format!("{} • {}", sub.lang, sub.title)
        }
        registry::models::SubtitleKind::Loaded { path, .. } => {
            let path = trim_path(path, 1);
            format!("External • {path}")
        }
    };

    let (selected, external_selected) = selected
        .and_then(|id| {
            subs.iter().find_map(|sub| {
                if sub.id == id {
                    Some((
                        sub,
                        matches!(sub.kind, registry::models::SubtitleKind::Loaded { .. })
                            .then_some(sub.id),
                    ))
                } else {
                    None
                }
            })
        })
        .unzip();

    let list = pick_list(selected, subs, to_string).on_select(move |sub| on_select(sub.id));

    let delete = external_selected.flatten().map(|id| {
        tooltip(
            button(icon(CANCEL).size(H7))
                .style(theme::button::text)
                .padding(0)
                .on_press(on_delete(id)),
            "Remove subtitle",
        )
    });

    Some(media_playback_chips("SUBTITLE", subs.len(), list, delete))
}

fn media_playback_chips<'a, Message: 'a + Clone, T: PartialEq + Clone>(
    label: &'a str,
    count: usize,
    list: widget::PickList<'a, T, &'a [T], &T, Message, Theme>,
    delete: impl Widget<Message> + 'a,
) -> impl Widget<Message> + 'a {
    let label = {
        let label = media_label(label);

        let count = (count > 1).then(|| {
            container(sized_medium(count, H8))
                .padding([2, 4])
                .style(theme::container::bordered)
        });

        row!(label, count)
            .spacing(6)
            .align_y(Vertical::Center)
            .width(100)
    };

    let list = list
        .style(theme::pick_list::secondary)
        .ellipsis(text::Ellipsis::End)
        .width(Length::Fill)
        .font(regular_font())
        .handle(picklist_handle(H7))
        .padding([5, 10])
        .text_size(H7);

    let content = row!(list, delete)
        .width(Length::Fill)
        .spacing(8)
        .align_y(Vertical::Center);

    let content = row!(label, content).spacing(0).align_y(Vertical::Center);

    container(content)
        .padding([5, 12])
        .style(|theme| theme::container::bordered(theme))
}

fn media_label<'a>(label: impl text::IntoFragment<'a>) -> text::Text<'a, Theme> {
    sized_medium(label, H7)
}

fn media_name<'a, Message: 'a + Clone>(
    placeholder: &'a str,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let label = media_label("Name");

    let input = text_input(placeholder, value)
        .on_input(on_input)
        .font(regular_font())
        .style(theme::text_input::default)
        .padding(PADDING_5)
        .style(theme::text_input::secondary)
        .width(Length::Fill);

    column!(label, input).spacing(3)
}

fn media_overview<'a, Message: 'a + Clone>(
    content: &'a text_editor::Content,
    on_edit: impl Fn(text_editor::Action) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let label = media_label("Overview");

    let content = text_editor(content)
        .padding(PADDING_5)
        .height(175)
        .font(regular_font())
        .style(theme::text_editor::secondary)
        .on_action(on_edit);

    column!(label, content).spacing(3)
}

fn media_rating<'a, Message: 'a + Clone>(
    rating: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
    on_rate: impl Fn(u8) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let label = media_label("Rating");

    let stars = {
    let rating = rating.parse::<f32>().ok();

        rating_stars(rating, on_rate)
    };

    let content = {
        let extra = sized_regular("/5", P);

        let value = text_input("", rating)
            .font(regular_font())
            .padding([3, 5])
            .align_x(Horizontal::Right)
            .width(50.0)
            .size(P)
            .style(theme::text_input::secondary)
            .on_input(on_input);

        row!(value, extra).spacing(2.0).align_y(Vertical::Center)
    };

    let content = row!(stars, content).spacing(20).align_y(Vertical::Center);

    column!(label, content).spacing(4)
}

pub fn rating_stars<'a, Message: 'a + Clone>(
    rating: Option<f32>,
    on_rate: impl Fn(u8) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let star = move |unicode: char, value: u8| {
        button(icon(unicode).size(P).style(theme::text::ps))
            .padding(0)
            .style(theme::button::text)
            .on_press(on_rate(value + 1))
    };

    match rating {
        Some(value) => {
            let rating = (value * 10.0).round() / 10.0;

            let s_n = (rating.trunc() as u8).clamp(0, 5);
            let rem = 5 - s_n;
            let frac = rating.fract() >= 0.5;
            let u_n = if frac { rem.saturating_sub(1) } else { rem };
            let f_n = rem - u_n;

            let stars = (0..s_n).map(|i| star(STAR, i));
            let frac = (s_n..s_n + f_n).map(|i| star(HALF_STAR, i));
            let unstars = (s_n + f_n..s_n + f_n + u_n).map(|i| star(UNSTAR, i));

            row(stars.chain(frac).chain(unstars))
                .spacing(6.0)
                .align_y(Vertical::Center)
        }
        None => row((0..5).map(|i| star(UNSTAR, i)))
            .align_y(Vertical::Center)
            .spacing(6.0),
    }
}

fn media_mark<'a, Message: 'a + Clone>(
    watched: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let label = media_label("Mark as watched");

    let content = toggler(watched).size(H5).on_toggle(on_toggle);

    row!(label, space::horizontal(), content).align_y(Vertical::Center)
}

fn media_archive<'a, Message: 'a + Clone>(
    archive: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let label = media_label("Archive");
    let help = help(
        "Preserve entries for media that has been archived, compressed, or moved elsewhere. Archived media remains in your library but cannot be played until it becomes available again.",
        H7,
    );
    let label = row!(label, help).spacing(4).align_y(Vertical::Center);

    let content = toggler(archive).size(H5).on_toggle(on_toggle);

    row!(label, space::horizontal(), content).align_y(Vertical::Center)
}

fn media_source<'a, Message: 'a + Clone>(
    source: &'a SourceSet,
    on_select: Option<impl Fn(SourceSet) -> Message + 'a>,
) -> impl Widget<Message> + 'a {
    let size = H7;
    let label = media_label("Source");
    let handle = picklist_handle(size);

    let source = match on_select {
        Some(on_select) => pick_list(Some(source), SourceSet::VARIANTS, |source| {
            source.to_str().to_owned()
        })
        .style(theme::pick_list::default)
        .font(regular_font())
        .on_select(on_select)
        .handle(handle)
        .padding([5, 10])
        .text_size(size)
        .boxed(),
        None => sized_medium(source.to_str(), H7).boxed(),
    };

    row!(label, space::horizontal(), source)
        .spacing(40.0)
        .align_y(Vertical::Center)
}

fn media_source_id<'a, Message: 'a + Clone>(
    source: SourceSet,
    id: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> impl Widget<Message> + 'a {
    let source_id = match source {
        SourceSet::Tmdb => {
            let label = media_label("Source ID");
            let opt = sized_medium("(optional)", H8).style(theme::text::ns);

            let label = row([label, opt]).spacing(4).align_y(Vertical::Center);

            let input = text_input("e.g. 2493", id)
                .on_input(on_input)
                .style(theme::text_input::secondary)
                .font(regular_font())
                .size(P)
                .padding(PADDING_5)
                .width(Length::Fill);

            Some(column!(label, input).spacing(4))
        }
        SourceSet::None => None,
    };

    source_id
}

fn media_icon_btn<'a, Message: 'a + Clone>(
    codepoint: char,
    label: &'a str,
) -> button::Button<'a, Message, impl Widget<Message> + 'a, Theme> {
    let size = H7;

    let refetch = row!(icon(codepoint).size(size), sized_medium(label, size))
        .spacing(4.0)
        .align_y(Vertical::Center);

    button(refetch)
        .style(theme::button::subtle)
        .padding([6, 14])
}

fn media_delete_btn<'a, Message: 'a + Clone>(on_delete: Message) -> impl Widget<Message> + 'a {
    media_icon_btn(DELETE, "Delete from library")
        .on_press(on_delete)
        .style(theme::button::text_danger_out)
}

fn media_image<'a, Message: 'a + Clone>(
    label: &'a str,
    path: Option<&'a std::path::Path>,
    on_press: Message,
) -> impl Widget<Message> + 'a {
    let size = H7;
    let label = media_label(label);

    let content = match path {
        Some(path) => {
            let path = trim_path(path, 3);
            let path = path_container(path, size, true).style(theme::container::bw);

            let redo = icon(REFRESH);

            button(row!(redo, path).spacing(3.0).align_y(Vertical::Center))
                .padding(0)
                .style(theme::button::text)
                .on_press(on_press)
                .boxed()
        }
        None => {
            let upload = row!(icon(UPLOAD).size(size), sized_medium("Replace", size))
                .spacing(4.0)
                .align_y(Vertical::Center);

            button(upload)
                .style(theme::button::subtle)
                .on_press(on_press)
                .boxed()
        }
    };

    row!(label, space::horizontal(), content).align_y(Vertical::Center)
}

fn media_dir<'a, Message: 'a>(path: &'a std::path::Path) -> impl Widget<Message> + 'a {
    let size = H7;
    let label = media_label("Parent Directory:");

    let path = trim_path(path, 3);
    let content = path_container(path, size, true);

    row!(label, space::horizontal(), content).align_y(Vertical::Center)
}

fn media_section<'a, Message: 'a>(
    label: &'a str,
    items: impl IntoIterator<Item = Element<'a, Message>>,
) -> impl Widget<Message> + 'a {
    column!(
        sized_medium(label, H8).style(theme::text::bw),
        column(items).spacing(16)
    )
    .spacing(10)
}

fn media_dir_select<'a, Message: 'a + Clone, F>(
    dirs: impl Iterator<Item = &'a Directory>,
    selected: DirectoryId,
    on_select: F,
    expanded: bool,
    on_expand: impl Fn(bool) -> Message + 'a,
) -> impl Widget<Message> + 'a
where
    F: Fn(DirectoryId) -> Message + 'a + Clone,
{
    let size = H7;

    let label = {
        let icon = if expanded {
            icons::CHEV_UP
        } else {
            icons::CHEV_DOWN
        };
        let icon = icons::icon(icon).size(P);

        row!(media_label("Parent Directory"), space::horizontal(), icon)
            .width(Length::Fill)
            .padding([2, 2])
    };

    let radio = table::column(empty(), |dir: &Directory| {
        radio("", dir.id, Some(selected), on_select.clone())
            .size(12)
            .spacing(0)
    })
    .align_y(Vertical::Center);

    let path = table::column(empty(), |dir: &Directory| {
        let path = trim_path(&dir.path, 4);

        button(
            marquee(path)
                .ellipsis(text::Ellipsis::Start)
                .size(size)
                .font(mono_font()),
        )
        .on_press(on_select(dir.id))
        .padding(0)
        .style(theme::button::text)
    })
    .align_y(Vertical::Center);

    let content = table([radio, path], dirs).separator(0);

    expandable(label, content)
        .width(Length::Fill)
        .expanded(expanded)
        .on_expand(on_expand)
        .spacing(0)
}

fn media_path<'a, Message: 'a + Clone>(
    path: &'a std::path::Path,
    on_press: Message,
) -> impl Widget<Message> + 'a {
    let label = media_label("Path");

    let content = {
        let path = trim_path(path, 3);
        let path = path_container(path, H7, true)
            .style(theme::container::bw)
            .width(Length::Fill)
            .padding([4, 8]);

        let redo = icon(REFRESH);

        button(row!(path, redo).spacing(6.0).align_y(Vertical::Center))
            .padding(0)
            .on_press(on_press)
            .style(theme::button::text)
    };

    column!(label, space::horizontal(), content)
}

fn media_layout<'a>(
    content: impl Widget<HomeMessage> + 'a,
    on_save: HomeMessage,
) -> impl Widget<HomeMessage> + 'a {
    let actions = column!(
        rule::horizontal(1.0),
        dialog_actions(on_save, HomeMessage::CloseModal)
    )
    .spacing(10)
    .align_x(Horizontal::Center)
    .width(Length::Fill);

    let content = scrollable(content)
        .direction(scrollable::Direction::Vertical(scrollable::scrollbar()))
        .spacing(8)
        .height(Length::Fill);

    let content = column!(content, actions).spacing(28);

    modal_container(content)
        .width(500)
        .padding(Padding::ZERO.vertical(12).left(16).right(3))
        .align_y(Vertical::Top)
}

fn help<'a, Message: 'a>(
    label: &'a str,
    size: f32,
) -> widget::Tooltip<impl Widget<Message>, impl Widget<Message>> {
    tooltip(icons::icon(icons::HELP).size(size), label)
}
