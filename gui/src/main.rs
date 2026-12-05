//! BAS Workbench — a GPUI Kit desktop workbench for the native `bas-engine`.

mod engine;
mod module_host;
mod online;
mod palette;
mod workbench;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

use workbench::Workbench;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            palette::install(cx);

            let bounds = Bounds::new(point(px(48.0), px(32.0)), size(px(1440.0), px(900.0)));
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("BAS 在线工作台".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1120.0), px(720.0))),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| Workbench::new(window, cx))
            })
            .expect("failed to open BAS Workbench window");
        });
}
