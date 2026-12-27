use iced::{
    Color, Event, Length, Pixels, Point, Rectangle, Size,
    advanced::{
        self, layout,
        text::{self, LineHeight, Shaping},
        widget::{Meta, Operation, Widget, tree},
    },
    alignment::{Horizontal, Vertical},
    font::Font,
    mouse,
    time::{Duration, Instant},
    widget::text::{Format, layout},
    window,
};

pub use iced::animation::{Animation, Easing};
pub use iced::widget::text::{Catalog, Style, StyleFn};

pub fn marquee<'a, Theme: Catalog>(fragment: impl text::IntoFragment<'a>) -> Marquee<'a, Theme> {
    Marquee::new(fragment)
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
/// Determines how the text is scrolled within a [`Marquee`].
pub enum Behavior {
    /// The text bounces back and forth between edges
    Alternate,
    /// The enters from one side
    #[default]
    Slide,
    /// The text continuously enters from one side and exits the other.
    Scroll,
}

/// A single line text widget which scrolls its content when hovered
pub struct Marquee<'a, Theme = iced::Theme>
where
    Theme: Catalog,
{
    fragment: text::Fragment<'a>,
    format: Format,
    duration: f32,
    delay: Duration,
    easing: Easing,
    rtl: bool,
    animate: bool,
    selectable: bool,
    behavior: Behavior,
    class: Theme::Class<'a>,
}

impl<'a, Theme> Marquee<'a, Theme>
where
    Theme: Catalog,
{
    /// Create a new fragment of [`Marquee`] with the given contents.
    pub fn new(fragment: impl text::IntoFragment<'a>) -> Self {
        let format = Format {
            ellipsis: text::Ellipsis::End,
            wrapping: text::Wrapping::None,
            ..Default::default()
        };

        Self {
            fragment: fragment.into_fragment(),
            duration: 3.0,
            delay: Duration::from_millis(1000),
            format,
            rtl: false,
            animate: false,
            selectable: false,
            easing: Easing::Linear,
            class: Theme::default(),
            behavior: Behavior::default(),
        }
    }

    /// Sets the duration for scrolling in seconds. The true duration is made
    /// proportional to the length of text
    pub fn duration(mut self, duration: f32) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the delay before scrolling starts
    pub fn delay(mut self, delay: impl Into<Duration>) -> Self {
        self.delay = delay.into();
        self
    }

    /// Sets the easing on the scroll
    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Sets the direction of the scroll
    pub fn direction(mut self, right_to_left: bool) -> Self {
        self.rtl = right_to_left;
        self
    }

    /// Sets the [`Behavior`] of the widget
    pub fn behavior(mut self, behavior: Behavior) -> Self {
        self.behavior = behavior;
        self
    }

    /// Sets whether the animation should be toggled
    pub fn toggle(mut self, toggle: bool) -> Self {
        self.animate = toggle;
        self
    }

    /// Sets whether the [`Marquee`] can be selected. `false` by default.
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Sets the size of the [`Marquee`].
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.format.size = Some(size.into());
        self
    }

    /// Sets the [`LineHeight`] of the [`Marquee`].
    pub fn line_height(mut self, line_height: impl Into<LineHeight>) -> Self {
        self.format.line_height = Some(line_height.into());
        self
    }

    /// Sets the [`Font`] of the [`Marquee`].
    pub fn font(mut self, font: impl Into<Font>) -> Self {
        self.format.font = Some(font.into());
        self
    }

    /// Sets the [`Font`] of the [`Marquee`], if `Some`.
    pub fn font_maybe(mut self, font: Option<impl Into<Font>>) -> Self {
        self.format.font = font.map(Into::into);
        self
    }

    /// Sets the width of the [`Marquee`] boundaries.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.format.width = width.into();
        self
    }

    /// Sets the height of the [`Marquee`] boundaries.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.format.height = height.into();
        self
    }

    /// Centers the [`Marquee`], both horizontally and vertically.
    pub fn center(self) -> Self {
        self.align_x(Horizontal::Center).align_y(Vertical::Center)
    }

    /// Sets the [`Horizontal`] of the [`Marquee`].
    pub fn align_x(mut self, alignment: impl Into<text::Alignment>) -> Self {
        self.format.align_x = alignment.into();
        self
    }

    /// Sets the [`Vertical`] of the [`Marquee`].
    pub fn align_y(mut self, alignment: impl Into<Vertical>) -> Self {
        self.format.align_y = alignment.into();
        self
    }

    /// Sets the [`Shaping`] strategy of the [`Marquee`].
    pub fn shaping(mut self, shaping: Shaping) -> Self {
        self.format.shaping = shaping;
        self
    }

    /// Sets the [`text::Ellipsis`] strategy of the [`Marquee`].
    pub fn ellipsis(mut self, ellipsis: text::Ellipsis) -> Self {
        self.rtl = matches!(ellipsis, text::Ellipsis::Start);
        self.format.ellipsis = ellipsis;
        self
    }

    /// Sets the style of the [`Marquee`].
    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme) -> Style + 'a) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.class = (Box::new(style) as StyleFn<'a, Theme>).into();
        self
    }

    /// Sets the [`Color`] of the [`Marquee`].
    pub fn color(self, color: impl Into<Color>) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        self.color_maybe(Some(color))
    }

    /// Sets the [`Color`] of the [`Marquee`], if `Some`.
    pub fn color_maybe(self, color: Option<impl Into<Color>>) -> Self
    where
        Theme::Class<'a>: From<StyleFn<'a, Theme>>,
    {
        let color = color.map(Into::into);

        self.style(move |_theme| Style {
            color,
            selection: None,
        })
    }

    /// Sets the behavior of the marquee to [`Behavior::Slide`].
    pub fn slide(self) -> Self {
        self.behavior(Behavior::Slide)
    }

    /// Sets the behavior of the marquee to [`Behavior::Alternate`].
    pub fn alternate(self) -> Self {
        self.behavior(Behavior::Alternate)
    }

    /// Sets the behavior of the marquee to [`Behavior::Scroll`].
    pub fn scroll(self) -> Self {
        self.behavior(Behavior::Scroll)
    }

    /// Sets the style class of the [`Marquee`].
    #[must_use]
    pub fn class(mut self, class: impl Into<Theme::Class<'a>>) -> Self {
        self.class = class.into();
        self
    }
}

struct State<P>
where
    P: text::Paragraph,
{
    paragraph: text::paragraph::Plain<P>,
    truncated: text::paragraph::Plain<P>,
    diff: f32,
    duration: Duration,
    animation: Option<Animation<f32>>,
    size: Size,
    hovering: bool,
}

impl<P> State<P>
where
    P: text::Paragraph,
{
    fn new() -> Self {
        Self {
            paragraph: text::paragraph::Plain::default(),
            truncated: text::paragraph::Plain::default(),
            diff: 0.0,
            duration: Duration::ZERO,
            animation: None,
            size: Size::ZERO,
            hovering: false,
        }
    }

    fn reset(&mut self) {
        self.animation.take();
    }

    fn start(&self, rtl: bool) -> f32 {
        if rtl { self.diff } else { 0.0 }
    }

    fn end(&self, rtl: bool) -> f32 {
        if rtl { 0.0 } else { self.diff }
    }

    fn anchor(&self, bounds: Rectangle, rtl: bool) -> Point {
        let x = match &self.animation {
            Some(animation) => animation.interpolate_with(std::convert::identity, Instant::now()),
            None => self.start(rtl),
        };

        let anchor = bounds.anchor(
            self.paragraph.min_bounds(),
            self.paragraph.align_x(),
            self.paragraph.align_y(),
        );

        Point::new(anchor.x + x, anchor.y)
    }

    fn start_animation(&mut self, behavior: Behavior, easing: Easing, delay: Duration, rtl: bool) {
        let animation = match behavior {
            Behavior::Alternate => Animation::new(self.start(rtl))
                .auto_reverse()
                .repeat_forever()
                .go(self.end(rtl), Instant::now()),
            Behavior::Slide => Animation::new(self.start(rtl)).go(self.end(rtl), Instant::now()),
            Behavior::Scroll => {
                let width = self.paragraph.min_width();

                let (start, end) = if rtl {
                    (-width, width + self.diff)
                } else {
                    (width + self.diff, -width)
                };

                Animation::new(start)
                    .repeat_forever()
                    .go(end, Instant::now())
            }
        }
        .easing(easing)
        .duration(self.duration)
        .delay(delay);

        self.animation = Some(animation);
    }
}

impl<'a, Theme> Meta for Marquee<'a, Theme> where Theme: Catalog {}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for Marquee<'_, Theme>
where
    Theme: Catalog,
    Renderer: text::Renderer,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<Renderer::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<Renderer::Paragraph>::new())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.format.width,
            height: self.format.height,
        }
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        if !self.animate && !state.hovering {
            state.reset();
        }
    }

    fn layout(&mut self, tree: &mut tree::Tree, renderer: &Renderer, limits: &layout::Limits) {
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();
        let previous_size = state.size;

        let limits = limits.width(self.format.width).height(self.format.height);
        let max_width = limits.max.width;

        let paragraph_size = {
            let mut limits = limits;
            limits.infinite.width = true;

            layout(
                &mut state.paragraph,
                renderer,
                &limits,
                &self.fragment,
                self.format,
            )
        };

        if self.format.ellipsis != text::Ellipsis::None && max_width.is_finite() {
            layout(
                &mut state.truncated,
                renderer,
                &limits,
                &self.fragment,
                self.format,
            );
        }

        let duration = self.duration * paragraph_size.width / max_width.max(f32::EPSILON);
        state.diff = (max_width - paragraph_size.width).min(0.0);
        state.duration = Duration::from_secs_f32(duration);

        let size = limits.resolve(self.format.width, self.format.height, paragraph_size);

        state.size = size;

        if state.size != previous_size {
            state.reset();
        }

        tree.size = size;
    }

    fn draw(
        &self,
        tree: &tree::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &advanced::renderer::Style,
        layout: layout::Layout,
        _cursor: advanced::mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();
        let color = theme.style(&self.class).color.unwrap_or(style.text_color);

        let truncated = {
            let start = state.start(self.rtl);
            let at_rest = state.animation.as_ref().map_or(true, |anim| {
                (anim.interpolate_with(std::convert::identity, Instant::now()) - start).abs() < 0.5
            });

            at_rest && self.format.ellipsis != text::Ellipsis::None && state.diff < 0.0
        };

        let bounds = layout.bounds();

        if let Some(clipped) = bounds.intersection(viewport) {
            if truncated {
                let p = &state.truncated;
                let anchor = bounds.anchor(p.min_bounds(), p.align_x(), p.align_y());

                renderer.fill_paragraph(p.raw(), anchor, color, clipped);
            } else {
                let anchor = state.anchor(bounds, self.rtl);

                renderer.fill_paragraph(state.paragraph.raw(), anchor, color, clipped);
            }
        }
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &iced::Event,
        layout: layout::Layout,
        cursor: advanced::mouse::Cursor,
        _renderer: &Renderer,
        shell: &mut advanced::Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        if state.diff == 0.0 {
            return;
        }

        if self.animate && state.animation.is_none() {
            state.start_animation(self.behavior, self.easing, self.delay, self.rtl);
            shell.request_redraw();
        }

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                state.hovering = cursor.is_over(layout.bounds());
                if !cursor.is_over(layout.bounds()) {
                    if state.animation.is_some() && !self.animate {
                        state.reset();
                        shell.request_redraw();
                    }

                    return;
                }

                if state.animation.is_some() {
                    return;
                }

                state.start_animation(self.behavior, self.easing, self.delay, self.rtl);
                shell.request_redraw();
            }
            Event::Window(window::Event::RedrawRequested(at)) => {
                let Some(animation) = state.animation.as_mut() else {
                    return;
                };

                if animation.is_animating(*at) {
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: layout::Layout,
        _viewport: &Rectangle,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        use advanced::widget::text::Operand;
        let state = tree.state.downcast_mut::<State<Renderer::Paragraph>>();

        operation.text(
            None,
            layout.bounds(),
            &mut Operand {
                paragraph: &mut state.paragraph,
                layout,
                selectable: self.selectable,
            },
        );
    }

    fn mouse_interaction(
        &self,
        tree: &tree::Tree,
        _layout: layout::Layout,
        _cursor: advanced::mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> advanced::mouse::Interaction {
        if self.selectable {
            let state = tree.state.downcast_ref::<State<Renderer::Paragraph>>();

            if state.hovering {
                return mouse::Interaction::Text;
            }
        }

        mouse::Interaction::None
    }
}
