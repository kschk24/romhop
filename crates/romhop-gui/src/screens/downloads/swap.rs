//! Two games changing places between the card and "Up next". While it runs, one layer above the card and the
//! list draws the moving games, and the real card and rows leave out what is moving. Where everything is comes
//! from the layout of the current frame, which the parts report while it is laid out.
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, FontWeight, IntoElement, Pixels, Window, canvas, div, point, prelude::*, px, size,
};
use romhop_ui_model::vm::motion::{Area, Pose, swap_step};

use crate::covers::CoverState;
use crate::theme::{text_root, theme};
use crate::widgets::cover::cover_box;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Part {
    List,
    Card,
    /// The column of the card's texts; a game's box on the card ends where it does.
    CardText,
    CardCover,
    CardName,
    CardPlatform,
    Row(i64),
    RowCover(i64),
    RowName(i64),
    RowPlatform(i64),
}

/// Where the parts were laid out last.
#[derive(Debug, Clone, Default)]
pub(super) struct Layout(Rc<RefCell<HashMap<Part, Area>>>);

impl Layout {
    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }

    /// An unseen child that reports the bounds of its parent, which must be positioned.
    pub fn measure(&self, part: Part) -> impl IntoElement + use<> {
        let layout = self.clone();
        canvas(
            move |bounds, _, _| {
                layout.0.borrow_mut().insert(part, area(bounds));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    pub fn get(&self, part: Part) -> Option<Area> {
        self.0.borrow().get(&part).copied()
    }

    pub fn card(&self) -> Option<Pose> {
        let (card, text) = (self.get(Part::Card)?, self.get(Part::CardText)?);
        Some(Pose {
            panel: Area {
                w: text.x + text.w - card.x,
                ..card
            },
            cover: self.get(Part::CardCover)?,
            name: self.get(Part::CardName)?,
            platform: self.get(Part::CardPlatform)?,
        })
    }

    pub fn row(&self, id: i64) -> Option<Pose> {
        Some(Pose {
            panel: self.get(Part::Row(id))?,
            cover: self.get(Part::RowCover(id))?,
            name: self.get(Part::RowName(id))?,
            platform: self.get(Part::RowPlatform(id))?,
        })
    }

    /// The pose of a row that is scrolled out of the list: at its upper edge (`above`) or its lower one, with
    /// the columns of any row that shows.
    pub fn edge_row(&self, above: bool) -> Option<Pose> {
        let list = self.get(Part::List)?;
        let id = self.0.borrow().keys().find_map(|part| match part {
            Part::Row(id) => Some(*id),
            _ => None,
        })?;
        let row = self.row(id)?;
        let y = if above { list.y } else { list.y + list.h - row.panel.h };
        Some(row.at(row.panel.x, y))
    }
}

pub(super) fn area(b: Bounds<Pixels>) -> Area {
    Area {
        x: b.origin.x.into(),
        y: b.origin.y.into(),
        w: b.size.width.into(),
        h: b.size.height.into(),
    }
}

/// One running swap.
pub(super) struct Swap {
    pub start: Instant,
    /// The game that rises to the card.
    pub up: i64,
    /// Where each moving game started. All but `up` go to their rows.
    pub from: HashMap<i64, Pose>,
    /// A game that left the queue: it fades out of the card.
    pub old: Option<(i64, Pose)>,
}

impl Swap {
    pub fn moves(&self, id: i64) -> bool {
        self.from.contains_key(&id)
    }
}

/// What one moving game looks like in this frame.
pub(super) struct Flight {
    pub id: i64,
    pub pose: Pose,
    pub name: String,
    pub platform: String,
    pub cover: CoverState,
    /// The name is bold, as on the card.
    pub bold: bool,
    /// Opacity of its box; 0 lets through what fades in below it.
    pub panel: f32,
    /// Opacity of the edge a row's cover has and the card's has not.
    pub edge: f32,
    /// Opacity of everything.
    pub opacity: f32,
}

/// The pose on the way from `from`; `to` is missing while the target is not laid out.
pub(super) fn pose_at(from: Pose, to: Option<Pose>, p: f32, rising: bool) -> Pose {
    swap_step(from, to.unwrap_or(from), p, rising)
}

/// The element of one flight, to be laid out at the origin of its box.
fn flight(f: Flight, cx: &App) -> AnyElement {
    let t = theme(cx);
    let at = |a: Area| {
        div()
            .absolute()
            .left(px(a.x - f.pose.panel.x))
            .top(px(a.y - f.pose.panel.y))
            .w(px(a.w))
            .h(px(a.h))
    };
    // One line, cut at the end: it never wraps on the way. A pixel more than measured, or a name that just
    // fits would be cut.
    let text = |a: Area| at(Area { w: a.w + 1., ..a }).flex().flex_col().justify_center();
    let id = f.id;
    let (mut bg, mut border) = (t.raised, t.border_strong);
    bg.a *= f.panel;
    border.a *= f.panel;
    let mut edge = t.border_strong;
    edge.a *= f.edge;
    let cover = f.pose.cover;
    text_root(div(), cx)
        .debug_selector(move || format!("swap-{id}"))
        .relative()
        .w(px(f.pose.panel.w))
        .h(px(f.pose.panel.h))
        .opacity(f.opacity)
        .child(
            at(f.pose.panel)
                .rounded(px(t.radius))
                .bg(bg)
                .border_1()
                .border_color(border),
        )
        .child(
            at(cover)
                .debug_selector(move || format!("swap-cover-{id}"))
                .child(cover_box(f.cover, cover.w, cover.h, false, &t))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(t.radius))
                        .border_1()
                        .border_color(edge),
                ),
        )
        .child(
            text(f.pose.name).child(
                div()
                    .truncate()
                    .when(f.bold, |s| s.font_weight(FontWeight::BOLD))
                    .child(f.name),
            ),
        )
        .child(
            text(f.pose.platform)
                .text_size(px(t.font_size_sm))
                .text_color(t.text_dim)
                .child(div().truncate().child(f.platform)),
        )
        .into_any_element()
}

/// The layer of the moving games. `flights` is asked after the card and the list were laid out, so it must
/// stand behind them in the element tree; they are painted in its order.
pub(super) fn layer(flights: impl FnOnce(&mut App) -> Vec<Flight> + 'static) -> impl IntoElement {
    canvas(
        move |_, window: &mut Window, cx: &mut App| {
            flights(cx)
                .into_iter()
                .map(|f| {
                    let panel = f.pose.panel;
                    let mut element = flight(f, cx);
                    let room = size(px(panel.w).into(), px(panel.h).into());
                    element.prepaint_as_root(point(px(panel.x), px(panel.y)), room, window, cx);
                    element
                })
                .collect::<Vec<_>>()
        },
        |_, elements, window, cx| {
            for mut element in elements {
                element.paint(window, cx);
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
