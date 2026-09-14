// Code derived from Iced Github repo
//
use std::fmt::Display;

use iced::{
    Element, Length, Point, Rectangle, Renderer, Size, Vector,
    advanced::{
        Layout, Shell, layout, overlay, renderer, shell,
        widget::{self, Meta, Operation, Tree, Widget},
    },
    alignment::{Alignment, Vertical},
    event::Event,
    mouse,
    time::{self, Duration, Instant},
    widget::{button, container, row, space, text},
    window,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
/// The status for a [`Toast`].
pub enum Status {
    #[default]
    Info,
    Warn,
    Success,
    Error,
}

impl Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Status::Info => "Info",
            Status::Error => "Error",
            Status::Success => "Success",
            Status::Warn => "Warning",
        }
        .fmt(f)
    }
}

#[derive(Debug, Clone, Default)]
/// A message toast
pub struct Toast {
    pub message: String,
    pub status: Status,
}

impl Toast {
    pub fn new(message: impl Into<String>, status: Status) -> Self {
        Self {
            message: message.into(),
            status,
        }
    }

    pub fn success(message: impl Into<String>) -> Self {
        Self::new(message, Status::Success)
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::new(message, Status::Error)
    }

    pub fn warn(message: impl Into<String>) -> Self {
        Self::new(message, Status::Warn)
    }

    pub fn info(message: impl Into<String>) -> Self {
        Self::new(message, Status::Info)
    }
}

#[derive(Debug, Clone, Copy)]
/// The settings for a [`Manager`]
pub struct Settings {
    pub text_size: f32,
    pub text_font: iced::Font,
    pub close_icon: char,
    pub close_size: f32,
    pub close_font: iced::Font,
}

pub fn manager<'a, Message, Theme>(
    content: impl Widget<Message, Theme, Renderer> + 'a,
    toasts: &'a [Toast],
    on_close: impl Fn(usize) -> Message + 'a,
    settings: Settings,
) -> Manager<'a, Message, Theme>
where
    Message: 'a + Clone,
    Theme: 'a + Catalog,
{
    Manager::new(content, toasts, on_close, settings)
}

/// A widget for displaying toasts on top of content
pub struct Manager<'a, Message, Theme = iced::Theme>
where
    Message: 'a,
    Theme: 'a + Catalog,
{
    content: Element<'a, Message, Theme>,
    toasts: Vec<Element<'a, Message, Theme>>,
    timeout: u64,
    on_close: Box<dyn Fn(usize) -> Message + 'a>,
}

impl<'a, Message, Theme> Manager<'a, Message, Theme>
where
    Message: 'a + Clone,
    Theme: 'a + Catalog,
{
    /// Creates a new [`Manager`].
    pub fn new(
        content: impl Widget<Message, Theme, Renderer> + 'a,
        toasts: &'a [Toast],
        on_close: impl Fn(usize) -> Message + 'a,
        settings: Settings,
    ) -> Self {
        let toasts = toasts
            .iter()
            .enumerate()
            .map(|(index, toast)| {
                let class = Theme::toast_status(toast.status);
                let side = container(space())
                    .class(class)
                    .width(5.0)
                    .height(Length::Fill);

                let content = text(toast.message.as_str())
                    .ellipsis(text::Ellipsis::End)
                    .width(Length::Fit.max(400))
                    .height(Length::Shrink.max(1.75 * settings.text_size))
                    .size(settings.text_size)
                    .font(settings.text_font);

                let class = Theme::button_text();
                let close = button(
                    text(settings.close_icon)
                        .font(settings.close_font)
                        .size(settings.close_size),
                )
                .on_press((on_close)(index))
                .class(class);

                container(
                    row!(side, content, close)
                        .width(Length::Shrink)
                        .align_y(Vertical::Center)
                        .spacing(5),
                )
                .class(Theme::container_rounded())
                .clip(true)
                .height(Length::Shrink)
                .padding([5.0, 5.0])
                ._boxed()
            })
            .collect();

        Self {
            content: content._boxed(),
            toasts,
            timeout: 3,
            on_close: Box::new(on_close),
        }
    }

    /// Sets the timeout for toasts
    pub fn timeout(mut self, seconds: u64) -> Self {
        self.timeout = seconds;
        self
    }
}

impl<Message, Theme: Catalog> Meta for Manager<'_, Message, Theme> {}

impl<'a, Message, Theme> Widget<Message, Theme, Renderer> for Manager<'a, Message, Theme>
where
    Message: 'a + Clone,
    Theme: 'a + Catalog,
{
    fn size(&self) -> Size<Length> {
        self.content.size()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        self.content.layout(&mut tree.children[0], renderer, limits);

        tree.size = tree.children[0].size;
    }

    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<State>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(State::new())
    }

    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        let instants = &mut state.instants;

        // Invalidating removed instants to None allows us to remove
        // them here so that diffing for removed / new toast instants
        // is accurate
        instants.retain(Option::is_some);

        match (instants.len(), self.toasts.len()) {
            (old, new) if old > new => {
                instants.truncate(new);
            }
            (old, new) if old < new => {
                instants.extend(std::iter::repeat_n(
                    Some(Instant::now()),
                    new.saturating_sub(old),
                ));
            }
            _ => {}
        }

        tree.diff_children(
            &mut std::iter::once(&mut self.content)
                .chain(&mut self.toasts)
                .collect::<Vec<_>>(),
        );
    }

    fn operate(
        &mut self,
        state: &mut Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds(), viewport);
        operation.traverse(&mut |operation| {
            self.content.operate(
                &mut state.children[0],
                layout,
                viewport,
                renderer,
                operation,
            );
        });
    }

    fn update(
        &mut self,
        state: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.update(
            &mut state.children[0],
            event,
            layout,
            cursor,
            renderer,
            shell,
            viewport,
        )
    }

    fn draw(
        &self,
        state: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.draw(
            &state.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        state: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .mouse_interaction(&state.children[0], layout, cursor, viewport, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'b, Message, Theme, Renderer>> {
        let state = tree.state.downcast_mut::<State>();
        let State { instants, cache } = state;

        let (content_state, toasts_state) = tree.children.split_at_mut(1);

        let content = self.content.overlay(
            &mut content_state[0],
            layout,
            renderer,
            viewport,
            translation,
            window,
        );

        let toasts = (!self.toasts.is_empty()).then(|| {
            overlay::Element::new(Box::new(Overlay::new(
                toasts_state,
                cache,
                &mut self.toasts,
                instants,
                &self.on_close,
                self.timeout,
                renderer,
                layout.bounds().position() + translation,
                window,
            )))
        });

        content.into_iter().chain(toasts).collect::<Vec<_>>()
    }
}

struct State {
    instants: Vec<Option<Instant>>,
    cache: layout::flex::Cache,
}

impl State {
    fn new() -> Self {
        Self {
            instants: Vec::<Option<Instant>>::new(),
            cache: layout::flex::Cache::default(),
        }
    }
}

struct Overlay<'a, 'b, Message, Theme, Renderer> {
    layout: Layout,
    toasts: &'b mut [Element<'a, Message, Theme, Renderer>],
    state: &'b mut [Tree],
    instants: &'b mut [Option<Instant>],
    on_close: &'b dyn Fn(usize) -> Message,
    timeout_secs: u64,
    window: Size,
}

impl<'a, 'b, Message, Theme, Renderer> Overlay<'a, 'b, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer + 'a,
{
    fn new(
        state: &'b mut [Tree],
        cache: &'b mut layout::flex::Cache,
        toasts: &'b mut [Element<'a, Message, Theme, Renderer>],
        instants: &'b mut [Option<Instant>],
        on_close: &'b dyn Fn(usize) -> Message,
        timeout_secs: u64,
        renderer: &Renderer,
        position: Point,
        window: Size,
    ) -> Self {
        let limits = layout::Limits::new(Size::ZERO, window);

        let size = layout::flex::resolve(
            layout::flex::Axis::Vertical,
            renderer,
            &limits,
            Length::Fill,
            Length::Fill,
            10.into(),
            10.0,
            Alignment::End,
            state,
            toasts,
            cache,
        );

        let layout = Layout::new(size).move_to(position);

        Self {
            layout,
            toasts,
            state,
            instants,
            on_close,
            timeout_secs,
            window,
        }
    }
}

impl<Message, Theme, Renderer> overlay::Overlay<Message, Theme, Renderer>
    for Overlay<'_, '_, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn update(
        &mut self,
        event: &Event,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
    ) {
        if let Event::Window(window::Event::RedrawRequested(now)) = &event {
            // self.instants.iter_mut().zip(self.state.iter_mut()).enumerate().for_each(f);
            self.instants
                .iter_mut()
                .zip(self.layout.iter(self.state))
                .enumerate()
                .for_each(|(index, (maybe_instant, (layout, _)))| {
                    if let Some(instant) = maybe_instant.as_mut() {
                        let remaining =
                            time::seconds(self.timeout_secs).saturating_sub(instant.elapsed());

                        if remaining == Duration::ZERO && !cursor.is_over(layout.bounds()) {
                            maybe_instant.take();
                            shell.publish((self.on_close)(index));
                        } else {
                            shell.request_redraw_at(*now + remaining);
                        }
                    }
                });
        }

        let viewport = self.layout.bounds();

        for ((child, (layout, state)), instant) in self
            .toasts
            .iter_mut()
            .zip(self.layout.iter_mut(self.state))
            .zip(self.instants.iter_mut())
        {
            let mut local_messages = shell::Bus::new();
            let mut local_shell = shell.local(&mut local_messages);

            child.update(
                state,
                event,
                layout,
                cursor,
                renderer,
                &mut local_shell,
                &viewport,
            );

            if !local_shell.is_empty() {
                instant.take();
            }

            shell.merge(local_shell, std::convert::identity);
        }
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        cursor: mouse::Cursor,
    ) {
        let viewport = self.layout.bounds();

        renderer.with_layer(Rectangle::with_size(self.window), |renderer| {
            for (child, (layout, state)) in self.toasts.iter().zip(self.layout.iter(self.state)) {
                child.draw(state, renderer, theme, style, layout, cursor, &viewport);
            }
        });
    }

    fn operate(&mut self, renderer: &Renderer, operation: &mut dyn widget::Operation) {
        let bounds = self.layout.bounds();

        operation.container(None, bounds, &bounds);

        operation.traverse(&mut |operation| {
            self.toasts
                .iter_mut()
                .zip(self.layout.iter_mut(self.state))
                .for_each(|(child, (layout, state))| {
                    child.operate(state, layout, &bounds, renderer, operation);
                });
        });
    }

    fn mouse_interaction(&self, cursor: mouse::Cursor, renderer: &Renderer) -> mouse::Interaction {
        let bounds = self.layout.bounds();
        self.toasts
            .iter()
            .zip(self.layout.iter(self.state))
            .map(|(child, (layout, state))| {
                child
                    .mouse_interaction(state, layout, cursor, &bounds, renderer)
                    .max(if cursor.is_over(layout.bounds()) {
                        mouse::Interaction::Idle
                    } else {
                        Default::default()
                    })
            })
            .max()
            .unwrap_or_default()
    }
}

pub trait Catalog: container::Catalog + button::Catalog + text::Catalog {
    fn toast_status<'a>(status: Status) -> <Self as container::Catalog>::Class<'a>;

    fn button_text<'a>() -> <Self as button::Catalog>::Class<'a>;

    fn container_rounded<'a>() -> <Self as container::Catalog>::Class<'a>;
}

impl Catalog for iced::Theme {
    fn toast_status<'a>(status: Status) -> <Self as container::Catalog>::Class<'a> {
        match status {
            Status::Info => Box::new(container::primary),
            Status::Success => Box::new(container::success),
            Status::Warn => Box::new(container::warning),
            Status::Error => Box::new(container::danger),
        }
    }

    fn container_rounded<'a>() -> <Self as container::Catalog>::Class<'a> {
        Box::new(|theme: &iced::Theme| {
            let default = container::rounded_box(theme);
            let border = default
                .border
                .rounded(5)
                .width(0.5)
                .color(default.text_color.unwrap_or_default());

            container::Style { border, ..default }
        })
    }

    fn button_text<'a>() -> <Self as button::Catalog>::Class<'a> {
        Box::new(button::text)
    }
}
