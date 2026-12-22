//! Screen `downloads`. Shape and rules: see `crate` docs. View-model: `romhop_ui_model::vm::downloads`.
//! Look: docs/design/screens/downloads.svg. The title and the top card stay; "Up next" and "Finished" are
//! one virtualized list of equally high rows below them.
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use gpui::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ObjectFit, Render, SharedString, UniformListScrollHandle,
    Window, div, img, prelude::*, px, relative, uniform_list,
};
use romhop_ui_model::vm::downloads::{
    Art, CLEAR, COVER_LOADING, Card, CardAction, DownloadsVm, EMPTY_TEXT, EMPTY_TITLE, FINISHED, FinishedRow,
    GO_TO_LIBRARY, MOVE_TO_TOP, NO_COVER, REMOVE, REMOVE_ALL, TITLE, TRY_AGAIN, UP_NEXT, WaitingRow,
};
use romhop_ui_model::{AppEvent, EntryId, Rom, Route};

use crate::Ui;
use crate::covers::{CoverLoader, CoverState};
use crate::screens::gallery::GalleryView;
use crate::theme::theme;
use crate::widgets::glyph::{Icon, icon, icon_stroked};
use crate::widgets::progress::progress_bar;
use crate::widgets::tooltip::{tooltip, truncated};
use crate::widgets::{Button, Scrollbar};

/// Below this window width the card is the narrow one.
const NARROW_BELOW: f32 = 1000.;
/// Every item of the list, section headers included; a row leaves 2 px below itself.
const ITEM_H: f32 = 40.;
const ROW_H: f32 = 38.;
const CARD_H: f32 = 124.;
/// Left and right of everything, inside the content panel.
const SIDE: f32 = 16.;
const GRIP_STROKE: f32 = 2.6;

/// What a click on this screen does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Card(CardAction),
    MoveToTop(EntryId),
    Remove(EntryId),
    RemoveAll,
    Retry(i64),
    Clear,
    GoToLibrary,
}

/// Element id of a card button: another action or another game is another button.
fn card_key(action: CardAction, game: Option<i64>) -> SharedString {
    format!("card-{action:?}-{game:?}").into()
}

/// The Downloads screen (Route::Downloads). Handles `Downloads`; every click is one command of
/// `services.downloads`.
pub struct DownloadsView {
    pub ui: Ui,
    vm: DownloadsVm,
    /// The gallery's loader, so a cover is loaded once.
    covers: Arc<CoverLoader>,
    scroll: UniformListScrollHandle,
    /// Rows built for the last frame.
    drawn: usize,
    /// List item under the pointer: its dim texts take the normal color. (A text color set by GPUI's
    /// hover styles does not reach text.)
    hovered: Option<usize>,
}

impl DownloadsView {
    pub fn new(ui: Ui, covers: Arc<CoverLoader>, cx: &mut Context<Self>) -> Self {
        let mut view = Self {
            ui,
            vm: DownloadsVm::new(),
            covers,
            scroll: UniformListScrollHandle::new(),
            drawn: 0,
            hovered: None,
        };
        view.refresh(cx);
        view
    }

    /// The gallery repaints when covers arrive: so does this screen.
    pub fn watch_covers(&mut self, gallery: &Entity<GalleryView>, cx: &mut Context<Self>) {
        cx.observe(gallery, |_, _, cx| cx.notify()).detach();
    }

    pub fn vm(&self) -> &DownloadsVm {
        &self.vm
    }

    /// Rows built for the last frame (tests).
    pub fn drawn_rows(&self) -> usize {
        self.drawn
    }

    pub fn on_event(&mut self, event: &AppEvent, cx: &mut Context<Self>) {
        if let AppEvent::Downloads(state) = event {
            self.vm.apply(state);
            self.load_names(cx);
            cx.notify();
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.vm.apply(&self.ui.services.downloads.state());
        self.load_names(cx);
        cx.notify();
    }

    fn load_names(&mut self, cx: &mut Context<Self>) {
        let slugs = self.vm.unnamed_platforms();
        if slugs.is_empty() {
            return;
        }
        let library = self.ui.services.library.clone();
        crate::run_bg(
            cx,
            move || {
                slugs
                    .into_iter()
                    .map(|slug| {
                        let name = library.platform_name(&slug);
                        (slug, name)
                    })
                    .collect()
            },
            |this, names, _| this.vm.set_platform_names(names),
        );
    }

    /// One click (public for tests).
    pub fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        let downloads = self.ui.services.downloads.clone();
        match action {
            Action::Card(CardAction::Pause) => downloads.pause(),
            Action::Card(CardAction::Resume) => downloads.resume(),
            Action::Card(CardAction::Cancel(id)) => downloads.cancel_current(id),
            Action::Card(CardAction::TryAgain) => downloads.retry_problem(),
            Action::Card(CardAction::OpenSettings) => self.ui.events.emit(AppEvent::Navigate(Route::Settings)),
            Action::Card(CardAction::Continue) => downloads.accept_server(),
            Action::Card(CardAction::RemoveOtherServer) => downloads.remove_other_server(),
            Action::MoveToTop(entry) => downloads.move_to_top(entry),
            Action::Remove(entry) => downloads.remove(entry),
            Action::RemoveAll => downloads.remove_waiting(),
            Action::Retry(id) => downloads.retry(id),
            Action::Clear => downloads.clear_finished(),
            Action::GoToLibrary => self.ui.events.emit(AppEvent::Navigate(Route::Library)),
        }
        self.refresh(cx);
    }

    fn hover(&mut self, ix: usize, over: bool, cx: &mut Context<Self>) {
        if over {
            self.hovered = Some(ix);
        } else if self.hovered == Some(ix) {
            self.hovered = None;
        }
        cx.notify();
    }

    fn button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id, label).on_click(cx.listener(move |this, _, _, cx| this.act(action, cx)))
    }

    /// The cover in a box, or the gallery's placeholder.
    fn cover(&self, rom: Option<&Rom>, w: f32, h: f32, radius: f32, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let state = rom.map(|rom| {
            self.covers.get(rom.id).unwrap_or_else(|| {
                self.covers.request(rom);
                CoverState::Loading
            })
        });
        let frame = div().flex_none().w(px(w)).h(px(h)).rounded(px(radius));
        match state {
            Some(CoverState::Ready(image)) => frame
                .child(
                    img(image)
                        .w(px(w))
                        .h(px(h))
                        .rounded(px(radius))
                        .object_fit(ObjectFit::Cover),
                )
                .into_any_element(),
            other => frame
                .bg(t.bg)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(t.font_size_sm))
                .text_color(t.text_dim)
                // The small covers of the rows have no room for words.
                .when(w > 60., |s| {
                    s.child(match other {
                        Some(CoverState::Loading) => COVER_LOADING,
                        _ => NO_COVER,
                    })
                })
                .into_any_element(),
        }
    }

    fn card(&self, card: &Card, narrow: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = theme(cx);
        let graph_w = if narrow { 200. } else { 380. };
        let art = match &card.art {
            Art::Cover(rom) => self.cover(rom.as_deref(), 75., 100., t.radius, cx),
            Art::Update => div()
                .w(px(75.))
                .h(px(100.))
                .rounded(px(t.radius))
                .bg(t.control)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(Icon::Update, t.accent))
                .into_any_element(),
        };
        let line = |top: f32| div().absolute().left_0().right_0().top(px(top));
        let small = |top: f32| line(top).h(px(16.)).flex().items_center().text_size(px(t.font_size_sm));
        let problem = card.problem.clone();
        let stopped = problem.is_some();
        let title = card.title.clone().map(|title| {
            line(if stopped { 8. } else { 12. })
                .h(px(16.))
                .flex()
                .items_center()
                .gap_3()
                .child(truncated("card-title", title).font_weight(FontWeight::BOLD))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(t.font_size_sm))
                        .text_color(t.text_dim)
                        .child(card.platform.clone()),
                )
        });
        let bar = card.bar.map(|fraction| {
            let label = card.title.clone().unwrap_or_default();
            line(38.).child(progress_bar("card-bar", label, fraction, 8., cx))
        });
        let status = card.line.clone().map(|text| {
            small(54.).justify_between().child(text).children(
                card.time_text(narrow)
                    .map(|time| div().text_color(t.text_dim).child(time)),
            )
        });
        let problem = problem.map(|text| {
            line(27.)
                .flex()
                .items_start()
                .gap(px(6.))
                .text_size(px(t.font_size_sm))
                .text_color(t.error)
                .child(icon(Icon::Alert, t.error))
                .child(
                    div()
                        .id("card-problem")
                        .flex_1()
                        .min_w_0()
                        .line_height(px(15.))
                        .line_clamp(4)
                        .text_ellipsis()
                        .tooltip(tooltip(text.clone()))
                        .child(text),
                )
        });
        let note = card.note.clone().map(|text| {
            line(11.)
                .id("card-note")
                .text_size(px(t.font_size_sm))
                .line_height(px(18.))
                .line_clamp(2)
                .text_ellipsis()
                .tooltip(tooltip(text.clone()))
                .child(text)
        });
        let buttons: Vec<Button> = card
            .buttons
            .iter()
            .map(|b| {
                let button = self
                    .button(card_key(b.action, card.game), b.label, Action::Card(b.action), cx)
                    .on_surface(t.raised)
                    .disabled(!b.enabled);
                match b.action {
                    CardAction::Resume => button.primary(),
                    _ => button,
                }
            })
            .collect();
        let graph = self.vm.graph(narrow);
        let dim = |top: f32| small(top).justify_between().text_color(t.text_dim);
        div()
            .relative()
            .h(px(CARD_H))
            .w_full()
            .rounded(px(t.radius))
            .bg(t.raised)
            .child(div().absolute().left(px(12.)).top(px(12.)).child(art))
            .child(
                div()
                    .absolute()
                    .left(px(103.))
                    .right(px(SIDE + graph_w + 24.))
                    .top_0()
                    .bottom_0()
                    .children(title)
                    .children(bar)
                    .children(status)
                    .children(problem)
                    .children(note)
                    .child(line(if stopped { 90. } else { 84. }).flex().gap_2().children(
                        buttons.into_iter().zip(&card.buttons).map(|(button, b)| {
                            let label = b.label;
                            div().debug_selector(move || format!("card-{label}")).child(button)
                        }),
                    )),
            )
            // The history's curve goes between the two lines.
            .child(
                div()
                    .absolute()
                    .right(px(SIDE))
                    .w(px(graph_w))
                    .top_0()
                    .bottom_0()
                    .child(
                        dim(12.).child(graph.label).child(
                            div()
                                .text_size(px(t.font_size))
                                .font_weight(FontWeight::BOLD)
                                .text_color(t.text)
                                .child(graph.now),
                        ),
                    )
                    .child(line(92.).h(px(1.)).bg(t.border))
                    .child(dim(98.).child(graph.average).child(graph.peak)),
            )
    }

    fn section(&self, title: &'static str, note: Option<String>, action: Button, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        div()
            .h(px(36.))
            .flex()
            .items_center()
            .gap_3()
            .child(div().font_weight(FontWeight::BOLD).child(title))
            .children(note.map(|n| div().text_size(px(t.font_size_sm)).text_color(t.text_dim).child(n)))
            .child(div().flex_1())
            // The label, not the button's padding, ends at the edge.
            .child(div().mr(px(-12.)).text_size(px(t.font_size_sm)).child(action.ghost()))
            .into_any_element()
    }

    fn waiting_row(&self, row: &WaitingRow, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        // The header comes before the rows.
        let item = ix + 1;
        let hovered = self.hovered == Some(item);
        let entry = row.id;
        // Named after the entry, not the place: a press must not end on whatever moved there.
        let key = |part: &str| SharedString::from(format!("{part}-{entry:?}"));
        let base = div()
            .id(key("queue-row"))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| this.hover(item, *over, cx)))
            .relative()
            .h(px(ROW_H))
            .flex()
            .items_center()
            .rounded(px(t.radius_sm))
            .hover(move |s| s.bg(t.control));
        // On the hover fill the dim color gets the normal one.
        let dim = || {
            div()
                .text_size(px(t.font_size_sm))
                .text_color(if hovered { t.text } else { t.text_dim })
        };
        let grip = div()
            .flex_none()
            .ml(px(4.5))
            .child(icon_stroked(Icon::Grip, t.text_dim, GRIP_STROKE));
        let remove = self
            .button(key("queue-remove"), REMOVE, Action::Remove(entry), cx)
            .ghost()
            .icon_only(Icon::Close);
        let top = div().flex_none().w(px(28.)).children(row.to_top.then(|| {
            self.button(key("queue-top"), MOVE_TO_TOP, Action::MoveToTop(entry), cx)
                .ghost()
                .icon_only(Icon::ToTop)
        }));
        if entry == EntryId::Update {
            return base
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(2.))
                        .h(px(34.))
                        .rounded(px(t.radius_sm))
                        .border_1()
                        .border_dashed()
                        .border_color(t.border_strong),
                )
                .child(grip)
                .child(div().flex_none().ml(px(10.5)).child(icon(Icon::Update, t.accent)))
                .child(
                    dim()
                        .flex_1()
                        .min_w_0()
                        .ml(px(15.))
                        .child(truncated(key("queue-name"), row.text.clone())),
                )
                .child(div().mr(px(2.)).child(remove))
                .into_any_element();
        }
        let cover = self.cover(self.vm.waiting_cover(row), 24., 32., t.radius_sm, cx);
        base.child(
            div()
                .flex_none()
                .w(relative(0.52))
                .flex()
                .items_center()
                .child(grip)
                .child(div().flex_none().ml(px(7.5)).child(cover))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .ml(px(10.))
                        .mr_3()
                        .child(truncated(key("queue-name"), row.text.clone())),
                ),
        )
        .child(dim().flex_1().min_w_0().truncate().child(row.platform.clone()))
        .child(dim().flex_none().mx(px(14.)).child(row.size.clone()))
        .child(top)
        .child(
            div()
                .mr(px(2.))
                .debug_selector(move || format!("remove-{entry:?}"))
                .child(remove),
        )
        .into_any_element()
    }

    /// `item` is the row's place in the whole list.
    fn finished_row(&self, row: &FinishedRow, item: usize, cx: &mut Context<Self>) -> AnyElement {
        let t = theme(cx);
        let failed = row.failed();
        let hovered = self.hovered == Some(item);
        let since = row.settled.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let key = |part: &str| SharedString::from(format!("{part}-{}-{since}", row.rom_id));
        let cover = self.cover(self.vm.finished_cover(row), 24., 32., t.radius_sm, cx);
        let (glyph, color) = if failed {
            (Icon::Alert, t.error)
        } else {
            (Icon::Check, t.ok)
        };
        let dim = || {
            div()
                .text_size(px(t.font_size_sm))
                .text_color(if hovered { t.text } else { t.text_dim })
        };
        let info = if failed {
            div().text_size(px(t.font_size_sm)).text_color(t.error)
        } else {
            dim()
        };
        let end = match &row.time {
            Some(time) => dim().flex_none().mr_2().child(time.clone()).into_any_element(),
            None => div()
                .flex_none()
                .mr_1()
                .child(self.button(key("finished-retry"), TRY_AGAIN, Action::Retry(row.rom_id), cx))
                .into_any_element(),
        };
        div()
            .id(key("finished-row"))
            .on_hover(cx.listener(move |this, over: &bool, _, cx| this.hover(item, *over, cx)))
            .h(px(ROW_H))
            .flex()
            .items_center()
            .rounded(px(t.radius_sm))
            .hover(move |s| s.bg(t.control))
            .child(div().flex_none().ml_1().child(icon(glyph, color)))
            .child(div().flex_none().ml_2().child(cover))
            .child(
                div()
                    .min_w_0()
                    .max_w(relative(0.5))
                    .ml(px(10.))
                    .child(truncated(key("finished-name"), row.name.clone())),
            )
            .child(
                info.flex_1()
                    .min_w_0()
                    .mx_4()
                    .child(truncated(key("finished-info"), row.info.clone())),
            )
            .child(end)
            .into_any_element()
    }

    /// Item `ix` of the list: the "Up next" header and rows, then those of "Finished".
    fn item(&self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let waiting = self.vm.waiting_rows();
        let finished = self.vm.finished_rows();
        let upper = if waiting.is_empty() { 0 } else { waiting.len() + 1 };
        let item = if ix < upper {
            match ix.checked_sub(1) {
                None => {
                    let all = self.button("remove-all", REMOVE_ALL, Action::RemoveAll, cx);
                    self.section(UP_NEXT, None, all, cx)
                }
                Some(i) => self.waiting_row(&waiting[i], i, cx),
            }
        } else {
            match (ix - upper).checked_sub(1) {
                None => {
                    let clear = self.button("clear-finished", CLEAR, Action::Clear, cx);
                    self.section(FINISHED, Some(self.vm.finished_counts()), clear, cx)
                }
                Some(i) => self.finished_row(&finished[i], ix, cx),
            }
        };
        div().h(px(ITEM_H)).w_full().px(px(SIDE)).child(item).into_any_element()
    }

    fn items(&self) -> usize {
        let section = |rows: usize| if rows == 0 { 0 } else { rows + 1 };
        section(self.vm.waiting_rows().len()) + section(self.vm.finished_rows().len())
    }
}

impl Render for DownloadsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx);
        let narrow = f32::from(window.viewport_size().width) < NARROW_BELOW;
        self.drawn = 0;
        let title = div()
            .flex_none()
            .h(px(40.))
            .px(px(SIDE))
            .pt(px(SIDE))
            .flex()
            .items_center()
            .gap_4()
            .child(
                div()
                    .text_size(px(t.font_size_title))
                    .font_weight(FontWeight::BOLD)
                    .child(TITLE),
            )
            .child(
                div()
                    .text_size(px(t.font_size_sm))
                    .text_color(t.text_dim)
                    .child(self.vm.header()),
            );
        let card = self.vm.card().cloned().map(|card| {
            div()
                .flex_none()
                .px(px(SIDE))
                .pt_3()
                .child(self.card(&card, narrow, cx))
        });
        let body = if self.vm.empty() {
            let go = self
                .button("go-to-library", GO_TO_LIBRARY, Action::GoToLibrary, cx)
                .primary();
            div()
                .px(px(SIDE))
                .pt(px(14.))
                .flex()
                .flex_col()
                .items_start()
                .gap_2()
                .child(div().font_weight(FontWeight::BOLD).child(EMPTY_TITLE))
                .child(div().text_color(t.text_dim).child(EMPTY_TEXT))
                .child(div().pt_1().child(go))
                .into_any_element()
        } else {
            let list = uniform_list(
                "downloads-rows",
                self.items(),
                cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                    this.drawn += range.len();
                    range.map(|ix| this.item(ix, cx)).collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.scroll)
            .size_full();
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .mt(px(if card.is_some() { 8. } else { 4. }))
                .mb_2()
                .child(list)
                .child(Scrollbar::new("downloads-scrollbar", &self.scroll))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .text_size(px(t.font_size))
            .text_color(t.text)
            .child(title)
            .children(card)
            .child(body)
    }
}
