//! `cargo run -p romhop-gui --example widgets [light]`: every shared widget in one window.
mod page;

use gpui::{AppContext as _, WindowOptions};
use page::WidgetsPage;
use romhop_gui::theme::{Theme, load_fonts};

fn main() {
    let light = std::env::args().any(|a| a == "light");
    gpui_platform::application().run(move |cx: &mut gpui::App| {
        load_fonts(cx);
        romhop_gui::widgets::focus::bind_keys(cx);
        cx.set_global(if light { Theme::moss_light() } else { Theme::moss_dark() });
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(WidgetsPage::new))
            .expect("open window");
        cx.activate(true);
    });
}
