//! A screen which is on display only: it is painted, but the pointer goes past it to what lies behind.
use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window,
};

pub struct Inert {
    child: AnyElement,
    inert: bool,
}

/// Wraps `child`; while `inert`, nothing in it is hovered, clicked or scrolled. Keys are not covered: take the
/// focus out of it.
pub fn inert_if(inert: bool, child: impl IntoElement) -> Inert {
    Inert {
        child: child.into_any_element(),
        inert,
    }
}

impl Element for Inert {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // A hitbox is clipped to the mask it was laid out in; what is painted takes the mask of the paint.
        let nothing = self.inert.then(|| ContentMask {
            bounds: Bounds::default(),
        });
        window.with_content_mask(nothing, |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
