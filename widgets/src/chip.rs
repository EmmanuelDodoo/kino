// Code mostly produced by Claude Opus 5.5
use iced::{
    Background, Color, Event, Length, Padding, Pixels, Rectangle, Shadow, Size, Vector,
    advanced::{
        self, Shell, layout, overlay, renderer,
        widget::{Meta, Operation, Widget, tree},
    },
    animation::{Animation, Easing},
    border::Border,
    mouse,
    time::{Duration, Instant},
    window,
};

pub fn chip<'a, C, T, Theme: Catalog>(content: C, trailing: T) -> Chip<'a, C, T, Theme> {
    Chip::new(content, trailing)
}

pub struct Chip<'a, C, T, Theme>
where
    Theme: Catalog,
{
    content: C,
    trailing: T,
    expanded: Option<bool>,
    padding: Padding,
    spacing: f32,
    width: Length,
    height: Length,
    duration: Duration,
    easing: Easing,
    class: Theme::Class<'a>,
    status: Option<Status>,
}

impl<'a, C, T, Theme> Chip<'a, C, T, Theme>
where
    Theme: Catalog,
{
    pub fn new(content: C, trailing: T) -> Self {
        Self {
            content,
            trailing,
            expanded: None,
            spacing: 0.0,
            width: Length::Shrink,
            height: Length::Shrink,
            padding: Padding::ZERO,
            duration: Duration::from_millis(200),
            easing: Easing::EaseOutCubic,
            class: Theme::default(),
            status: None,
        }
    }

    /// Forces the trailing widget shown (`true`) or hidden (`false`)
    /// regardless of hover. Changes still animate.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Sets the [`Padding`] around the children.
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// Sets the gap between the content and the trailing widget once revealed.
    pub fn spacing(mut self, spacing: impl Into<Pixels>) -> Self {
        self.spacing = spacing.into().0;
        self
    }

    /// Sets how long the reveal and hide transitions take.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the easing of the reveal and hide transitions.
    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Sets the style of the [`Chip`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the [`Chip`].
    #[must_use]
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

struct State {
    animation: Animation<bool>,
    /// How far the trailing widget is revealed, in `0.0..=1.0`
    progress: f32,
}

impl State {
    /// While mostly hidden, the trailing widget overlaps the content (it is
    /// pinned to the right edge and clipped), so it gets no cursor.
    fn trailing_cursor(&self, cursor: mouse::Cursor) -> mouse::Cursor {
        if self.progress > 0.5 {
            cursor
        } else {
            mouse::Cursor::Unavailable
        }
    }
}

impl<C, T, Theme> Meta for Chip<'_, C, T, Theme> where Theme: Catalog {}

impl<'a, Message, C, T, Theme, Renderer> Widget<Message, Theme, Renderer> for Chip<'a, C, T, Theme>
where
    C: Widget<Message, Theme, Renderer>,
    T: Widget<Message, Theme, Renderer>,
    Theme: Catalog,
    Renderer: advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        let open = self.expanded.unwrap_or(false);

        tree::State::new(State {
            animation: Animation::new(open)
                .duration(self.duration)
                .easing(self.easing),
            progress: if open { 1.0 } else { 0.0 },
        })
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        if tree.children.len() != 2 {
            tree.children = vec![
                tree::Tree::new(&self.content),
                tree::Tree::new(&self.trailing),
            ];
        }

        tree.children[0].diff(&mut self.content);
        tree.children[1].diff(&mut self.trailing);
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: self.height,
        }
    }

    fn layout(&mut self, tree: &mut tree::Tree, renderer: &Renderer, limits: &layout::Limits) {
        let inner = limits.shrink(self.padding).loose();

        self.content.layout(&mut tree.children[0], renderer, &inner);
        self.trailing
            .layout(&mut tree.children[1], renderer, &inner);

        let content = tree.children[0].size;
        let trailing = tree.children[1].size;

        let height = content.height.max(trailing.height);

        let progress = tree.state.downcast_ref::<State>().progress;
        let extra = (self.spacing + trailing.width) * progress;

        let size = limits.resolve(
            self.width,
            self.height,
            Size::new(
                self.padding.left + content.width + extra + self.padding.right,
                self.padding.top + height + self.padding.bottom,
            ),
        );

        tree.size = size;

        // The content never moves. The trailing widget is pinned to the right
        // edge, so it slides in from the right as the chip grows.
        tree.children[0].translation = Vector::new(
            self.padding.left,
            self.padding.top + (height - content.height) / 2.0,
        );
        tree.children[1].translation = Vector::new(
            size.width - self.padding.right - trailing.width,
            self.padding.top + (height - trailing.height) / 2.0,
        );
    }

    fn draw(
        &self,
        tree: &tree::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: layout::Layout,
        cursor: advanced::mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();

        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };

        let state = tree.state.downcast_ref::<State>();
        let chip = theme.style(&self.class, self.status.unwrap_or(Status::Active));

        if chip.background.is_some() || chip.border.width > 0.0 || chip.shadow.color.a > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: chip.border,
                    shadow: chip.shadow,
                    ..renderer::Quad::default()
                },
                chip.background
                    .unwrap_or(Background::Color(Color::TRANSPARENT)),
            );
        }

        let style = &renderer::Style {
            text_color: chip.text_color.unwrap_or(style.text_color),
        };

        let mut children = layout.iter(&tree.children);
        let (content_layout, content_tree) = children.next().unwrap();
        let (trailing_layout, trailing_tree) = children.next().unwrap();

        // Clip inside the border so the trailing widget is cut off cleanly
        // while the chip grows.
        let inner = clip.shrink(chip.border.width);

        renderer.with_layer(inner, |renderer| {
            self.content.draw(
                content_tree,
                renderer,
                theme,
                style,
                content_layout,
                cursor,
                &inner,
            );

            if state.progress > 0.5 {
                self.trailing.draw(
                    trailing_tree,
                    renderer,
                    theme,
                    style,
                    trailing_layout,
                    state.trailing_cursor(cursor),
                    &inner,
                );
            }
        });
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &Event,
        layout: layout::Layout,
        cursor: advanced::mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let trailing_cursor = tree.state.downcast_ref::<State>().trailing_cursor(cursor);

        {
            let mut children = layout.iter_mut(&mut tree.children);
            let (content_layout, content_tree) = children.next().unwrap();
            let (trailing_layout, trailing_tree) = children.next().unwrap();

            self.trailing.update(
                trailing_tree,
                event,
                trailing_layout,
                trailing_cursor,
                renderer,
                shell,
                viewport,
            );

            if !shell.is_event_captured() {
                self.content.update(
                    content_tree,
                    event,
                    content_layout,
                    cursor,
                    renderer,
                    shell,
                    viewport,
                );
            }
        }

        let state = tree.state.downcast_mut::<State>();
        let hovered = cursor.is_over(bounds);
        let open = self.expanded.unwrap_or(hovered);

        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };

        if state.animation.value() != open {
            state.animation.go_mut(open, now);
            shell.request_redraw();
        }

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let progress = state.animation.interpolate(0.0, 1.0, *now);

            if progress != state.progress {
                state.progress = progress;
                shell.invalidate_layout();
            }

            if state.animation.is_animating(*now) {
                shell.request_redraw();
            }
        }

        let current_status = if hovered {
            Status::Hovered
        } else {
            Status::Active
        };

        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            self.status = Some(current_status);
        } else if self.status.is_some_and(|status| status != current_status) {
            shell.request_redraw();
        }
    }

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: layout::Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds(), viewport);
        operation.traverse(&mut |operation| {
            let mut children = layout.iter_mut(&mut tree.children);
            let (content_layout, content_tree) = children.next().unwrap();
            let (trailing_layout, trailing_tree) = children.next().unwrap();

            self.content
                .operate(content_tree, content_layout, viewport, renderer, operation);
            self.trailing.operate(
                trailing_tree,
                trailing_layout,
                viewport,
                renderer,
                operation,
            );
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut tree::Tree,
        layout: layout::Layout,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<overlay::Element<'b, Message, Theme, Renderer>> {
        let mut children = layout.iter_mut(&mut tree.children);
        let (content_layout, content_tree) = children.next().unwrap();
        let (trailing_layout, trailing_tree) = children.next().unwrap();

        let mut overlays = self.content.overlay(
            content_tree,
            content_layout,
            renderer,
            viewport,
            translation,
            window,
        );

        overlays.extend(self.trailing.overlay(
            trailing_tree,
            trailing_layout,
            renderer,
            viewport,
            translation,
            window,
        ));

        overlays
    }

    fn mouse_interaction(
        &self,
        tree: &tree::Tree,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();

        let mut children = layout.iter(&tree.children);
        let (content_layout, content_tree) = children.next().unwrap();
        let (trailing_layout, trailing_tree) = children.next().unwrap();

        let trailing = self.trailing.mouse_interaction(
            trailing_tree,
            trailing_layout,
            state.trailing_cursor(cursor),
            viewport,
            renderer,
        );

        if trailing != mouse::Interaction::default() {
            return trailing;
        }

        self.content
            .mouse_interaction(content_tree, content_layout, cursor, viewport, renderer)
    }
}

/// The possible status of a [`Chip`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Status {
    /// Resting
    Active,
    /// The cursor is over the chipot the icon
    Hovered,
}

/// The appearance of a [`Chip`].
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Style {
    pub background: Option<Background>,
    pub border: Border,
    pub shadow: Shadow,
    pub text_color: Option<Color>,
}

/// The theme catalog of a [`Chip`].
pub trait Catalog {
    /// The item class of the [`Catalog`].
    type Class<'a>;

    /// The default class produced by the [`Catalog`].
    fn default<'a>() -> Self::Class<'a>;

    /// The [`Style`] of a class with the given status
    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style;
}

/// A styling function for a [`Chip`].
pub type StyleFn<'a, Theme> = Box<dyn Fn(&Theme, Status) -> Style + 'a>;

impl Catalog for iced::Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &Self::Class<'_>, status: Status) -> Style {
        class(self, status)
    }
}

/// The default style of a [`Chip`]
pub fn default(theme: &iced::Theme, status: Status) -> Style {
    let palette = theme.palette();

    let border = Border {
        color: match status {
            Status::Active => palette.background.strong.color,
            Status::Hovered => palette.primary.base.color,
        },
        width: 1.5,
        radius: 8.0.into(),
    };

    Style {
        background: Some(palette.background.weak.color.into()),
        border,
        shadow: Shadow::default(),
        text_color: None,
    }
}
