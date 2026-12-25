use super::panels::truncate;
use super::*;

impl NotepadApp {
    pub(super) fn open_menu(&mut self, kind: MenuKind, anchor: Rect, ui: &egui::Ui) {
        self.menu = Some(kind);
        self.anchor_rect = anchor;
        self.menu_pos = anchor.left_bottom();
        ui.ctx().request_repaint();
    }

    pub(super) fn menus(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.menu else {
            return;
        };
        let theme = self.theme.clone();
        let s = theme.scheme;
        let screen = ctx.screen_rect();
        let mut chosen: Option<Action> = None;
        let mut chosen_encoding: Option<Encoding> = None;
        let mut chosen_eol: Option<Eol> = None;
        let mut chosen_language: Option<Language> = None;
        let mut chosen_recent: Option<PathBuf> = None;
        let mut chosen_tab = None;
        let mut close = false;
        let width = if kind == MenuKind::Language {
            260.0
        } else {
            300.0
        };
        // End the menu on a row boundary so a scrolled menu never shows half a row.
        let available = (screen.height() - 120.0).max(240.0);
        let rows = ((available - 16.0) / 38.0).floor().max(4.0);
        let max_height = rows * 38.0 + 12.0;
        let x = self.menu_pos.x.min(screen.right() - width - 8.0).max(8.0);
        let position = if self.menu_pos.y > screen.bottom() - 60.0 {
            Pos2::new(x, self.menu_pos.y - 8.0)
        } else {
            Pos2::new(
                x,
                self.menu_pos
                    .y
                    .min(screen.bottom() - max_height - 8.0)
                    .max(8.0),
            )
        };
        let pivot = if self.menu_pos.y > screen.bottom() - 60.0 {
            Align2::LEFT_BOTTOM
        } else {
            Align2::LEFT_TOP
        };
        let area = egui::Area::new(Id::new("app-menu"))
            .order(Order::Foreground)
            .fixed_pos(position)
            .pivot(pivot)
            .show(ctx, |ui| {
                Frame::none()
                    .fill(s.surface_container)
                    .rounding(widgets::RADIUS_MEDIUM + 4.0)
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 8.0),
                        blur: 26.0,
                        spread: 0.0,
                        color: s.shadow_color(self.theme.dark),
                    })
                    .inner_margin(Margin::same(6.0))
                    .show(ui, |ui| {
                        ui.set_width(width - 12.0);
                        match kind {
                            MenuKind::ViewOptions => {
                                let dark = self.settings.dark_mode;
                                if menu_row(
                                    ui,
                                    &theme,
                                    Some(if dark {
                                        crate::icons::LIGHT_MODE
                                    } else {
                                        crate::icons::DARK_MODE
                                    }),
                                    if dark { "Light theme" } else { "Dark theme" },
                                    None,
                                ) {
                                    chosen = Some(Action::ToggleTheme);
                                }
                                if menu_row_checked(
                                    ui,
                                    &theme,
                                    "Always on top",
                                    self.settings.always_on_top,
                                ) {
                                    chosen = Some(Action::ToggleAlwaysOnTop);
                                }
                                if menu_row(
                                    ui,
                                    &theme,
                                    Some(crate::icons::SETTINGS),
                                    "Preferences…",
                                    Some("Ctrl+,"),
                                ) {
                                    chosen = Some(Action::Settings);
                                }
                            }
                            MenuKind::Tabs => {
                                menu_section(ui, &theme, "Open tabs");
                                ScrollArea::vertical()
                                    .id_source("open-tabs-menu")
                                    .max_height(max_height - 40.0)
                                    .show(ui, |ui| {
                                        for (index, doc) in self.docs.iter().enumerate() {
                                            let label = if doc.is_dirty() {
                                                format!("{} •", doc.title)
                                            } else {
                                                doc.title.clone()
                                            };
                                            if menu_row_checked(
                                                ui,
                                                &theme,
                                                &truncate(&label, 32),
                                                self.active == index,
                                            ) {
                                                chosen_tab = Some(index);
                                            }
                                        }
                                    });
                            }
                            MenuKind::Main => {
                                let recent = self.settings.recent.clone();
                                egui::ScrollArea::vertical()
                                    .id_source("main-menu-scroll")
                                    .max_height(max_height - 12.0)
                                    .show(ui, |ui| {
                                        menu_section(ui, &theme, "File");
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::NEW_FILE),
                                            "New",
                                            Some("Ctrl+N"),
                                        ) {
                                            chosen = Some(Action::New);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::FOLDER_OPEN),
                                            "Open...",
                                            Some("Ctrl+O"),
                                        ) {
                                            chosen = Some(Action::Open);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::FOLDER),
                                            "Open folder...",
                                            None,
                                        ) {
                                            chosen = Some(Action::OpenFolder);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::SAVE),
                                            "Save",
                                            Some("Ctrl+S"),
                                        ) {
                                            chosen = Some(Action::Save);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::SAVE_AS),
                                            "Save as...",
                                            Some("Ctrl+Shift+S"),
                                        ) {
                                            chosen = Some(Action::SaveAs);
                                        }
                                        menu_divider(ui, &theme);
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::RESTART),
                                            "Reload from disk",
                                            None,
                                        ) {
                                            chosen = Some(Action::Reload);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::CLOSE),
                                            "Close tab",
                                            Some("Ctrl+W"),
                                        ) {
                                            chosen = Some(Action::CloseTab);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::CLEAR_ALL),
                                            "Close all",
                                            Some("Ctrl+Shift+W"),
                                        ) {
                                            chosen = Some(Action::CloseAll);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::HISTORY),
                                            "Reopen closed tab",
                                            Some("Ctrl+Shift+T"),
                                        ) {
                                            chosen = Some(Action::ReopenClosedTab);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::TERMINAL),
                                            "Exit",
                                            None,
                                        ) {
                                            chosen = Some(Action::Exit);
                                        }
                                        if !recent.is_empty() {
                                            menu_divider(ui, &theme);
                                            menu_section(ui, &theme, "Recent");
                                            for path in recent.into_iter().take(4) {
                                                let name = Path::new(&path)
                                                    .file_name()
                                                    .map(|n| n.to_string_lossy().into_owned())
                                                    .unwrap_or(path.clone());
                                                if menu_row(
                                                    ui,
                                                    &theme,
                                                    Some(crate::icons::HISTORY),
                                                    &name,
                                                    None,
                                                ) {
                                                    chosen_recent = Some(PathBuf::from(path));
                                                }
                                            }
                                        }
                                        menu_divider(ui, &theme);
                                        menu_section(ui, &theme, "Edit");
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::UNDO),
                                            "Undo",
                                            Some("Ctrl+Z"),
                                        ) {
                                            chosen = Some(Action::Undo);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::REDO),
                                            "Redo",
                                            Some("Ctrl+Y"),
                                        ) {
                                            chosen = Some(Action::Redo);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::COPY),
                                            "Duplicate line",
                                            Some("Ctrl+D"),
                                        ) {
                                            chosen = Some(Action::DuplicateLine);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::DELETE),
                                            "Delete line",
                                            Some("Ctrl+Shift+K"),
                                        ) {
                                            chosen = Some(Action::DeleteLine);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::COMMENT),
                                            "Toggle comment",
                                            Some("Ctrl+/"),
                                        ) {
                                            chosen = Some(Action::ToggleComment);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::SELECT_ALL),
                                            "Select all",
                                            Some("Ctrl+A"),
                                        ) {
                                            chosen = Some(Action::SelectAll);
                                        }
                                        menu_divider(ui, &theme);
                                        menu_section(ui, &theme, "Search");
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::SEARCH),
                                            "Find...",
                                            Some("Ctrl+F"),
                                        ) {
                                            chosen = Some(Action::Find);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::FIND_REPLACE),
                                            "Replace...",
                                            Some("Ctrl+H"),
                                        ) {
                                            chosen = Some(Action::Replace);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::PIN),
                                            "Go to line...",
                                            Some("Ctrl+G"),
                                        ) {
                                            chosen = Some(Action::GoToLine);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::SEARCH),
                                            "Find in files",
                                            Some("Ctrl+Shift+F"),
                                        ) {
                                            chosen = Some(Action::FindInFiles);
                                        }
                                        menu_divider(ui, &theme);
                                        menu_section(ui, &theme, "Transform & Tools");
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::TERMINAL),
                                            "Command palette...",
                                            Some("Ctrl+Shift+P"),
                                        ) {
                                            chosen = Some(Action::CommandPalette);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::CODE),
                                            "Format JSON",
                                            None,
                                        ) {
                                            chosen = Some(Action::FormatJson);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::TEXT_FIELDS),
                                            "Sort lines (A-Z)",
                                            None,
                                        ) {
                                            chosen = Some(Action::SortLinesAsc);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::DELETE_SWEEP),
                                            "Remove duplicate lines",
                                            None,
                                        ) {
                                            chosen = Some(Action::RemoveDuplicateLines);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::VISIBILITY),
                                            "Compare tabs...",
                                            None,
                                        ) {
                                            chosen = Some(Action::CompareTabs);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::INFO),
                                            "Document statistics...",
                                            None,
                                        ) {
                                            chosen = Some(Action::ShowStats);
                                        }
                                        menu_divider(ui, &theme);
                                        menu_section(ui, &theme, "View");
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::FULLSCREEN),
                                            "Zen mode",
                                            Some("F11"),
                                        ) {
                                            chosen = Some(Action::ToggleZenMode);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::PIN),
                                            "Always on top",
                                            None,
                                        ) {
                                            chosen = Some(Action::ToggleAlwaysOnTop);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::WRAP_TEXT),
                                            "Word wrap",
                                            Some("Alt+Z"),
                                        ) {
                                            chosen = Some(Action::ToggleWrap);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::LIST_NUMBERED),
                                            "Line numbers",
                                            None,
                                        ) {
                                            chosen = Some(Action::ToggleLineNumbers);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::ZOOM_IN),
                                            "Zoom in",
                                            Some("Ctrl++"),
                                        ) {
                                            chosen = Some(Action::ZoomIn);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::ZOOM_OUT),
                                            "Zoom out",
                                            Some("Ctrl+-"),
                                        ) {
                                            chosen = Some(Action::ZoomOut);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::RESTART),
                                            "Reset zoom",
                                            Some("Ctrl+0"),
                                        ) {
                                            chosen = Some(Action::ZoomReset);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::PALETTE),
                                            "Preferences...",
                                            None,
                                        ) {
                                            chosen = Some(Action::Settings);
                                        }
                                        menu_divider(ui, &theme);
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::KEYBOARD),
                                            "Keyboard shortcuts",
                                            Some("F1"),
                                        ) {
                                            chosen = Some(Action::Shortcuts);
                                        }
                                        if menu_row(
                                            ui,
                                            &theme,
                                            Some(crate::icons::INFO),
                                            "About",
                                            None,
                                        ) {
                                            chosen = Some(Action::About);
                                        }
                                    });
                            }
                            MenuKind::Encoding => {
                                menu_section(ui, &theme, "Encoding");
                                for encoding in Encoding::all() {
                                    let selected =
                                        self.active_doc().map(|d| d.encoding) == Some(encoding);
                                    if menu_row_checked(ui, &theme, encoding.label(), selected) {
                                        chosen_encoding = Some(encoding);
                                    }
                                }
                            }
                            MenuKind::Eol => {
                                menu_section(ui, &theme, "Line endings");
                                for eol in Eol::all() {
                                    let selected = self.active_doc().map(|d| d.eol) == Some(eol);
                                    if menu_row_checked(ui, &theme, eol.label(), selected) {
                                        chosen_eol = Some(eol);
                                    }
                                }
                            }
                            MenuKind::Language => {
                                menu_section(ui, &theme, "Language");
                                ScrollArea::vertical()
                                    .id_source("language-menu")
                                    .max_height(360.0)
                                    .show(ui, |ui| {
                                        for language in Language::ALL {
                                            let selected = self.active_doc().map(|d| d.language)
                                                == Some(language);
                                            if menu_row_checked(
                                                ui,
                                                &theme,
                                                language.name(),
                                                selected,
                                            ) {
                                                chosen_language = Some(language);
                                            }
                                        }
                                    });
                            }
                            MenuKind::Tab => {
                                let idx = self.menu_tab;
                                let pinned = self.docs.get(idx).map(|d| d.pinned).unwrap_or(false);
                                menu_section(ui, &theme, "Tab");
                                if menu_row(
                                    ui,
                                    &theme,
                                    Some(crate::icons::PIN),
                                    if pinned { "Unpin tab" } else { "Pin tab" },
                                    None,
                                ) {
                                    self.menu = None;
                                    self.toggle_pin_tab(idx);
                                } else if idx != self.active
                                    && menu_row(
                                        ui,
                                        &theme,
                                        Some(crate::icons::VISIBILITY),
                                        "Compare with active tab",
                                        None,
                                    )
                                {
                                    self.diff_pair = Some((self.active, idx));
                                    self.menu = None;
                                } else if !pinned
                                    && menu_row(
                                        ui,
                                        &theme,
                                        Some(crate::icons::CLOSE),
                                        "Close tab",
                                        None,
                                    )
                                {
                                    self.menu = None;
                                    self.close_tab(idx);
                                } else if self.docs.len() > 1
                                    && menu_row(
                                        ui,
                                        &theme,
                                        Some(crate::icons::CLEAR_ALL),
                                        "Close other tabs",
                                        None,
                                    )
                                {
                                    self.menu = None;
                                    self.close_others(idx);
                                }
                            }
                        }
                    });
            });
        self.menu_rect = area.response.rect;
        let anchor = self.anchor_rect;
        if ctx.input(|i| i.pointer.any_click()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !self.menu_rect.contains(pos) && !anchor.contains(pos) {
                    close = true;
                }
            }
        }
        if close {
            self.menu = None;
        }
        if let Some(encoding) = chosen_encoding {
            if let Some(doc) = self.active_doc_mut() {
                if doc.encoding != encoding {
                    doc.encoding = encoding;
                    if encoding != Encoding::Utf8 && doc.eol == Eol::Cr {
                        doc.eol = Eol::Lf;
                    }
                    doc.edited();
                    self.session_dirty = true;
                }
            }
            self.menu = None;
        }
        if let Some(eol) = chosen_eol {
            if let Some(doc) = self.active_doc_mut() {
                if doc.eol != eol {
                    doc.eol = eol;
                    doc.edited();
                    self.session_dirty = true;
                }
            }
            self.menu = None;
        }
        if let Some(language) = chosen_language {
            if let Some(doc) = self.active_doc_mut() {
                doc.language = language;
            }
            self.menu = None;
        }
        if let Some(path) = chosen_recent {
            self.open_path(path);
            self.menu = None;
        }
        if let Some(index) = chosen_tab {
            self.active = index;
            self.session_dirty = true;
            self.menu = None;
        }
        if let Some(action) = chosen {
            self.menu = None;
            self.do_action(action, ctx);
        }
    }

    // --------------------------------------------------------------- dialogs
}

fn menu_section(ui: &mut egui::Ui, theme: &Theme, label: &str) {
    ui.add_space(4.0);
    ui.label(
        RichText::new(label)
            .font(theme.type_scale.label_small.clone())
            .color(theme.scheme.primary),
    );
}

fn menu_divider(ui: &mut egui::Ui, theme: &Theme) {
    ui.add_space(2.0);
    widgets::divider(ui, theme);
    ui.add_space(2.0);
}

fn menu_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    icon: Option<char>,
    label: &str,
    shortcut: Option<&str>,
) -> bool {
    widgets::menu_item(ui, theme, icon, label, shortcut, true).clicked()
}

pub(super) fn menu_row_checked(
    ui: &mut egui::Ui,
    theme: &Theme,
    label: &str,
    selected: bool,
) -> bool {
    let response = widgets::menu_item(
        ui,
        theme,
        if selected {
            Some(crate::icons::CHECK)
        } else {
            None
        },
        label,
        None,
        true,
    );
    response.clicked()
}
