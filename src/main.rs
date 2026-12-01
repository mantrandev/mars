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
    gpui_kit::application().with_assets(ui::assets::MarsAssets).run(|cx| {
        gpui_kit::init(cx);
        theme::load_fonts(cx);
        theme::apply(theme::ThemeName::Ghostty, cx);
        ui::menus::install(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.), px(900.)), cx))),
            window_min_size: Some(size(px(1080.), px(640.))),
            titlebar: Some(TitlebarOptions { title: Some("Mars".into()), appears_transparent: true, traffic_light_position: Some(point(px(16.), px(15.))) }),
            app_id: Some("dev.mantran.mars".into()),
            icon: window_icon(),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| MarsApp::new(window, cx))).expect("open the Mars window");
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
}
