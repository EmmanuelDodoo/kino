use super::{HomeMessage, PageKind, shared::*};
use crate::utils::{Scroll, icons::*, scroll_to, scrollable, typo::*};
use crate::{Widget, theme};
use iced::{
    Length, Task,
    alignment::{Horizontal, Vertical},
    time::Instant,
    widget::{self, button, column, container, grid, popover, row, rule, space},
};
use registry::models::{
    CollectionId,
    collection::{CollectionView, Sort, SortKind},
};

const TEXT_SIZE: f32 = H7;

#[derive(Debug, Clone, Copy)]
pub enum CollectionsMessage {
    Details(CollectionId),
    Scroll(scrollable::Scroll),
    Sort(SortKind),
    Reverse,
    ToggleSort,
    New,
}

#[derive(Debug, Clone)]
pub struct Collections {
    scroll: Scroll,
    show_sort: bool,
    sort: Sort,
}

impl Collections {
    pub fn boot() -> (Self, Task<CollectionsMessage>) {
        let (new, id) = Self::new();
        let scroll = scroll_to(id, scrollable::AbsoluteOffset::<f32>::default());

        (new, scroll)
    }

    fn new() -> (Self, widget::Id) {
        let scroll = Scroll::new();
        let id = scroll.id.clone();

        (
            Self {
                scroll,
                sort: Sort::default(),
                show_sort: false,
            },
            id,
        )
    }

    pub fn update(&mut self, message: CollectionsMessage) -> Option<HomeMessage> {
        match message {
            CollectionsMessage::Details(key) => {
                let msg = HomeMessage::Goto(PageKind::Collection(key));
                Some(msg)
            }
            CollectionsMessage::Scroll(scroll) => {
                self.scroll.offset = scroll.destination().absolute_offset();
                None
            }
            CollectionsMessage::Sort(kind) => {
                if kind == self.sort.kind {
                    return None;
                }

                self.sort = Sort { kind, asc: true };
                Some(HomeMessage::RefreshContent)
            }
            CollectionsMessage::Reverse => {
                self.sort.asc = !self.sort.asc;
                Some(HomeMessage::RefreshContent)
            }
            CollectionsMessage::New => Some(HomeMessage::NewCollection),
            CollectionsMessage::ToggleSort => {
                self.show_sort = !self.show_sort;
                None
            }
        }
    }

    pub fn get_sort(&self) -> Sort {
        self.sort
    }

    fn sorts(&self) -> impl Widget<CollectionsMessage> {
        let sorts = SortKind::VISIBLE.into_iter().map(|kind| {
            let selected = self.sort.kind == *kind;
            let asc = if selected { self.sort.asc } else { true };

            let label = sized_medium(kind.label(), TEXT_SIZE);
            let desc = sized_medium(kind.desc(asc), TEXT_SIZE).align_x(Horizontal::Right);

            let reverse = selected.then(|| {
                let code = if asc { UPS } else { DOWNS };
                button(
                    icon(code)
                        .size(TEXT_SIZE / RATIO)
                        .style(theme::text::secondary),
                )
                .on_press(CollectionsMessage::Reverse)
                .style(theme::button::text)
                .padding(0)
            });

            let content = row!(label, space::horizontal(), desc, reverse)
                .spacing(2)
                .align_y(Vertical::Center)
                .width(212);

            button(content)
                .padding([4, 6])
                .on_press(CollectionsMessage::Sort(*kind))
                .style(if selected {
                    theme::button::text_primary_2
                } else {
                    theme::button::subtle_2
                })
        });

        let sorts = column(sorts).spacing(4);

        let header = sized_medium("SORT BY", TEXT_SIZE).style(theme::text::bw);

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

    fn top(&self) -> impl Widget<CollectionsMessage> {
        let padding = [4, 8];

        let sort = {
            let handle = if self.show_sort { CHEV_UP } else { CHEV_DOWN };
            let handle = icon(handle).size(TEXT_SIZE / RATIO);

            let first = {
                let text = [self.sort.label(), self.sort.desc()].join(", ");

                sized_medium(text, TEXT_SIZE)
            };

            let content = row!(
                icon(SORT).size(TEXT_SIZE / RATIO),
                sized_medium("Sort:", TEXT_SIZE).style(theme::text::bw),
                first,
                space::horizontal(),
                handle,
            )
            .align_y(Vertical::Center)
            .spacing(6);

            let content = button(content)
                .padding(padding)
                .style(theme::button::subtle_2)
                .on_press(CollectionsMessage::ToggleSort)
                .width(232);

            popover(content, self.show_sort.then(|| self.sorts()))
                .position(popover::Position::Bottom)
                .on_close(CollectionsMessage::ToggleSort)
                .gap(8)
        };

        let new = button(
            row!(
                icon(ADD).size(TEXT_SIZE / RATIO),
                sized_medium("New collection", TEXT_SIZE)
            )
            .align_y(Vertical::Center)
            .spacing(6),
        )
        .padding(padding)
        .style(theme::button::primary)
        .on_press(CollectionsMessage::New);

        let content = row!(sort, space::horizontal(), new)
            .spacing(12)
            .width(Length::Fill)
            .align_y(Vertical::Center);

        container(content).padding([8, 8])
    }

    pub fn view<'a>(
        &'a self,
        thumbnails: &'a [CollectionThumbnail],
        now: Instant,
    ) -> impl Widget<CollectionsMessage> + 'a {
        let top = self.top();

        let mut pinned = vec![];
        let mut shown = vec![];
        let mut hidden = vec![];

        for thumbnail in thumbnails {
            match thumbnail.collection.view {
                CollectionView::Pinned => pinned.push(thumbnail),
                CollectionView::Shown => shown.push(thumbnail),
                CollectionView::Hidden => hidden.push(thumbnail),
            }
        }

        let content = column!(
            self.grid("Pinned", pinned, now),
            self.grid("In the sidebar", shown, now),
            self.grid("Hidden", hidden, now),
        )
        .spacing(16);

        let content = container(
            scrollable(content)
                .id(self.scroll.id.clone())
                .on_scroll(CollectionsMessage::Scroll),
        )
        .padding(iced::padding::horizontal(10).top(5).bottom(16));

        column!(top, content).spacing(8)
    }

    pub fn update_scroll(&mut self) -> Task<()> {
        scroll_to(self.scroll.id.clone(), self.scroll.offset)
    }

    fn grid<'a>(
        &self,
        label: &'a str,
        thumbnails: Vec<&'a CollectionThumbnail>,
        now: Instant,
    ) -> impl Widget<CollectionsMessage> + 'a {
        let n = thumbnails.len();

        if n == 0 {
            return None;
        }

        let label = {
            let label = sized_medium(label, H6);
            let n = sized_medium(format!("{n} collections"), H7).style(theme::text::bw);
            let label = row([label, n]).spacing(16).align_y(Vertical::Center);

            column!(label, rule::horizontal(1.0))
                .padding([0, 8])
                .spacing(4)
        };

        let content = thumbnails
            .iter()
            .map(|thumbnail| thumbnail.view(CollectionsMessage::Details, now));

        let content = grid(content)
            .spacing(16)
            .fluid(CollectionThumbnail::CARD_WIDTH)
            .height(grid::aspect_ratio(
                CollectionThumbnail::CARD_WIDTH,
                CollectionThumbnail::CARD_HEIGHT,
            ));

        let content = column!(label, content).spacing(2);

        Some(content)
    }
}
