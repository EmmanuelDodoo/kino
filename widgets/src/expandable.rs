use iced::{
    Element, Length, Pixels, Rectangle, Size, Vector,
    advanced::{
        self,
        layout::{self, Limits},
        widget::{Meta, Widget, tree},
    },
    animation::{Animation, Easing},
    mouse,
    time::{Duration, Instant},
    window,
};

pub fn expandable<'a, Message, Theme, Renderer>(
    root: impl Widget<Message, Theme, Renderer> + 'a,
    content: impl Widget<Message, Theme, Renderer> + 'a,
) -> Expandable<'a, Message, Theme, Renderer> {
    Expandable::new(root, content)
}

/// An expanding widget with animation
pub struct Expandable<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    root: Element<'a, Message, Theme, Renderer>,
    content: Element<'a, Message, Theme, Renderer>,
    expanded: bool,
    spacing: f32,
    duration: Duration,
    easing: Easing,
    width: Length,
    height: Length,
    on_expand: Option<Box<dyn Fn(bool) -> Message + 'a>>,
}

impl<'a, Message, Theme, Renderer> Expandable<'a, Message, Theme, Renderer> {
    /// Create a new [`Expandable`] widget with the given root and content.
    pub fn new(
        root: impl Widget<Message, Theme, Renderer> + 'a,
        content: impl Widget<Message, Theme, Renderer> + 'a,
    ) -> Self {
        Self {
            root: root._boxed(),
            content: content._boxed(),
            expanded: false,
            spacing: 0.0,
            duration: Duration::from_millis(200),
            easing: Easing::Linear,
            width: Length::Fit,
            height: Length::Fit,
            on_expand: None,
        }
    }

    /// Sets whether the widget is expanded
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Sets the spacing between the root and content.
    pub fn spacing(mut self, spacing: impl Into<Pixels>) -> Self {
        self.spacing = spacing.into().0;
        self
    }

    /// Sets the duration for the animation
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Sets the [`Easing`] for the animation
    pub fn easing(mut self, easing: Easing) -> Self {
        self.easing = easing;
        self
    }

    /// Sets the width of the widget
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height of the widget
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the message that will be produced by the [`Expandable`]
    pub fn on_expand(mut self, on_expand: impl Fn(bool) -> Message + 'a) -> Self {
        self.on_expand = Some(Box::new(on_expand));
        self
    }
}

impl<'a, Message, Theme, Renderer> Meta for Expandable<'a, Message, Theme, Renderer> {}

impl<'a, Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Expandable<'a, Message, Theme, Renderer>
where
    Renderer: advanced::Renderer,
{
    fn size(&self) -> iced::Size<Length> {
        Size::new(self.width, self.height)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.expanded, self.duration, self.easing))
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.expanded != self.expanded {
            state.expanded = self.expanded;
            state.go_mut(Instant::now());
        }

        tree.diff_children(&mut [&mut self.root, &mut self.content])
    }

    fn layout(&mut self, tree: &mut tree::Tree, renderer: &Renderer, limits: &Limits) {
        let state = tree.state.downcast_mut::<State>();
        let now = Instant::now();
        let factor = state.animation.interpolate(0.0, 1.0, now);

        state.factor = factor;

        let spacing = self.spacing * factor;

        self.root.layout(&mut tree.children[0], renderer, limits);

        let root_size = tree.children[0].size;
        tree.children[1].translation = Vector::new(0.0, root_size.height + spacing);

        {
            let shrink = Size::new(0.0, root_size.height + spacing);
            let mut limits = limits.shrink(shrink);

            if factor < 0.03 || factor > 0.97 {
                self.content
                    .layout(&mut tree.children[1], renderer, &limits);

                state.full_size = tree.children[1].size;
            }

            let full = state.full_size;

            let max_height = full.height * factor;

            limits.infinite.height = false;
            let max = limits.max;
            let limits = Limits::with_flags(
                limits.min,
                Size::new(max.width, max_height),
                limits.compression,
                limits.infinite,
            );

            self.content
                .layout(&mut tree.children[1], renderer, &limits.width(full.width));
        };

        let content_size = tree.children[1].size;

        let intrinsic = {
            let width = root_size.width.max(content_size.width);
            let height = root_size.height + spacing + content_size.height;

            Size::new(width, height)
        };

        tree.size = limits.resolve(self.width, self.height, intrinsic);
    }

    fn draw(
        &self,
        tree: &tree::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: layout::Layout,
        cursor: iced::advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        let Some(viewport) = layout.bounds().intersection(viewport) else {
            return;
        };

        let state = tree.state.downcast_ref::<State>();

        let mut children = layout.iter(&tree.children);

        let (root_layout, root_tree) = children.next().expect("Missing root layout");

        if let Some(viewport) = root_layout.bounds().intersection(&viewport) {
            self.root.draw(
                root_tree,
                renderer,
                theme,
                style,
                root_layout,
                cursor,
                &viewport,
            );
        }

        if state.factor < 0.15 {
            return;
        }

        let (content_layout, content_tree) =
            children.next().expect("Missing innter content layout");

        if let Some(viewport) = content_layout.bounds().intersection(&viewport) {
            self.content.draw(
                content_tree,
                renderer,
                theme,
                style,
                content_layout,
                cursor,
                &viewport,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &iced::Event,
        layout: layout::Layout,
        cursor: advanced::mouse::Cursor,
        renderer: &Renderer,
        shell: &mut advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let mut children = layout.iter_mut(&mut tree.children);

        let root = children.next().expect("Missing root layout");

        self.root
            .update(root.1, event, root.0, cursor, renderer, shell, viewport);

        if shell.is_event_captured() {
            return;
        }

        if self.expanded {
            let content = children.next().expect("Missing content layout");

            self.content.update(
                content.1, event, content.0, cursor, renderer, shell, viewport,
            );
        }

        if shell.is_event_captured() {
            return;
        }

        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if cursor.is_over(root.0.bounds()) =>
            {
                state.expanded = !state.expanded;

                if let Some(on_expand) = self.on_expand.as_ref() {
                    shell.publish((on_expand)(state.expanded));
                }

                shell.capture_event();
                shell.request_redraw();
            }
            iced::Event::Window(window::Event::RedrawRequested(at)) => {
                state.go_mut(*at);
                shell.invalidate_layout();

                if state.animation.is_animating(*at) {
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
        viewport: &Rectangle,
        renderer: &Renderer,
        operation: &mut dyn advanced::widget::Operation,
    ) {
        let mut children = layout.iter_mut(&mut tree.children);
        let root = children.next().expect("Missing root layout");

        self.root
            .operate(root.1, root.0, viewport, renderer, operation);

        if self.expanded {
            let content = children.next().expect("Missing content layout");

            self.content
                .operate(content.1, content.0, viewport, renderer, operation);
        }
    }

    fn mouse_interaction(
        &self,
        tree: &tree::Tree,
        layout: layout::Layout,
        cursor: advanced::mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> advanced::mouse::Interaction {
        let mut children = layout.iter(&tree.children);
        let root = children.next().expect("Missing root layout");

        if cursor.is_over(root.0.bounds()) {
            let interaction = self
                .root
                .mouse_interaction(root.1, root.0, cursor, viewport, renderer);

            if !matches!(interaction, mouse::Interaction::None) || self.on_expand.is_none() {
                interaction
            } else {
                mouse::Interaction::Pointer
            }
        } else {
            let content = children.next().expect("Missing content layout");
            self.content
                .mouse_interaction(content.1, content.0, cursor, viewport, renderer)
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut tree::Tree,
        layout: layout::Layout,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: iced::Vector,
        window: Size,
    ) -> Vec<advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        let mut children = layout.iter_mut(&mut tree.children);

        let root = children.next().expect("Missing root layout");

        let root = self
            .root
            .overlay(root.1, root.0, renderer, viewport, translation, window);

        let content = if self.expanded {
            let content = children.next().expect("Missing content layout");

            self.content.overlay(
                content.1,
                content.0,
                renderer,
                viewport,
                translation,
                window,
            )
        } else {
            Vec::default()
        };

        [root, content].into_iter().flatten().collect()
    }
}

struct State {
    expanded: bool,
    animation: Animation<bool>,
    factor: f32,
    full_size: Size,
}

impl State {
    fn new(expanded: bool, duration: Duration, easing: Easing) -> Self {
        State {
            expanded,
            animation: Animation::new(expanded).duration(duration).easing(easing),
            factor: 0.0,
            full_size: Size::ZERO,
        }
    }

    fn go_mut(&mut self, now: Instant) {
        self.animation.go_mut(self.expanded, now);
    }
}
