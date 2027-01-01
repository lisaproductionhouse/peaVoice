#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// Tên thương hiệu `peaVoice` không theo snake_case.
#![allow(non_snake_case)]

mod assets;
mod audio;
mod config;
mod engine;
mod i18n;
mod script;
mod theme;
mod ui;

use gpui_kit::*;

fn main() {
    gpui_kit::application()
        .with_assets(assets::Assets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            config::migrate_old_data();
            let settings = config::Config::load();
            i18n::set(settings.lang);
            theme::apply(settings.mode, settings.accent, cx);

            // Đóng app là tắt luôn worker, không để model nằm lại trong RAM.
            let engine = engine::Engine::default();
            let at_exit = engine.clone();
            cx.on_app_quit(move |_| {
                at_exit.cancel();
                audio::stop();
                async {}
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1180.), px(760.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(980.), px(640.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("peaVoice".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                window_decorations: Some(WindowDecorations::Client),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| ui::AppView::new(engine.clone(), window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
