//! Push button (spec §4.2).
use gpui::{
    App, BoxShadow, ClickEvent, ElementId, FocusHandle, FontWeight, IntoElement, RenderOnce, Rgba, Role, SharedString,
    Window, div, point, prelude::*, px,
};

use super::focus::ring;
use super::glyph::{self, Icon, Status, icon};
use super::tooltip::tooltip;
use crate::theme::theme;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonKind {
    /// At most one per surface.
    Primary,
    #[default]
    Secondary,
    /// Deletes files.
    Danger,
    /// Low emphasis ("Later", "Select all").
    Ghost,
    /// A quiet way into something destructive: a ghost with `error` text.
    GhostDanger,
}

pub(crate) type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// `Button::new(id, label).primary().on_click(cx.listener(..))`. A disabled button is not a tab
/// stop and ignores clicks.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    kind: ButtonKind,
    disabled: bool,
    width: Option<f32>,
    surface: Option<Rgba>,
    icon: Option<Icon>,
    icon_only: bool,
    status: Option<Status>,
    tooltip: Option<SharedString>,
    focus: Option<FocusHandle>,
    skip_tab: bool,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: ButtonKind::Secondary,
            disabled: false,
            width: None,
            surface: None,
            icon: None,
            icon_only: false,
            status: None,
            tooltip: None,
            focus: None,
            skip_tab: false,
            on_click: None,
        }
    }

    pub fn kind(mut self, kind: ButtonKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn primary(self) -> Self {
        self.kind(ButtonKind::Primary)
    }

    pub fn danger(self) -> Self {
        self.kind(ButtonKind::Danger)
    }

    pub fn ghost(self) -> Self {
        self.kind(ButtonKind::Ghost)
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Fixed width; the label is centered.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }

    /// The color behind the button when it is not `panel` (dialogs: `raised`).
    pub fn on_surface(mut self, surface: Rgba) -> Self {
        self.surface = Some(surface);
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// A square button that shows only this icon; the label is its tooltip and accessible name.
    pub fn icon_only(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self.icon_only = true;
        self
    }

    /// A status glyph before the label.
    pub fn status(mut self, status: Status) -> Self {
        self.status = Some(status);
        self
    }

    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    /// A handle of the caller's, to focus this button from code.
    pub fn focus_handle(mut self, focus: &FocusHandle) -> Self {
        self.focus = Some(focus.clone().tab_stop(true));
        self
    }

    /// For the pointer only: keys reach the action another way, as in a list that is one tab stop.
    pub fn skip_tab(mut self) -> Self {
        self.skip_tab = true;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = theme(cx);
        let surface = self.surface.unwrap_or(t.panel);
        // A ghost has no fill of its own, but needs an opaque one for the focus ring.
        let (fill, hover, fg) = match self.kind {
            ButtonKind::Primary => (t.accent, t.accent_hover, t.on_accent),
            ButtonKind::Secondary => (t.control, t.control_hover, t.text),
            ButtonKind::Danger => (t.error, t.error_hover, t.on_error),
            ButtonKind::Ghost => (surface, t.control, t.text),
            ButtonKind::GhostDanger => (surface, t.control, t.error),
        };
        let bold = matches!(self.kind, ButtonKind::Primary | ButtonKind::Danger);
        let fg = if self.disabled { t.text_dim } else { fg };
        // A bare icon is quieter than a label, and stands on rows that already use `control` for hover.
        let bare = self.icon_only && self.kind == ButtonKind::Ghost;
        let (hover, fg) = if bare {
            (t.control_hover, t.text_dim)
        } else {
            (hover, fg)
        };
        let tip = self.tooltip.or_else(|| self.icon_only.then(|| self.label.clone()));
        let base = div()
            .id(self.id)
            .flex_none()
            .h(px(28.))
            // 12 px of padding, one of them the border.
            .map(|s| if self.icon_only { s.w(px(28.)) } else { s.px(px(11.)) })
            .flex()
            .items_center()
            .justify_center()
            .gap_1()
            .rounded(px(t.radius_sm))
            .border_1()
            .whitespace_nowrap()
            .text_color(fg)
            .when(bold, |s| s.font_weight(FontWeight::BOLD))
            .when_some(self.width, |s, w| s.w(px(w)))
            .when_some(tip, |s, text| s.tooltip(tooltip(text)))
            .role(Role::Button)
            .aria_label(self.label.clone())
            .children(self.icon.map(|i| icon(i, fg)))
            .children(self.status.map(|s| div().mr_1().child(glyph::status(s, &t))))
            .children((!self.icon_only).then_some(self.label));
        if self.disabled {
            return base.border_color(t.border);
        }
        let pressed = BoxShadow {
            color: t.border_strong.into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(2.),
            inset: true,
        };
        // A bare icon lets its row's fill show; the focus ring needs an opaque one under it.
        base.when(!bare, |s| s.bg(fill).border_color(fill))
            .when(bare, |s| s.border_color(surface.alpha(0.)))
            .cursor_pointer()
            .when(!self.skip_tab, |s| s.tab_index(0))
            .when_some(self.focus, |s, f| s.track_focus(&f))
            .hover(move |s| s.bg(hover).border_color(hover))
            .active(move |s| s.bg(hover).border_color(hover).shadow(vec![pressed]))
            .focus_visible(move |s| {
                let s = if bare { s.bg(surface) } else { s };
                s.shadow(ring(&t, surface))
            })
            .when_some(self.on_click, |s, f| s.on_click(f))
    }
}
