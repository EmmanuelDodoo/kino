use iced::{
    Event, Length,
    advanced::{
        self, Shell, layout,
        widget::{Meta, Widget, tree},
    },
};
pub use key::KeyPress;
pub mod key;

/// Creates a new [`KeyArea`].
pub fn key_area<'a, W, Message>(content: W) -> KeyArea<'a, W, Message> {
    KeyArea::new(content)
}

/// Emit messages on key events
pub struct KeyArea<'a, W, Message> {
    content: W,
    on_press: Option<Box<dyn Fn(KeyPress) -> Option<Message> + 'a>>,
    on_release: Option<Box<dyn Fn(KeyPress) -> Option<Message> + 'a>>,
    capture: bool,
}

impl<'a, W, Message> KeyArea<'a, W, Message> {
    /// Creates a new [`KeyArea`] with the given content.
    pub fn new(content: W) -> Self {
        Self {
            content,
            on_press: None,
            on_release: None,
            capture: true,
        }
    }

    /// Sets the message that should be produced on a key press. 
    ///
    /// If the callback returns `None`, the keypress is passed to the content
    pub fn on_press(mut self, on_press: impl Fn(KeyPress) -> Option<Message> + 'a) -> Self {
        self.on_press = Some(Box::new(on_press));
        self
    }

    /// Sets the message that should be produced on a key release. 
    ///
    /// If the callback returns `None`, the keypress is passed to the content
    pub fn on_release(mut self, on_release: impl Fn(KeyPress) -> Option<Message> + 'a) -> Self {
        self.on_release = Some(Box::new(on_release));
        self
    }

    /// Sets whether key presses/releases are captured
    pub fn capture(mut self, capture: bool) -> Self {
        self.capture = capture;
        self
    }
}

impl<'a, W, Message> Meta for KeyArea<'a, W, Message> {}

impl<'a, W, Message, Theme, Renderer> Widget<Message, Theme, Renderer> for KeyArea<'a, W, Message>
where
    Message: 'a + Clone,
    W: Widget<Message, Theme, Renderer>,
    Renderer: 'a + advanced::Renderer,
{
    fn tag(&self) -> tree::Tag {
        self.content.tag()
    }

    fn state(&self) -> tree::State {
        self.content.state()
    }

    fn diff(&mut self, tree: &mut tree::Tree) {
        self.content.diff(tree);
    }

    fn size(&self) -> iced::Size<Length> {
        self.content.size()
    }

    fn layout(&mut self, tree: &mut tree::Tree, renderer: &Renderer, limits: &layout::Limits) {
        self.content.layout(tree, renderer, limits);
    }

    fn draw(
        &self,
        tree: &tree::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &advanced::renderer::Style,
        layout: layout::Layout,
        cursor: advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
    ) {
        self.content
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn operate(
        &mut self,
        tree: &mut tree::Tree,
        layout: layout::Layout,
        viewport: &iced::Rectangle,
        renderer: &Renderer,
        operation: &mut dyn advanced::widget::Operation,
    ) {
        self.content
            .operate(tree, layout, viewport, renderer, operation);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut tree::Tree,
        layout: layout::Layout,
        renderer: &Renderer,
        viewport: &iced::Rectangle,
        translation: iced::Vector,
        window: iced::Size,
    ) -> Vec<advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .overlay(tree, layout, renderer, viewport, translation, window)
    }

    fn mouse_interaction(
        &self,
        tree: &tree::Tree,
        layout: layout::Layout,
        cursor: advanced::mouse::Cursor,
        viewport: &iced::Rectangle,
        renderer: &Renderer,
    ) -> advanced::mouse::Interaction {
        self.content
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn update(
        &mut self,
        tree: &mut tree::Tree,
        event: &iced::Event,
        layout: layout::Layout,
        cursor: advanced::mouse::Cursor,
        renderer: &Renderer,
        shell: &mut Shell<'_, Message>,
        viewport: &iced::Rectangle,
    ) {
        match event {
            Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. })
                if self.capture =>
            {
                let Some(on_press) = self.on_press.as_ref() else {
                    self.content
                        .update(tree, event, layout, cursor, renderer, shell, viewport);
                    return;
                };

                let keypress = KeyPress::with_modifiers(key.clone(), *modifiers);
                let Some(msg) = on_press(keypress) else {
                    self.content
                        .update(tree, event, layout, cursor, renderer, shell, viewport);
                    return;
                };

                shell.publish(msg);
                shell.capture_event();
            }
            Event::Keyboard(iced::keyboard::Event::KeyReleased { key, modifiers, .. })
                if self.capture =>
            {
                let Some(on_release) = self.on_release.as_ref() else {
                    self.content
                        .update(tree, event, layout, cursor, renderer, shell, viewport);
                    return;
                };

                let keypress = KeyPress::with_modifiers(key.clone(), *modifiers);
                let Some(msg) = on_release(keypress) else {
                    self.content
                        .update(tree, event, layout, cursor, renderer, shell, viewport);
                    return;
                };

                shell.publish(msg);
                shell.capture_event();
            }
            _ => {
                self.content
                    .update(tree, event, layout, cursor, renderer, shell, viewport);
            }
        }
    }
}
