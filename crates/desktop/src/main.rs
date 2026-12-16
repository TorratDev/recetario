mod cache;
mod state;
mod ui;

use gpui::{px, size, App, AppContext, Bounds, TaskExt, WindowBounds, WindowOptions};
use ui::RecetarioDesktopApp;

fn main() {
    gpui_platform::application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1100.0), px(760.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| RecetarioDesktopApp::new()),
        )
        .detach_and_log_err(cx);
    });
}
