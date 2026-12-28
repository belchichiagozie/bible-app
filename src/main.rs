#![cfg_attr(windows, windows_subsystem = "windows")]

use eframe::egui::ViewportBuilder;

fn main() -> eframe::Result {
    study_bible::store::adopt_old_data();
    let mut window = ViewportBuilder::default()
        .with_title(study_bible::TITLE)
        .with_app_id("org.personal.studybible")
        .with_inner_size([1200.0, 820.0])
        .with_min_inner_size([360.0, 500.0]);
    if !cfg!(target_os = "macos") {
        // The Mac takes its icon from the bundle.
        let icon = eframe::icon_data::from_png_bytes(include_bytes!("../packaging/icon-128.png"));
        window = window.with_icon(icon.expect("icon"));
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport: window, ..Default::default() };
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.viewport = study_bible::windows::hidden_window();
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_default_menu(false); // `menu` makes a fuller one
        }));
    }
    eframe::run_native(
        study_bible::TITLE,
        options,
        Box::new(|cc| {
            #[cfg(target_os = "macos")]
            return Ok(Box::new(study_bible::windows::Windows::new(&cc.egui_ctx)?));
            #[cfg(not(target_os = "macos"))]
            Ok(Box::new(study_bible::app::App::new(&cc.egui_ctx)))
        }),
    )
}
