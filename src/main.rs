#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod document;
mod editor;
mod files;
mod highlight;
mod icons;
mod preview;
mod search;
mod session;
mod theme;
mod transform;
mod widgets;

use eframe::egui;

fn main() -> eframe::Result<()> {
    let settings = session::load_settings();
    let files: Vec<std::path::PathBuf> = std::env::args_os()
        .skip(1)
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_file() || path.is_dir())
        .collect();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Material Notepad")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([640.0, 420.0])
            .with_icon(icons::app_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "Material Notepad",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            Box::new(app::NotepadApp::new(cc, settings, files))
        }),
    )
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "roboto".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Roboto-Regular.ttf")),
    );
    fonts.font_data.insert(
        "roboto-medium".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Roboto-Medium.ttf")),
    );
    fonts.font_data.insert(
        "roboto-mono".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/RobotoMono-Regular.ttf")),
    );
    fonts.font_data.insert(
        "roboto-mono-bold".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/RobotoMono-Bold.ttf")),
    );
    fonts.font_data.insert(
        "icons".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/MaterialSymbolsRounded.ttf")),
    );

    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, "roboto".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push("icons".to_owned());
    fonts
        .families
        .entry(egui::FontFamily::Monospace)
        .or_default()
        .insert(0, "roboto-mono".to_owned());
    fonts.families.insert(
        egui::FontFamily::Name("icons".into()),
        vec!["icons".to_owned(), "roboto".to_owned()],
    );
    fonts.families.insert(
        egui::FontFamily::Name("roboto-medium".into()),
        vec![
            "roboto-medium".to_owned(),
            "icons".to_owned(),
            "roboto".to_owned(),
        ],
    );
    ctx.set_fonts(fonts);
}
