use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{self, Tree, Widget};
use iced::advanced::{Clipboard, Shell};
use iced::event::{self, Event};
use iced::mouse;
use iced::window;
use iced::{Background, Border, Color, Element, Length, Point, Rectangle, Size};
use std::time::Instant;

/// Duration of the white water-ripple press wave inside a button.
const RIPPLE_DURATION: f32 = 0.28;

#[derive(Debug, Default)]
struct RippleState {
    waves: Vec<(Point, Instant)>,
}

/// Wraps any clickable element (button, pill, card) to paint a smooth, translucent
/// white radial water-wave expanding from the exact click coordinate, seamlessly
/// clipped to the element's rounded corner/pill shape.
pub struct RippleWrap<'a, Message> {
    content: Element<'a, Message>,
    clip_radius: f32,
    light_mode: bool,
}

impl<'a, Message> RippleWrap<'a, Message> {
    pub fn new(content: impl Into<Element<'a, Message>>, clip_radius: f32, light_mode: bool) -> Self {
        Self {
            content: content.into(),
            clip_radius,
            light_mode,
        }
    }
}

pub fn ripple<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    clip_radius: f32,
    light_mode: bool,
) -> Element<'a, Message> {
    RippleWrap::new(content, clip_radius, light_mode).into()
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for RippleWrap<'a, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<RippleState>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(RippleState::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.content
            .as_widget()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        let state = tree.state.downcast_mut::<RippleState>();

        match &event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_over(layout.bounds()) {
                    if state.waves.len() >= 3 {
                        state.waves.remove(0);
                    }
                    state.waves.push((pos, Instant::now()));
                    shell.request_redraw(window::RedrawRequest::NextFrame);
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                state
                    .waves
                    .retain(|(_, start)| now.saturating_duration_since(*start).as_secs_f32() < RIPPLE_DURATION);
                if !state.waves.is_empty() {
                    shell.request_redraw(window::RedrawRequest::NextFrame);
                }
            }
            _ => {}
        }

        self.content.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );

        let state = tree.state.downcast_ref::<RippleState>();
        if state.waves.is_empty() {
            return;
        }

        let bounds = layout.bounds();
        let now = Instant::now();

        // Maximum distance from click point to farthest corner of button
        let max_corner_dist = |p: Point| -> f32 {
            let dx = (p.x - bounds.x).max((bounds.x + bounds.width) - p.x);
            let dy = (p.y - bounds.y).max((bounds.y + bounds.height) - p.y);
            (dx * dx + dy * dy).sqrt() + 8.0
        };

        let base_rgb = if self.light_mode {
            (0.15_f32, 0.18_f32, 0.28_f32)
        } else {
            (1.0_f32, 1.0_f32, 1.0_f32)
        };

        use iced::advanced::Renderer as _;

        renderer.with_layer(bounds, |renderer| {
            for (origin, start) in &state.waves {
                let elapsed = now.saturating_duration_since(*start).as_secs_f32();
                let t = (elapsed / RIPPLE_DURATION).clamp(0.0, 1.0);
                if t >= 1.0 {
                    continue;
                }

                // Start as a tiny round drop under cursor, then accelerate & settle smoothly (smoothstep)
                let ease = t * t * (3.0 - 2.0 * t);
                let r = 2.0 + max_corner_dist(*origin) * ease;

                // Crisp visibility from the small dot phase, gently dissolving as it fills
                let fade = if t < 0.08 {
                    t / 0.08
                } else {
                    1.0 - ((t - 0.08) / 0.92).powf(1.45)
                };
                let peak = if self.light_mode { 0.16 } else { 0.24 };
                let alpha = (peak * fade).clamp(0.0, 0.28);

                // Clamp expanding circle into exact button bounds and match corner/pill radius
                // so zero pixels ever bleed outside rounded corners or pill caps
                let x0 = (origin.x - r).max(bounds.x);
                let y0 = (origin.y - r).max(bounds.y);
                let x1 = (origin.x + r).min(bounds.x + bounds.width);
                let y1 = (origin.y + r).min(bounds.y + bounds.height);
                let w = (x1 - x0).max(0.0);
                let h = (y1 - y0).max(0.0);
                if w < 1.0 || h < 1.0 {
                    continue;
                }

                let max_shape_r = (w * 0.5).min(h * 0.5);
                let touching_corner = (x0 <= bounds.x + 1.0 || x1 >= bounds.x + bounds.width - 1.0)
                    && (y0 <= bounds.y + 1.0 || y1 >= bounds.y + bounds.height - 1.0);
                let quad_radius = if touching_corner {
                    self.clip_radius.min(max_shape_r)
                } else {
                    max_shape_r
                };

                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle {
                            x: x0,
                            y: y0,
                            width: w,
                            height: h,
                        },
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: quad_radius.into(),
                        },
                        ..Quad::default()
                    },
                    Background::Color(Color::from_rgba(base_rgb.0, base_rgb.1, base_rgb.2, alpha)),
                );
            }
        });
    }
}

impl<'a, Message: 'a> From<RippleWrap<'a, Message>> for Element<'a, Message> {
    fn from(wrap: RippleWrap<'a, Message>) -> Self {
        Element::new(wrap)
    }
}

/// Renders an optional top-level overlay (such as the animated Game Detail Drawer)
/// in iced's dedicated Overlay pass AFTER every scrollable/button/layer in `base` finishes,
/// guaranteeing 100% opaque z-order with zero bleed-through and full input isolation.
pub struct ModalLayer<'a, Message> {
    base: Element<'a, Message>,
    modal: Option<Element<'a, Message>>,
}

pub fn modal_layer<'a, Message: 'a>(
    base: impl Into<Element<'a, Message>>,
    modal: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    ModalLayer {
        base: base.into(),
        modal,
    }
    .into()
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for ModalLayer<'a, Message> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn children(&self) -> Vec<Tree> {
        match &self.modal {
            Some(m) => vec![Tree::new(&self.base), Tree::new(m)],
            None => vec![Tree::new(&self.base)],
        }
    }

    fn diff(&self, tree: &mut Tree) {
        match &self.modal {
            Some(m) => tree.diff_children(&[&self.base, m]),
            None => tree.diff_children(std::slice::from_ref(&self.base)),
        }
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.base
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        self.base
            .as_widget()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        // When modal overlay is open, keep base non-interactive to mouse events
        let effective_cursor = if self.modal.is_some() {
            mouse::Cursor::Unavailable
        } else {
            cursor
        };
        self.base.as_widget_mut().on_event(
            &mut tree.children[0],
            event,
            layout,
            effective_cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        )
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if self.modal.is_some() {
            return mouse::Interaction::None;
        }
        self.base.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let effective_cursor = if self.modal.is_some() {
            mouse::Cursor::Unavailable
        } else {
            cursor
        };
        self.base.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            effective_cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, iced::Theme, iced::Renderer>> {
        if let Some(ref mut modal) = self.modal {
            let bounds = layout.bounds();
            Some(iced::advanced::overlay::Element::new(Box::new(
                FullWindowOverlay {
                    content: modal,
                    tree: &mut tree.children[1],
                    origin: bounds.position() + translation,
                    size: bounds.size(),
                },
            )))
        } else {
            self.base
                .as_widget_mut()
                .overlay(&mut tree.children[0], layout, renderer, translation)
        }
    }
}

struct FullWindowOverlay<'a, 'b, Message> {
    content: &'b mut Element<'a, Message>,
    tree: &'b mut Tree,
    origin: Point,
    size: Size,
}

impl<'a, 'b, Message> iced::advanced::Overlay<Message, iced::Theme, iced::Renderer>
    for FullWindowOverlay<'a, 'b, Message>
{
    fn layout(&mut self, renderer: &iced::Renderer, bounds: Size) -> layout::Node {
        let sz = Size::new(
            self.size.width.min(bounds.width),
            self.size.height.min(bounds.height),
        );
        let limits = layout::Limits::new(Size::ZERO, sz)
            .width(Length::Fixed(sz.width))
            .height(Length::Fixed(sz.height));
        let mut node = self.content.as_widget().layout(self.tree, renderer, &limits);
        node.move_to_mut(self.origin);
        node
    }

    fn draw(
        &self,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        let viewport = layout.bounds();
        self.content
            .as_widget()
            .draw(self.tree, renderer, theme, style, layout, cursor, &viewport);
    }

    fn on_event(
        &mut self,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) -> event::Status {
        let viewport = layout.bounds();
        self.content.as_widget_mut().on_event(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            &viewport,
        )
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(self.tree, layout, cursor, viewport, renderer)
    }

    fn is_over(&self, layout: Layout<'_>, _renderer: &iced::Renderer, cursor_position: Point) -> bool {
        layout.bounds().contains(cursor_position)
    }
}

impl<'a, Message: 'a> From<ModalLayer<'a, Message>> for Element<'a, Message> {
    fn from(layer: ModalLayer<'a, Message>) -> Self {
        Element::new(layer)
    }
}

/// Smoothly translates a fixed-size child horizontally by `offset_x` pixels WITHOUT
/// squishing or reflowing its inner text/buttons during slide-in/slide-out animations.
pub struct SlideX<'a, Message> {
    content: Element<'a, Message>,
    offset_x: f32,
}

pub fn slide_x<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    offset_x: f32,
) -> Element<'a, Message> {
    SlideX {
        content: content.into(),
        offset_x,
    }
    .into()
}

impl<'a, Message> Widget<Message, iced::Theme, iced::Renderer> for SlideX<'a, Message> {
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn layout(
        &self,
        tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let mut child = self
            .content
            .as_widget()
            .layout(&mut tree.children[0], renderer, limits);
        let sz = child.size();
        child.move_to_mut(Point::new(self.offset_x, 0.0));
        layout::Node::with_children(sz, vec![child])
    }

    fn operate(
        &self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &iced::Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content
                .as_widget()
                .operate(&mut tree.children[0], child_layout, renderer, operation);
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &iced::Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) -> event::Status {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget_mut().on_event(
                &mut tree.children[0],
                event,
                child_layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            )
        } else {
            event::Status::Ignored
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &iced::Renderer,
    ) -> mouse::Interaction {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                child_layout,
                cursor,
                viewport,
                renderer,
            )
        } else {
            mouse::Interaction::None
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(child_layout) = layout.children().next() {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child_layout,
                cursor,
                viewport,
            );
        }
    }
}

impl<'a, Message: 'a> From<SlideX<'a, Message>> for Element<'a, Message> {
    fn from(s: SlideX<'a, Message>) -> Self {
        Element::new(s)
    }
}
