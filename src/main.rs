mod backend;
mod theme;
mod ui;

use gpui_kit::*;
use std::sync::Arc;
use ui::app::MarsApp;

fn window_icon() -> Option<Arc<image::RgbaImage>> {
    image::load_from_memory_with_format(include_bytes!("../assets/icons/128x128@2x.png"), image::ImageFormat::Png)
        .ok()
        .map(|icon| Arc::new(icon.into_rgba8()))
}

fn main() {
    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| {
        gpui_kit::init(cx);
        theme::apply(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1200.), px(780.)), cx))),
            window_min_size: Some(size(px(860.), px(520.))),
            titlebar: Some(TitlebarOptions { title: Some("Mars".into()), ..Default::default() }),
            app_id: Some("dev.mantran.mars".into()),
            icon: window_icon(),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| MarsApp::new(window, cx))).expect("open the Mars window");
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}
