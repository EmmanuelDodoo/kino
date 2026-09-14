//! A hybrid modal and drawer widget with animated translations

use iced::{
    Element, Event, Length, Rectangle, Size, Transformation, Vector,
    advanced::{
        self, Shell,
        layout::Layout,
        mouse,
        renderer::Quad,
        widget::{self, Meta, Widget, tree},
    },
    animation::{Animation, Easing},
    time::{Duration, Instant},
    window,
};

pub fn modal<'a, Message, Theme: Catalog, Renderer>(
    base: impl Widget<Message, Theme, Renderer> + 'a,
    content: impl Widget<Message, Theme, Renderer> + 'a,
) -> Modal<'a, Message, Theme, Renderer> {
    Modal::new(base, content)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
/// The final position of a [`Modal`].
pub enum Position {
    #[default]
    /// Modal transitions from the left
    Left,
    /// Modal transitions from the right
    Right,
    /// Modal transitions from the top
    Top,
    /// Modal transitions from the bottom
    Bottom,
    /// Modal scales up from the center
    Center,
}

impl Position {
    pub const ALL: &[Self] = &[
        Self::Top,
        Self::Right,
        Self::Bottom,
        Self::Left,
        Self::Center,
    ];

    fn node_translation(&self, parent: Size, content: Size) -> Vector {
        let diff = (parent - content).max(Size::ZERO);
        let x_diff = diff.width;
        let y_diff = diff.height;

        match self {
            Self::Left => {
                let y = 0.5 * y_diff;
                Vector::new(0.0, y)
            }
            Self::Right => {
                let y = 0.5 * y_diff;

                Vector::new(x_diff, y)
            }
            Self::Top => {
                let x = x_diff * 0.5;
                Vector::new(x, 0.0)
            }
            Self::Bottom => {
                let x = x_diff * 0.5;
                Vector::new(x, y_diff)
            }
            Self::Center => {
                let x = x_diff * 0.5;
                let y = y_diff * 0.5;

                Vector::new(x, y)
            }
        }
    }
}

pub struct Modal<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer>
where
    Theme: Catalog,
{
    content: Element<'a, Message, Theme, Renderer>,
    base: Element<'a, Message, Theme, Renderer>,
    width: Length,
    height: Length,
    position: Position,
    duration: Duration,
    easing: Easing,
    toggle: bool,
    on_blur: Option<Message>,
    on_complete: Option<Box<dyn Fn(bool) -> Message + 'a>>,
    passthrough: bool,
    class: Theme::Class<'a>,
}

impl<'a, Message, Theme, Renderer> Modal<'a, Message, Theme, Renderer>
where
    Theme: Catalog,
{
    /// Creates a new modal with the given `base` element and modal content
    pub fn new(
        base: impl Widget<Message, Theme, Renderer> + 'a,
        content: impl Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        Self {
            content: content._boxed(),
            base: base._boxed(),
            width: Length::Fill,
            height: Length::Fill,
            position: Position::default(),
            duration: Duration::from_millis(150),
            easing: Easing::EaseInOut,
            toggle: true,
            on_blur: None,
            on_complete: None,
            passthrough: false,
            class: Theme::default(),
        }
    }

    /// Sets the width of the modal
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the modal
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the [`Position`] of the modal
    pub fn position(mut self, position: Position) -> Self {
        self.position = position;
        self
    }

    /// Sets the duration of the modal animation
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the [`Easing`] of the modal animation
    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Toggles the modal
    pub fn toggle(mut self, toggle: bool) -> Self {
        self.toggle = toggle;
        self
    }

    /// If true, events are passed through the modal to the base element
    /// when the modal is open
    pub fn passthrough(mut self, passthrough: bool) -> Self {
        self.passthrough = passthrough;
        self
    }

    /// Sets the postion to [`Position::Left`]
    pub fn left(self) -> Self {
        self.position(Position::Left)
    }

    /// Sets the postion to [`Position::Right`]
    pub fn right(self) -> Self {
        self.position(Position::Right)
    }

    /// Sets the postion to [`Position::Top`]
    pub fn top(self) -> Self {
        self.position(Position::Top)
    }

    /// Sets the postion to [`Position::Bottom`]
    pub fn bottom(self) -> Self {
        self.position(Position::Bottom)
    }

    /// Sets the postion to [`Position::Center`]
    pub fn center(self) -> Self {
        self.position(Position::Center)
    }

    /// Sets the message produced when the blur is clicked while the modal is
    /// open
    pub fn on_blur(self, message: Message) -> Self {
        self.on_blur_maybe(Some(message))
    }

    /// Sets the message produced when the blur is clicked while the modal is
    /// open
    pub fn on_blur_maybe(mut self, message: Option<Message>) -> Self {
        self.on_blur = message;
        self
    }

    /// Sets the message produced once the animation is finished.
    pub fn on_complete(mut self, on_complete: impl Fn(bool) -> Message + 'a) -> Self {
        self.on_complete = Some(Box::new(on_complete));
        self
    }

    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

struct State {
    animation: Option<Animation<bool>>,
    now: Instant,
    done: bool,
}

impl State {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            animation: None,
            now,
            done: true,
        }
    }

    fn go_mut(&mut self, new_state: bool, duration: Duration, easing: Easing, now: Instant) {
        self.now = now;
        self.done = self.animation_value() != new_state;
        match self.animation.as_mut() {
            Some(animation) => animation.go_mut(new_state, self.now),
            None => {
                self.animation = Some(
                    Animation::new(!new_state)
                        .duration(duration)
                        .easing(easing)
                        .go(new_state, self.now),
                );
            }
        }
    }

    fn is_animating(&self, now: Instant) -> bool {
        self.animation
            .as_ref()
            .map(|animation| animation.is_animating(now))
            .unwrap_or_default()
    }

    fn translation(&self, position: Position, content: Rectangle) -> Vector {
        let Some(animation) = &self.animation else {
            return Vector::ZERO;
        };

        match position {
            Position::Left => {
                let interpolation = animation.interpolate(-1.1, 0.1, self.now);
                let interpolation = interpolation.clamp(-1.0, 0.0);
                let diff = content.width * interpolation;

                Vector::new(diff, 0.0)
            }
            Position::Right => {
                let interpolation = animation.interpolate(1.1, -0.1, self.now);
                let interpolation = interpolation.clamp(0.0, 1.0);
                let diff = content.width * interpolation;

                Vector::new(diff, 0.0)
            }
            Position::Top => {
                let interpolation = animation.interpolate(-1.1, 0.1, self.now);
                let interpolation = interpolation.clamp(-1.0, 0.0);
                let diff = content.height * interpolation;

                Vector::new(0.0, diff)
            }
            Position::Bottom => {
                let interpolation = animation.interpolate(1.1, -0.1, self.now);
                let interpolation = interpolation.clamp(0.0, 1.0);
                let diff = content.height * interpolation;

                Vector::new(0.0, diff)
            }
            Position::Center => {
                let interpolation = animation.interpolate(1.1, -0.1, self.now);
                let interpolation = interpolation.clamp(0.0, 1.0);
                let position = content.position();

                let x_diff = position.x + (content.width * 0.5);
                let y_diff = position.y + (content.height * 0.5);

                let x = x_diff * interpolation;
                let y = y_diff * interpolation;

                Vector::new(x, y)
            }
        }
    }

    fn scale(&self, position: Position) -> f32 {
        let Some(animation) = &self.animation else {
            return 1.0;
        };

        match position {
            Position::Center => {
                let interpolation = animation.interpolate(-0.1, 1.1, self.now);

                interpolation.clamp(0.0, 1.0)
            }
            _ => 1.0,
        }
    }

    fn alpha(&self) -> f32 {
        self.animation
            .as_ref()
            .map(|animation| animation.interpolate(0.0, 1.0, self.now))
            .unwrap_or(1.0)
    }

    fn animation_value(&self) -> bool {
        self.animation
            .as_ref()
            .map(|anim| anim.value())
            .unwrap_or_default()
    }
}

impl<Message, Theme, Renderer> Meta for Modal<'_, Message, Theme, Renderer> where Theme: Catalog {}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Modal<'a, Message, Theme, Renderer>
where
    Message: Clone,
    Renderer: advanced::Renderer,
    Theme: Catalog,
{
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new())
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        let state = tree.state.downcast_mut::<State>();

        if self.toggle != state.animation_value() {
            state.go_mut(self.toggle, self.duration, self.easing, Instant::now());
        }

        tree.diff_children(&mut [&mut self.base, &mut self.content]);
    }

    fn layout(
        &mut self,
        tree: &mut tree::Tree,
        renderer: &Renderer,
        limits: &advanced::layout::Limits,
    ) {
        let limits = limits.width(self.width).height(self.height);

        self.base.layout(&mut tree.children[0], renderer, &limits);

        self.content
            .layout(&mut tree.children[1], renderer, &limits);

        let content_size = tree.children[1].size;

        let size = limits.resolve(self.width, self.height, Size::INFINITE);

        tree.children[1].translation = self.position.node_translation(size, content_size);

        tree.size = size;
    }

    fn draw(
        &self,
        tree: &tree::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &advanced::renderer::Style,
        layout: advanced::Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();

        let Some(viewport) = bounds.intersection(viewport) else {
            return;
        };

        let mut children = layout.iter(&tree.children);

        let base = children.next().expect("Missing base layout");

        self.base
            .draw(base.1, renderer, theme, style, base.0, cursor, &viewport);

        if !state.done || state.animation_value() {
            let alpha = state.alpha();
            let modal_style = theme.style(&self.class);
            let blur_background = modal_style.blur.scale_alpha(alpha);

            renderer.fill_quad(
                Quad {
                    bounds,
                    ..Default::default()
                },
                blur_background,
            );

            let content = children.next().expect("Missing content layout");

            let translation = state.translation(self.position, content.0.bounds());

            let translation = Transformation::translate(translation.x, translation.y);
            let scale = Transformation::scale(state.scale(self.position));

            let transformation = translation * scale;

            renderer.with_layer(viewport, |renderer| {
                renderer.with_transformation(transformation, |renderer| {
                    self.content.draw(
                        content.1, renderer, theme, style, content.0, cursor, &viewport,
                    );
                });
            });
        }
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &iced::Event,
        layout: Layout,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let mut children = layout.iter_mut(&mut tree.children);

        let base = children.next().expect("Missing base layout");
        let content = children.next().expect("Missing content layout");

        if state.animation_value() {
            self.content.update(
                content.1, event, content.0, cursor, renderer, shell, viewport,
            );

            let captured = shell.is_event_captured();
            let interactive_event = !matches!(event, iced::Event::Window(_) | iced::Event::Waken);
            let passthrough = !(interactive_event && cursor.is_over(content.0.bounds()));

            if !captured && self.passthrough && passthrough {
                self.base
                    .update(base.1, event, base.0, cursor, renderer, shell, viewport);
            }
        } else {
            self.base
                .update(base.1, event, base.0, cursor, renderer, shell, viewport);
        }

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if state.animation_value() && !shell.is_event_captured() =>
            {
                let Some(message) = self.on_blur.clone() else {
                    return;
                };

                if cursor.is_over(layout.bounds()) && !cursor.is_over(content.0.bounds()) {
                    shell.publish(message);
                    shell.capture_event();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if state.is_animating(*now) {
                    state.done = false;
                    state.now = *now;
                    shell.request_redraw();
                } else if !state.done {
                    state.done = true;

                    if let Some(on_complete) = self.on_complete.as_ref() {
                        shell.publish(on_complete(state.animation_value()));
                    }
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &tree::Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        let mut children = layout.iter(&tree.children);
        let base = children.next().expect("Missing base layout");
        let content = children.next().expect("Missing content layout");

        if cursor.is_over(content.0.bounds()) && state.animation_value() {
            self.content
                .mouse_interaction(content.1, content.0, cursor, viewport, renderer)
        } else if !state.animation_value() || self.passthrough {
            self.base
                .mouse_interaction(base.1, base.0, cursor, viewport, renderer)
        } else {
            mouse::Interaction::Idle
        }
    }

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: Layout,
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let mut children = layout.iter_mut(&mut tree.children);
        let base = children.next().expect("Missing base layout");
        let content = children.next().expect("Missing content layout");

        self.base
            .operate(base.1, base.0, viewport, renderer, operation);

        if state.animation_value() {
            self.content
                .operate(content.1, content.0, viewport, renderer, operation);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut tree::Tree,
        layout: Layout,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
        window: Size,
    ) -> Vec<advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        let state = tree.state.downcast_ref::<State>();
        let mut children = layout.iter_mut(&mut tree.children);

        if state.animation_value() {
            if self.passthrough || !state.done {
                [&mut self.base, &mut self.content]
                    .into_iter()
                    .zip(children)
                    .flat_map(|(element, (layout, tree))| {
                        element.overlay(tree, layout, renderer, viewport, translation, window)
                    })
                    .collect()
            } else {
                let _ = children.next();
                let content = children.next().expect("Missing content layout");

                self.content.overlay(
                    content.1,
                    content.0,
                    renderer,
                    viewport,
                    translation,
                    window,
                )
            }
        } else if self.passthrough {
            let base = children.next().expect("Missing base layout");

            self.base
                .overlay(base.1, base.0, renderer, viewport, translation, window)
        } else {
            Vec::default()
        }
    }
}

#[derive(Debug, Clone, Copy)]
/// The Style for a modal
pub struct Style {
    /// The blur Background
    pub blur: iced::Background,
}

pub trait Catalog {
    type Class<'a>;

    fn default<'a>() -> Self::Class<'a>;

    fn style(&self, class: &Self::Class<'_>) -> Style;
}

pub type StyleFn<'a, Theme> = Box<dyn Fn(&Theme) -> Style + 'a>;

pub fn default(theme: &iced::Theme) -> Style {
    let color = theme.palette().background.weaker.text.scale_alpha(0.15);

    Style { blur: color.into() }
}

impl Catalog for iced::Theme {
    type Class<'a> = StyleFn<'a, Self>;

    fn default<'a>() -> Self::Class<'a> {
        Box::new(default)
    }

    fn style(&self, class: &Self::Class<'_>) -> Style {
        class(self)
    }
}
