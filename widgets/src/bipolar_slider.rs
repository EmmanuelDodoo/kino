pub use iced::widget::slider::{Catalog, Handle, HandleShape, Rail, Status, Style, StyleFn};
use iced::{
    Color, Event, Length, Pixels, Point, Rectangle, Size,
    advanced::{
        self, Shell, layout, renderer,
        widget::{Meta, Widget, tree},
    },
    border,
    keyboard::{self, Key, key},
    mouse, touch, window,
};

use std::ops::RangeInclusive;

/// Creates a new [`BipolarSlider`].
pub fn bipolar_slider<'a, T, Message, Theme>(
    range: RangeInclusive<T>,
    value: T,
    on_change: impl Fn(T) -> Message + 'a,
) -> BipolarSlider<'a, T, Message, Theme>
where
    T: Copy + PartialOrd,
    Message: Clone,
    Theme: Catalog,
{
    BipolarSlider::new(range, value, on_change)
}

/// An horizontal bar and a handle that selects a single value from a range,
/// filling the rail from an origin point to the handle
pub struct BipolarSlider<'a, T, Message, Theme = iced::Theme>
where
    Theme: Catalog,
{
    range: RangeInclusive<T>,
    step: f64,
    shift_step: Option<f64>,
    value: T,
    default: Option<T>,
    origin: Option<T>,
    origin_marker: bool,
    snap_distance: Option<f32>,
    on_change: Box<dyn Fn(T) -> Message + 'a>,
    on_release: Option<Message>,
    width: Length,
    height: f32,
    class: Theme::Class<'a>,
    status: Option<Status>,
}

impl<'a, T, Message, Theme> BipolarSlider<'a, T, Message, Theme>
where
    T: Copy + PartialOrd,
    Message: Clone,
    Theme: Catalog,
{
    /// The default height of a [`BipolarSlider`].
    pub const DEFAULT_HEIGHT: f32 = 16.0;

    /// Creates a new [`BipolarSlider`].
    pub fn new<F>(range: RangeInclusive<T>, value: T, on_change: F) -> Self
    where
        F: 'a + Fn(T) -> Message,
    {
        let value = clamp(value, &range);

        Self {
            value,
            default: None,
            origin: None,
            origin_marker: true,
            snap_distance: None,
            range,
            step: 1.0,
            shift_step: None,
            on_change: Box::new(on_change),
            on_release: None,
            width: Length::Fill,
            height: Self::DEFAULT_HEIGHT,
            class: Theme::default(),
            status: None,
        }
    }

    /// Sets the origin the fill grows from.
    ///
    /// Defaults to the middle of the range
    pub fn origin(mut self, origin: impl Into<T>) -> Self {
        self.origin = Some(clamp(origin.into(), &self.range));
        self
    }

    /// Shows the small tick drawn on the rail at the origin.
    pub fn origin_marker(mut self, show: bool) -> Self {
        self.origin_marker = show;
        self
    }

    /// Makes the handle stick to the origin while dragging when the cursor is
    /// within `distance` logical pixels of it. Off by default
    pub fn snap_to_origin(mut self, distance: impl Into<Pixels>) -> Self {
        self.snap_distance = Some(distance.into().0);
        self
    }

    /// Sets the optional default value for the [`BipolarSlider`].
    ///
    /// If set, the [`BipolarSlider`] will reset to this value when ctrl-clicked or command-clicked.
    pub fn default(mut self, default: impl Into<T>) -> Self {
        self.default = Some(default.into());
        self
    }

    /// Sets the release message of the [`BipolarSlider`].
    /// This is called when the mouse is released from the slider.
    pub fn on_release(mut self, on_release: Message) -> Self {
        self.on_release = Some(on_release);
        self
    }

    /// Sets the width of the [`BipolarSlider`].
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the [`BipolarSlider`].
    pub fn height(mut self, height: impl Into<Pixels>) -> Self {
        self.height = height.into().0;
        self
    }

    /// Sets the step size of the [`BipolarSlider`].
    pub fn step(mut self, step: impl num_traits::AsPrimitive<f64>) -> Self {
        self.step = step.as_();
        self
    }

    /// Sets the optional "shift" step for the [`BipolarSlider`].
    ///
    /// If set, this value is used as the step while the shift key is pressed.
    pub fn shift_step(mut self, shift_step: impl num_traits::AsPrimitive<f64>) -> Self {
        self.shift_step = Some(shift_step.as_());
        self
    }

    /// Sets the style of the [`BipolarSlider`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the style class of the [`BipolarSlider`].
    #[must_use]
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

impl<T, Message, Theme> BipolarSlider<'_, T, Message, Theme>
where
    T: Copy + num_traits::AsPrimitive<f64>,
    Theme: Catalog,
{
    fn origin_f64(&self) -> f64 {
        let start = (*self.range.start()).as_();
        let end = (*self.range.end()).as_();

        match self.origin {
            Some(origin) => origin.as_(),
            None => {
                let middle = start + (end - start) / 2.0;

                if self.step > 0.0 {
                    let steps = ((middle - start) / self.step).round();
                    (start + steps * self.step).clamp(start.min(end), end.max(start))
                } else {
                    middle
                }
            }
        }
    }
}

impl<T, Message, Theme> Meta for BipolarSlider<'_, T, Message, Theme> where Theme: Catalog {}

impl<T, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for BipolarSlider<'_, T, Message, Theme>
where
    T: Copy + num_traits::AsPrimitive<f64> + num_traits::FromPrimitive,
    Message: Clone,
    Theme: Catalog,
    Renderer: advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: Length::Fit,
        }
    }

    fn layout(&mut self, tree: &mut tree::Tree, _renderer: &Renderer, limits: &layout::Limits) {
        tree.size = layout::atomic(limits, self.width, self.height);
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &Event,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let origin = self.origin_f64();

        let mut update = || {
            let current_value = self.value;

            let current_step = || {
                if state.keyboard_modifiers.shift() {
                    self.shift_step.unwrap_or(self.step)
                } else {
                    self.step
                }
            };

            let locate = |cursor_position: Point| -> Option<T> {
                let bounds = layout.bounds();
                let start = (*self.range.start()).as_();
                let end = (*self.range.end()).as_();

                if let Some(snap) = self.snap_distance
                    && end > start
                {
                    let origin_x =
                        bounds.x + bounds.width * ((origin - start) / (end - start)) as f32;

                    if (cursor_position.x - origin_x).abs() <= snap {
                        return T::from_f64(origin);
                    }
                }

                if cursor_position.x <= bounds.x {
                    Some(*self.range.start())
                } else if cursor_position.x >= bounds.x + bounds.width {
                    Some(*self.range.end())
                } else {
                    let step = current_step();
                    let percent = f64::from(cursor_position.x - bounds.x) / f64::from(bounds.width);

                    let steps = (percent * (end - start) / step).round();
                    let value = steps * step + start;

                    T::from_f64(value.min(end))
                }
            };

            let increment = |value: T| -> Option<T> {
                let step = current_step();
                let start = (*self.range.start()).as_();
                let steps = ((value.as_() - start) / step).round();
                let new_value = start + step * (steps + 1.0);

                if new_value > (*self.range.end()).as_() {
                    return Some(*self.range.end());
                }

                T::from_f64(new_value)
            };

            let decrement = |value: T| -> Option<T> {
                let step = current_step();
                let start = (*self.range.start()).as_();
                let steps = ((value.as_() - start) / step).round();
                let new_value = start + step * (steps - 1.0);

                if new_value < (*self.range.start()).as_() {
                    return Some(*self.range.start());
                }

                T::from_f64(new_value)
            };

            let change = |new_value: T| {
                if (self.value.as_() - new_value.as_()).abs() > f64::EPSILON {
                    shell.publish((self.on_change)(new_value));

                    self.value = new_value;
                }
            };

            match &event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                | Event::Touch(touch::Event::FingerPressed { .. }) => {
                    if let Some(cursor_position) = cursor.position_over(layout.bounds()) {
                        if state.keyboard_modifiers.command() {
                            let _ = self.default.or_else(|| T::from_f64(origin)).map(change);
                            state.is_dragging = false;
                        } else {
                            let _ = locate(cursor_position).map(change);
                            state.is_dragging = true;
                        }

                        shell.capture_event();
                    }
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                | Event::Touch(touch::Event::FingerLifted { .. })
                | Event::Touch(touch::Event::FingerLost { .. })
                    if state.is_dragging =>
                {
                    if let Some(on_release) = self.on_release.clone() {
                        shell.publish(on_release);
                    }
                    state.is_dragging = false;
                }
                Event::Mouse(mouse::Event::CursorMoved { .. })
                | Event::Touch(touch::Event::FingerMoved { .. })
                    if state.is_dragging =>
                {
                    let _ = cursor.observe().position().and_then(locate).map(change);

                    shell.capture_event();
                }
                Event::Mouse(mouse::Event::WheelScrolled { delta })
                    if state.keyboard_modifiers.control() && cursor.is_over(layout.bounds()) =>
                {
                    let delta = match delta {
                        mouse::ScrollDelta::Lines { x: _, y } => y,
                        mouse::ScrollDelta::Pixels { x: _, y } => y,
                    };

                    if *delta < 0.0 {
                        let _ = decrement(current_value).map(change);
                    } else {
                        let _ = increment(current_value).map(change);
                    }

                    shell.capture_event();
                }
                Event::Keyboard(keyboard::Event::KeyPressed { key, .. })
                    if cursor.is_over(layout.bounds()) =>
                {
                    match key {
                        Key::Named(key::Named::ArrowUp) => {
                            let _ = increment(current_value).map(change);
                            shell.capture_event();
                        }
                        Key::Named(key::Named::ArrowDown) => {
                            let _ = decrement(current_value).map(change);
                            shell.capture_event();
                        }
                        _ => (),
                    }
                }
                Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                    state.keyboard_modifiers = *modifiers;
                }
                _ => {}
            }
        };

        update();

        let current_status = if state.is_dragging {
            Status::Dragged
        } else if cursor.is_over(layout.bounds()) {
            Status::Hovered
        } else {
            Status::Active
        };

        if let Event::Window(window::Event::RedrawRequested(_now)) = event {
            self.status = Some(current_status);
        } else if self.status.is_some_and(|status| status != current_status) {
            shell.request_redraw();
        }
    }

    fn draw(
        &self,
        _tree: &tree::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: layout::Layout,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();

        let style = theme.style(&self.class, self.status.unwrap_or(Status::Active));

        let (handle_width, handle_height, handle_border_radius) = match style.handle.shape {
            HandleShape::Circle { radius } => (radius * 2.0, radius * 2.0, radius.into()),
            HandleShape::Rectangle {
                width,
                border_radius,
            } => (f32::from(width), bounds.height, border_radius),
        };

        let (range_start, range_end) = {
            let (start, end) = self.range.clone().into_inner();

            (start.as_() as f32, end.as_() as f32)
        };

        let offset_of = |value: f32| {
            if range_start >= range_end {
                0.0
            } else {
                (bounds.width - handle_width) * (value - range_start) / (range_end - range_start)
            }
        };

        let handle_offset = offset_of(self.value.as_() as f32);
        let origin_offset = offset_of(self.origin_f64() as f32);

        let handle_center = bounds.x + handle_offset + handle_width / 2.0;
        let origin_center = bounds.x + origin_offset + handle_width / 2.0;

        let rail_y = bounds.y + bounds.height / 2.0;

        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: bounds.x,
                    y: rail_y - style.rail.width / 2.0,
                    width: bounds.width,
                    height: style.rail.width,
                },
                border: style.rail.border,
                ..renderer::Quad::default()
            },
            style.rail.backgrounds.1,
        );

        if self.origin_marker {
            let tick_width = 2.0f32.min(style.rail.width.max(1.0));
            let tick_height = (style.rail.width * 2.5).min(bounds.height);

            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: origin_center - tick_width / 2.0,
                        y: rail_y - tick_height / 2.0,
                        width: tick_width,
                        height: tick_height,
                    },
                    border: border::rounded(tick_width / 2.0),
                    ..renderer::Quad::default()
                },
                style.rail.backgrounds.0,
            );
        }

        let fill_start = origin_center.min(handle_center);
        let fill_width = (origin_center - handle_center).abs();

        if fill_width > 0.0 {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: fill_start,
                        y: rail_y - style.rail.width / 2.0,
                        width: fill_width,
                        height: style.rail.width,
                    },
                    border: style.rail.border,
                    ..renderer::Quad::default()
                },
                style.rail.backgrounds.0,
            );
        }

        renderer.fill_quad(
            renderer::Quad {
                bounds: Rectangle {
                    x: bounds.x + handle_offset,
                    y: rail_y - handle_height / 2.0,
                    width: handle_width,
                    height: handle_height,
                },
                border: border::Border {
                    radius: handle_border_radius,
                    width: style.handle.border_width,
                    color: style.handle.border_color,
                },
                ..renderer::Quad::default()
            },
            style.handle.background,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &tree::Tree,
        layout: layout::Layout,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();

        if state.is_dragging {
            // FIXME: Fall back to `Pointer` on Windows
            // See https://github.com/rust-windowing/winit/issues/1043
            if cfg!(target_os = "windows") {
                mouse::Interaction::Pointer
            } else {
                mouse::Interaction::Grabbing
            }
        } else if cursor.is_over(layout.bounds()) {
            if cfg!(target_os = "windows") {
                mouse::Interaction::Pointer
            } else {
                mouse::Interaction::Grab
            }
        } else {
            mouse::Interaction::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct State {
    is_dragging: bool,
    keyboard_modifiers: keyboard::Modifiers,
}

/// The default style of a [`BipolarSlider`].
pub fn default(theme: &iced::Theme, status: Status) -> Style {
    let palette = theme.palette();

    let color = match status {
        Status::Active => palette.primary.base.color,
        Status::Hovered => palette.primary.strong.color,
        Status::Dragged => palette.primary.weak.color,
    };

    Style {
        rail: Rail {
            backgrounds: (color.into(), palette.background.strong.color.into()),
            width: 4.0,
            border: border::Border {
                radius: 2.0.into(),
                width: 0.0,
                color: Color::TRANSPARENT,
            },
        },
        handle: Handle {
            shape: HandleShape::Circle { radius: 7.0 },
            background: color.into(),
            border_color: Color::TRANSPARENT,
            border_width: 0.0,
        },
    }
}

fn clamp<T: Copy + PartialOrd>(value: T, range: &RangeInclusive<T>) -> T {
    if value < *range.start() {
        *range.start()
    } else if value > *range.end() {
        *range.end()
    } else {
        value
    }
}
