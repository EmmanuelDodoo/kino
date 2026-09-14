//! Modified version of [`iced::widget::toggler`] with animation support.

use iced::{
    Border, Event, Length, Pixels, Rectangle, Size,
    advanced::{
        Layout, Shell, layout, renderer, text,
        widget::{self, Meta, Tree, Widget, tree},
    },
    alignment,
    animation::{Animation, Easing},
    border,
    font::Font,
    mouse,
    time::{Duration, Instant},
    touch,
    widget::toggler::{Catalog, Status, Style, StyleFn},
    window,
};

pub fn toggler<'a, Message, Theme>(is_checked: bool) -> Toggler<'a, Message, Theme>
where
    Theme: Catalog,
{
    Toggler::new(is_checked)
}

/// A modified version of an [`iced::widget::Toggler`] with animation support
pub struct Toggler<'a, Message, Theme = iced::Theme>
where
    Theme: Catalog,
{
    is_toggled: bool,
    on_toggle: Option<Box<dyn Fn(bool) -> Message + 'a>>,
    label: Option<text::Fragment<'a>>,
    width: Length,
    size: f32,
    text_size: Option<Pixels>,
    line_height: Option<text::LineHeight>,
    text_alignment: text::Alignment,
    text_shaping: text::Shaping,
    wrapping: text::Wrapping,
    ellipsis: text::Ellipsis,
    spacing: f32,
    font: Option<Font>,
    easing: Easing,
    duration: Duration,
    class: Theme::Class<'a>,
    last_status: Option<Status>,
}

impl<'a, Message, Theme> Toggler<'a, Message, Theme>
where
    Theme: Catalog,
{
    /// The default size of a [`Toggler`].
    pub const DEFAULT_SIZE: f32 = 16.0;

    /// Creates a new [`Toggler`].
    ///
    /// It expects:
    ///   * a boolean describing whether the [`Toggler`] is checked or not
    ///   * An optional label for the [`Toggler`]
    ///   * a function that will be called when the [`Toggler`] is toggled. It
    ///     will receive the new state of the [`Toggler`] and must produce a
    ///     `Message`.
    pub fn new(is_toggled: bool) -> Self {
        Toggler {
            is_toggled,
            on_toggle: None,
            label: None,
            width: Length::Fit,
            size: Self::DEFAULT_SIZE,
            text_size: None,
            line_height: None,
            text_alignment: text::Alignment::Default,
            text_shaping: text::Shaping::default(),
            wrapping: text::Wrapping::default(),
            ellipsis: text::Ellipsis::default(),
            spacing: Self::DEFAULT_SIZE / 2.0,
            font: None,
            class: Theme::default(),
            last_status: None,
            easing: Easing::EaseOutQuint,
            duration: Duration::from_millis(500),
        }
    }

    /// Sets the [`Easing`] of the animation.
    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Sets the [`Duration`] of the animation.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the label of the [`Toggler`].
    pub fn label(mut self, label: impl text::IntoFragment<'a>) -> Self {
        self.label = Some(label.into_fragment());
        self
    }

    /// Sets the message that should be produced when a user toggles
    /// the [`Toggler`].
    ///
    /// If this method is not called, the [`Toggler`] will be disabled.
    pub fn on_toggle(mut self, on_toggle: impl Fn(bool) -> Message + 'a) -> Self {
        self.on_toggle = Some(Box::new(on_toggle));
        self
    }

    /// Sets the message that should be produced when a user toggles
    /// the [`Toggler`], if `Some`.
    ///
    /// If `None`, the [`Toggler`] will be disabled.
    pub fn on_toggle_maybe(mut self, on_toggle: Option<impl Fn(bool) -> Message + 'a>) -> Self {
        self.on_toggle = on_toggle.map(|on_toggle| Box::new(on_toggle) as _);
        self
    }

    /// Sets the size of the [`Toggler`].
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = size.into().0;
        self
    }

    /// Sets the width of the [`Toggler`].
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the text size o the [`Toggler`].
    pub fn text_size(mut self, text_size: impl Into<Pixels>) -> Self {
        self.text_size = Some(text_size.into());
        self
    }

    /// Sets the text [`text::LineHeight`] of the [`Toggler`].
    pub fn text_line_height(mut self, line_height: impl Into<text::LineHeight>) -> Self {
        self.line_height = Some(line_height.into());
        self
    }

    /// Sets the horizontal alignment of the text of the [`Toggler`]
    pub fn text_alignment(mut self, alignment: impl Into<text::Alignment>) -> Self {
        self.text_alignment = alignment.into();
        self
    }

    /// Sets the [`text::Shaping`] strategy of the [`Toggler`].
    pub fn text_shaping(mut self, shaping: text::Shaping) -> Self {
        self.text_shaping = shaping;
        self
    }

    /// Sets the [`text::Wrapping`] strategy of the [`Toggler`].
    pub fn text_wrapping(mut self, wrapping: text::Wrapping) -> Self {
        self.wrapping = wrapping;
        self
    }

    /// Sets the [`text::Ellipsis`] strategy of the [`Toggler`].
    pub fn text_ellipsis(mut self, ellipsis: text::Ellipsis) -> Self {
        self.ellipsis = ellipsis;
        self
    }

    /// Sets the spacing between the [`Toggler`] and the text.
    pub fn spacing(mut self, spacing: impl Into<Pixels>) -> Self {
        self.spacing = spacing.into().0;
        self
    }

    /// Sets the [`Font`] of the text of the [`Toggler`]
    pub fn font(mut self, font: impl Into<Font>) -> Self {
        self.font = Some(font.into());
        self
    }

    /// Sets the style of the [`Toggler`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }
}

impl<Message, Theme: Catalog> Meta for Toggler<'_, Message, Theme> {}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Toggler<'_, Message, Theme>
where
    Theme: Catalog,
    Renderer: text::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<text::paragraph::Plain<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<Renderer::Paragraph>::new(
            self.is_toggled,
            self.easing,
            self.duration,
        ))
    }

    fn diff(&mut self, tree: &mut Tree) {
        tree.children.resize_with(2, Tree::empty);
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        if state.animation.value() != self.is_toggled {
            state.go_mut(self.is_toggled, Instant::now());
        }
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: Length::Fit,
        }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) {
        let limits = limits.width(self.width);

        let size = if renderer::CRISP {
            let scale_factor = renderer.hint_factor().unwrap_or(1.0);

            (self.size * scale_factor).round() / scale_factor
        } else {
            self.size
        };

        let track = Size::new(2.0 * size, size);

        let label = if let Some(label) = self.label.as_deref() {
            let state = tree
                .state
                .downcast_mut::<text::paragraph::Plain<Renderer::Paragraph>>();

            widget::text::layout(
                state,
                renderer,
                &limits.shrink(Size::new(track.width + self.spacing, 0.0)),
                label,
                widget::text::Format {
                    width: self.width,
                    height: Length::Fit,
                    line_height: self.line_height,
                    size: self.text_size,
                    font: self.font,
                    align_x: self.text_alignment,
                    align_y: alignment::Vertical::Top,
                    shaping: self.text_shaping,
                    wrapping: self.wrapping,
                    ellipsis: text::Ellipsis::None,
                },
            )
        } else {
            Size::ZERO
        };

        let spacing = if self.label.is_some() {
            self.spacing
        } else {
            0.0
        };

        layout::next_to_each_other(tree, track, label, spacing);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let Some(on_toggle) = &self.on_toggle else {
            return;
        };

        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
            | Event::Touch(touch::Event::FingerPressed { .. }) => {
                let mouse_over = cursor.is_over(layout.bounds());

                if mouse_over {
                    let new = !self.is_toggled;
                    shell.publish(on_toggle(new));
                    state.go_mut(new, Instant::now());
                    shell.capture_event();
                }
            }
            _ => {}
        }

        let current_status = if self.on_toggle.is_none() {
            Status::Disabled {
                is_toggled: self.is_toggled,
            }
        } else if cursor.is_over(layout.bounds()) {
            Status::Hovered {
                is_toggled: self.is_toggled,
            }
        } else {
            Status::Active {
                is_toggled: self.is_toggled,
            }
        };

        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            self.last_status = Some(current_status);

            if state.is_animating(*now) {
                state.now = *now;
                shell.request_redraw();
            }
        } else if self
            .last_status
            .is_some_and(|status| status != current_status)
        {
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            if self.on_toggle.is_some() {
                mouse::Interaction::Pointer
            } else {
                mouse::Interaction::NotAllowed
            }
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let mut children = layout.iter(&tree.children);
        let toggler = children.next().unwrap();

        let style = theme.style(
            &self.class,
            self.last_status.unwrap_or(Status::Disabled {
                is_toggled: self.is_toggled,
            }),
        );

        if self.label.is_some() {
            let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
            let label_layout = children.next().unwrap();

            iced::widget::text::draw(
                renderer,
                defaults,
                label_layout.0.bounds(),
                state.text.raw(),
                iced::widget::text::Style {
                    color: style.text_color,
                    selection: None,
                },
                theme.selection(),
                viewport,
            );
        }

        let bounds = toggler.0.bounds();
        let border_radius = style
            .border_radius
            .unwrap_or_else(|| border::Radius::new(bounds.height / 2.0));

        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border {
                    radius: border_radius,
                    width: style.background_border_width,
                    color: style.background_border_color,
                },
                ..renderer::Quad::default()
            },
            style.background,
        );

        let toggle_bounds = {
            // Try to align toggle to the pixel grid
            let bounds = if renderer::CRISP {
                let scale_factor = renderer.hint_factor().unwrap_or(1.0);
                bounds.hint(scale_factor)
            } else {
                bounds
            };

            let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
            let padding = (style.padding_ratio * bounds.height).round();
            let position = bounds.width - bounds.height;
            let position = state.interpolate() * position;

            Rectangle {
                x: bounds.x + position + padding,
                y: bounds.y + padding,
                width: bounds.height - (2.0 * padding),
                height: bounds.height - (2.0 * padding),
            }
        };

        renderer.fill_quad(
            renderer::Quad {
                bounds: toggle_bounds,
                border: Border {
                    radius: border_radius,
                    width: style.foreground_border_width,
                    color: style.foreground_border_color,
                },
                ..renderer::Quad::default()
            },
            style.foreground,
        );
    }
}

struct State<Paragraph>
where
    Paragraph: text::Paragraph,
{
    text: text::paragraph::Plain<Paragraph>,
    animation: Animation<bool>,
    now: Instant,
}

impl<Paragraph> State<Paragraph>
where
    Paragraph: text::Paragraph,
{
    fn new(is_checked: bool, easing: Easing, duration: Duration) -> Self {
        Self {
            text: text::paragraph::Plain::default(),

            animation: Animation::new(is_checked).duration(duration).easing(easing),
            now: Instant::now(),
        }
    }

    fn go_mut(&mut self, new: bool, at: Instant) {
        self.now = at;
        self.animation.go_mut(new, at);
    }

    fn is_animating(&self, at: Instant) -> bool {
        self.animation.is_animating(at)
    }

    fn interpolate(&self) -> f32 {
        self.animation.interpolate(0.0, 1.0, self.now)
    }
}
