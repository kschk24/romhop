//! Overlay scrollbar (spec §4.6): a 6 px thumb that shows only on overflow and can be dragged.
//! Place it as a sibling of the scrolling element inside a `relative()` container.
use gpui::{
    App, Bounds, DispatchPhase, ElementId, HitboxBehavior, IntoElement, ListState, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, ScrollHandle, Styled as _, UniformListScrollHandle, Window,
    canvas, fill, point, px, size,
};
use romhop_ui_model::vm::scroll::{scrolled_for, thumb};

use crate::theme::theme;

/// What the scrollbar needs from a scroll container. Lengths are positive px.
pub trait Scrollable: Clone + 'static {
    fn viewport_height(&self) -> Pixels;
    fn max_scroll(&self) -> Pixels;
    fn scrolled(&self) -> Pixels;
    fn scroll_to_y(&self, y: Pixels);
    fn drag_started(&self) {}
    fn drag_ended(&self) {}
}

impl Scrollable for ScrollHandle {
    fn viewport_height(&self) -> Pixels {
        self.bounds().size.height
    }
    fn max_scroll(&self) -> Pixels {
        self.max_offset().y
    }
    fn scrolled(&self) -> Pixels {
        -self.offset().y
    }
    fn scroll_to_y(&self, y: Pixels) {
        self.set_offset(point(self.offset().x, -y));
    }
}

impl Scrollable for UniformListScrollHandle {
    fn viewport_height(&self) -> Pixels {
        self.0.borrow().base_handle.viewport_height()
    }
    fn max_scroll(&self) -> Pixels {
        self.0.borrow().base_handle.max_scroll()
    }
    fn scrolled(&self) -> Pixels {
        self.0.borrow().base_handle.scrolled()
    }
    fn scroll_to_y(&self, y: Pixels) {
        self.0.borrow().base_handle.scroll_to_y(y);
    }
}

impl Scrollable for ListState {
    fn viewport_height(&self) -> Pixels {
        self.viewport_bounds().size.height
    }
    fn max_scroll(&self) -> Pixels {
        self.max_offset_for_scrollbar().y
    }
    fn scrolled(&self) -> Pixels {
        -self.scroll_px_offset_for_scrollbar().y
    }
    fn scroll_to_y(&self, y: Pixels) {
        self.set_offset_from_scrollbar(point(px(0.), -y));
    }
    fn drag_started(&self) {
        self.scrollbar_drag_started();
    }
    fn drag_ended(&self) {
        self.scrollbar_drag_ended();
    }
}

#[derive(IntoElement)]
pub struct Scrollbar<S: Scrollable> {
    id: ElementId,
    handle: S,
}

impl<S: Scrollable> Scrollbar<S> {
    pub fn new(id: impl Into<ElementId>, handle: &S) -> Self {
        Self {
            id: id.into(),
            handle: handle.clone(),
        }
    }
}

impl<S: Scrollable> RenderOnce for Scrollbar<S> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = theme(cx).border_strong;
        // Distance between the pointer and the thumb's top while dragging.
        let drag = window.use_keyed_state(self.id, cx, |_, _| None::<Pixels>);
        let handle = self.handle;
        let measure = handle.clone();
        canvas(
            // Runs after the scroll area's own layout, so the handle is up to date.
            move |track, window, cx| {
                // A drag passes through the thumb, so that it can be dropped under it.
                let behavior = if cx.has_active_drag() {
                    HitboxBehavior::Normal
                } else {
                    HitboxBehavior::BlockMouse
                };
                let max = f32::from(measure.max_scroll());
                let t = thumb(
                    f32::from(measure.viewport_height()),
                    max,
                    f32::from(measure.scrolled()),
                    f32::from(track.size.height),
                )?;
                let bounds = Bounds::new(
                    point(track.left(), track.top() + px(t.top)),
                    size(track.size.width, px(t.len)),
                );
                Some((t.len, max, bounds, window.insert_hitbox(bounds, behavior)))
            },
            move |track, thumb_at, window, cx| {
                let Some((len, max, bounds, hitbox)) = thumb_at else {
                    return;
                };
                window.paint_quad(fill(bounds, color).corner_radii(px(3.)));
                let (down_drag, down_handle) = (drag.clone(), handle.clone());
                window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && ev.button == MouseButton::Left && hitbox.is_hovered(window) {
                        down_handle.drag_started();
                        down_drag.update(cx, |d, _| *d = Some(ev.position.y - bounds.top()));
                        window.prevent_default();
                        cx.stop_propagation();
                        window.refresh();
                    }
                });
                if let Some(grab) = *drag.read(cx) {
                    let move_handle = handle.clone();
                    window.on_mouse_event(move |ev: &MouseMoveEvent, _, window, _| {
                        let top = f32::from(ev.position.y - grab - track.top());
                        move_handle.scroll_to_y(px(scrolled_for(top, len, max, f32::from(track.size.height))));
                        window.refresh();
                    });
                    let (up_drag, up_handle) = (drag.clone(), handle.clone());
                    window.on_mouse_event(move |_: &MouseUpEvent, _, window, cx| {
                        up_handle.drag_ended();
                        up_drag.update(cx, |d, _| *d = None);
                        window.refresh();
                    });
                }
            },
        )
        .absolute()
        .top(px(4.))
        .bottom(px(4.))
        .right(px(4.))
        .w(px(6.))
    }
}
