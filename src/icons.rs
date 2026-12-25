#![allow(dead_code)]
// Material Symbols Rounded codepoints and embedded application artwork.

use eframe::egui;

pub const MENU: char = '\u{e5d2}';
pub const MORE_VERT: char = '\u{e5d4}';
pub const SEARCH: char = '\u{ef7a}';
pub const CLOSE: char = '\u{e5cd}';
pub const ADD: char = '\u{e145}';
pub const REMOVE: char = '\u{e15b}';
pub const CHECK: char = '\u{e668}';
pub const CHEVRON_RIGHT: char = '\u{e5cc}';
pub const EXPAND_MORE: char = '\u{e5cf}';
pub const ARROW_DOWN: char = '\u{e313}';
pub const ARROW_UP: char = '\u{e316}';
pub const ARROW_BACK: char = '\u{e5c4}';
pub const ARROW_FORWARD: char = '\u{e5c8}';
pub const FULLSCREEN: char = '\u{e5d0}';
pub const FOLDER: char = '\u{e2c7}';
pub const FOLDER_OPEN: char = '\u{e2c8}';
pub const FILE: char = '\u{e66d}';
pub const DESCRIPTION: char = '\u{e873}';
pub const ARTICLE: char = '\u{ef42}';
pub const CODE: char = '\u{e86f}';
pub const TERMINAL: char = '\u{eb8e}';
pub const SAVE: char = '\u{e161}';
pub const SAVE_AS: char = '\u{eb60}';
pub const RENAME: char = '\u{e9a2}';
pub const NEW_FOLDER: char = '\u{e2cc}';
pub const REFRESH: char = '\u{e5d5}';
pub const HISTORY: char = '\u{e8b3}';
pub const DELETE: char = '\u{e92e}';
pub const OPEN_IN_NEW: char = '\u{e89e}';
pub const NEW_FILE: char = '\u{e89c}';
pub const EDIT_NOTE: char = '\u{e745}';
pub const UNDO: char = '\u{e166}';
pub const REDO: char = '\u{e15a}';
pub const CUT: char = '\u{e14e}';
pub const COPY: char = '\u{e14d}';
pub const PASTE: char = '\u{e14f}';
pub const SELECT_ALL: char = '\u{e162}';
pub const FIND_REPLACE: char = '\u{e881}';
pub const WRAP_TEXT: char = '\u{e25b}';
pub const LIST_NUMBERED: char = '\u{e242}';
pub const INDENT_INCREASE: char = '\u{e23e}';
pub const INDENT_DECREASE: char = '\u{e23d}';
pub const COMMENT: char = '\u{e24c}';
pub const TEXT_FIELDS: char = '\u{e262}';
pub const PIN: char = '\u{f045}';
pub const DELETE_SWEEP: char = '\u{e16c}';
pub const CLEAR_ALL: char = '\u{e0b8}';
pub const DARK_MODE: char = '\u{e51c}';
pub const LIGHT_MODE: char = '\u{e518}';
pub const PALETTE: char = '\u{e40a}';
pub const SETTINGS: char = '\u{e8b8}';
pub const TUNE: char = '\u{e429}';
pub const ZOOM_IN: char = '\u{e8ff}';
pub const ZOOM_OUT: char = '\u{e900}';
pub const VISIBILITY: char = '\u{e8f4}';
pub const VISIBILITY_OFF: char = '\u{e8f5}';
pub const KEYBOARD: char = '\u{e312}';
pub const RESTART: char = '\u{f053}';
pub const STAR: char = '\u{f09a}';
pub const ERROR: char = '\u{f8b6}';
pub const WARNING: char = '\u{f083}';
pub const INFO: char = '\u{e88e}';
pub const CHECK_CIRCLE: char = '\u{f0be}';
pub const SEARCH_OFF: char = '\u{ea76}';
pub const SYNC: char = '\u{e627}';
pub const DOT: char = '\u{e061}';

const APP_PNG: &[u8] = include_bytes!("../assets/icons/ui/app.png");
const FILE_PNGS: [(&str, &[u8]); 7] = [
    ("txt", include_bytes!("../assets/icons/ui/txt.png")),
    ("cfg", include_bytes!("../assets/icons/ui/cfg.png")),
    ("json", include_bytes!("../assets/icons/ui/json.png")),
    ("md", include_bytes!("../assets/icons/ui/md.png")),
    ("ini", include_bytes!("../assets/icons/ui/ini.png")),
    ("log", include_bytes!("../assets/icons/ui/log.png")),
    ("csv", include_bytes!("../assets/icons/ui/csv.png")),
];

pub fn app_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(APP_PNG).expect("embedded application icon is a PNG")
}

pub fn app_texture(ctx: &egui::Context) -> egui::TextureId {
    texture(ctx, "app", APP_PNG)
}

pub fn file_texture(ctx: &egui::Context, name: &str) -> Option<egui::TextureId> {
    let extension = std::path::Path::new(name).extension()?.to_str()?;
    let (kind, png) = FILE_PNGS
        .iter()
        .find(|(kind, _)| kind.eq_ignore_ascii_case(extension))?;
    Some(texture(ctx, kind, png))
}

fn texture(ctx: &egui::Context, kind: &'static str, png: &[u8]) -> egui::TextureId {
    let key = egui::Id::new(("material-notepad-icon", kind));
    if let Some(texture) = ctx.data_mut(|data| data.get_temp::<egui::TextureHandle>(key)) {
        return texture.id();
    }
    let icon = eframe::icon_data::from_png_bytes(png).expect("embedded file icon is a PNG");
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    let texture = ctx.load_texture(kind, image, egui::TextureOptions::LINEAR);
    let id = texture.id();
    ctx.data_mut(|data| data.insert_temp(key, texture));
    id
}
