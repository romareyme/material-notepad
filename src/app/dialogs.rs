use super::menus::menu_row_checked;
use super::*;

impl NotepadApp {
    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let theme = self.theme.clone();
        let s = theme.scheme;
        let screen = ctx.screen_rect();
        egui::Area::new(Id::new("scrim"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_black_alpha(110));
            });

        let mut close = false;
        let mut confirm: Option<(usize, bool)> = None;
        match &mut dialog {
            Dialog::Settings { draft } => {
                let mut apply = false;
                centered_area(ctx, 560.0, |ui| {
                    dialog_header(ui, &theme, "Preferences", Some(crate::icons::TUNE));
                    ui.add_space(10.0);
                    settings_ui(ui, &theme, draft);
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        if widgets::outlined_button(ui, &theme, "Cancel").clicked() {
                            close = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::filled_button(ui, &theme, "Save preferences", None)
                                .clicked()
                            {
                                apply = true;
                            }
                        });
                    });
                });
                if apply {
                    self.settings = draft.clone();
                    self.settings.sanitize();
                    let _ = session::save_settings(&self.settings);
                    close = true;
                }
            }
            Dialog::About => {
                centered_area(ctx, 460.0, |ui| {
                    ui.vertical_centered(|ui| {
                        widgets::logo(ui, 64.0);
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new("Material Notepad")
                                .font(theme.type_scale.headline_small.clone())
                                .color(s.on_surface),
                        );
                        ui.label(
                            RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION"), " - Rust"))
                                .font(theme.type_scale.label_large.clone())
                                .color(s.primary),
                        );
                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "A text editor written in Rust with a Material Design 3 interface, forked from \
                                 Notepad Next. Tabs, syntax highlighting, find and replace, find in files, \
                                 session restore and dynamic colour from a seed palette.",
                            )
                            .font(theme.type_scale.body_medium.clone())
                            .color(s.on_surface_variant),
                        );
                        ui.add_space(8.0);
                        widgets::caption(
                            ui,
                            &theme,
                            "Based on Notepad Next, (c) its contributors, GPL-3.0",
                            s.outline,
                        );
                        ui.add_space(16.0);
                        if widgets::filled_button(ui, &theme, "Close", None).clicked() {
                            close = true;
                        }
                    });
                });
            }
            Dialog::Shortcuts => {
                centered_area(ctx, 560.0, |ui| {
                    dialog_header(
                        ui,
                        &theme,
                        "Keyboard shortcuts",
                        Some(crate::icons::KEYBOARD),
                    );
                    ui.add_space(8.0);
                    let shortcuts = [
                        ("New / Open / Save", "Ctrl+N / Ctrl+O / Ctrl+S"),
                        ("Save as", "Ctrl+Shift+S"),
                        ("Close tab / all", "Ctrl+W / Ctrl+Shift+W"),
                        ("Reopen closed tab", "Ctrl+Shift+T"),
                        ("Next / previous tab", "Ctrl+Tab / Ctrl+Shift+Tab"),
                        ("Find / replace", "Ctrl+F / Ctrl+H"),
                        ("Find next / previous", "F3 / Shift+F3"),
                        ("Go to line", "Ctrl+G"),
                        ("Undo / redo", "Ctrl+Z / Ctrl+Y"),
                        ("Duplicate / delete line", "Ctrl+D / Ctrl+Shift+K"),
                        ("Move line", "Alt+Up / Alt+Down"),
                        ("Toggle comment", "Ctrl+/"),
                        ("Select all occurrences", "Ctrl+Shift+L"),
                        ("Add cursor above / below", "Ctrl+Alt+Up / Down"),
                        ("Command palette", "Ctrl+Shift+P"),
                        ("Zen mode", "F11"),
                        ("Word wrap", "Alt+Z"),
                        ("Zoom in / out / reset", "Ctrl++ / Ctrl+- / Ctrl+0"),
                        ("Find in files", "Ctrl+Shift+F"),
                        ("Preferences", "Ctrl+,"),
                    ];
                    egui::ScrollArea::vertical()
                        .id_source("shortcuts-scroll")
                        .max_height(376.0)
                        .show(ui, |ui| {
                            for (label, keys) in shortcuts {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(label)
                                            .font(theme.type_scale.body_medium.clone())
                                            .color(s.on_surface),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        widgets::caption(ui, &theme, keys, s.primary);
                                    });
                                });
                            }
                        });
                    ui.add_space(14.0);
                    if widgets::filled_button(ui, &theme, "Close", None).clicked() {
                        close = true;
                    }
                });
            }
            Dialog::GoToLine { value } => {
                let id = Id::new("goto-line-field");
                let mut submit = false;
                centered_area(ctx, 380.0, |ui| {
                    dialog_header(ui, &theme, "Go to line", Some(crate::icons::PIN));
                    ui.add_space(10.0);
                    let response = widgets::text_field(ui, &theme, id, value, "Line number", 300.0);
                    response.request_focus();
                    if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        submit = true;
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if widgets::outlined_button(ui, &theme, "Cancel").clicked() {
                            close = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::filled_button(ui, &theme, "Go", None).clicked() {
                                submit = true;
                            }
                        });
                    });
                });
                if submit {
                    if let Ok(line) = value.trim().parse::<usize>() {
                        if let Some(doc) = self.active_doc_mut() {
                            let line = line.clamp(1, doc.line_count());
                            editor::goto_line(doc, line);
                        }
                    }
                    close = true;
                }
            }
            Dialog::ConfirmClose { index } => {
                let title = self
                    .docs
                    .get(*index)
                    .map(|d| d.title.clone())
                    .unwrap_or_else(|| "document".to_owned());
                centered_area(ctx, 440.0, |ui| {
                    dialog_header(ui, &theme, "Unsaved changes", Some(crate::icons::WARNING));
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!(
                            "\"{title}\" has changes that are not saved. Save them before closing?"
                        ))
                        .font(theme.type_scale.body_medium.clone())
                        .color(s.on_surface_variant),
                    );
                    ui.add_space(18.0);
                    ui.horizontal(|ui| {
                        if widgets::text_button(ui, &theme, "Cancel").clicked() {
                            close = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::filled_button(ui, &theme, "Save", None).clicked() {
                                confirm = Some((*index, true));
                            }
                            if widgets::tonal_button(ui, &theme, "Discard", None).clicked() {
                                confirm = Some((*index, false));
                            }
                        });
                    });
                });
            }
            Dialog::Error { title, message } => {
                let title = title.clone();
                let message = message.clone();
                centered_area(ctx, 460.0, |ui| {
                    dialog_header(ui, &theme, &title, Some(crate::icons::ERROR));
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(message)
                            .font(theme.type_scale.body_medium.clone())
                            .color(s.on_surface_variant),
                    );
                    ui.add_space(16.0);
                    if widgets::filled_button(ui, &theme, "OK", None).clicked() {
                        close = true;
                    }
                });
            }
            Dialog::CommandPalette {
                query,
                selected,
                focus,
            } => {
                let mut run_action: Option<Action> = None;
                let mut switch_tab: Option<usize> = None;
                let mut set_lang: Option<Language> = None;

                enum PaletteItem {
                    Act(&'static str, &'static str, Action),
                    Tab(usize, String),
                    Lang(Language),
                }

                let q = query.trim().to_lowercase();
                let mut items: Vec<PaletteItem> = Vec::new();
                for (label, shortcut, act) in palette_commands() {
                    if q.is_empty()
                        || label.to_lowercase().contains(&q)
                        || shortcut.to_lowercase().contains(&q)
                    {
                        items.push(PaletteItem::Act(label, shortcut, act));
                    }
                }
                for (i, d) in self.docs.iter().enumerate() {
                    let label = format!("Tab: {}", d.title);
                    if !q.is_empty() && label.to_lowercase().contains(&q) {
                        items.push(PaletteItem::Tab(i, label));
                    }
                }
                for lang in Language::ALL {
                    let label = format!("Language: {}", lang.name());
                    if !q.is_empty() && label.to_lowercase().contains(&q) {
                        items.push(PaletteItem::Lang(lang));
                    }
                }

                if items.is_empty() {
                    *selected = 0;
                } else {
                    *selected = (*selected).min(items.len() - 1);
                }
                if ctx.input(|i| i.key_pressed(Key::ArrowDown)) && !items.is_empty() {
                    *selected = (*selected + 1) % items.len();
                }
                if ctx.input(|i| i.key_pressed(Key::ArrowUp)) && !items.is_empty() {
                    *selected = (*selected + items.len() - 1) % items.len();
                }
                let enter = ctx.input(|i| i.key_pressed(Key::Enter));

                centered_area(ctx, 560.0, |ui| {
                    let id = Id::new("command-palette-input");
                    let resp = widgets::text_field(
                        ui,
                        &theme,
                        id,
                        query,
                        "Type a command, tab, or language...",
                        512.0,
                    );
                    if *focus {
                        resp.request_focus();
                        *focus = false;
                    }
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_source("command-palette-list")
                        .max_height(320.0)
                        .show(ui, |ui| {
                            if items.is_empty() {
                                widgets::caption(ui, &theme, "No matching commands", s.outline);
                            }
                            for (idx, item) in items.iter().enumerate().take(40) {
                                let (label, shortcut) = match item {
                                    PaletteItem::Act(l, sc, _) => (*l, *sc),
                                    PaletteItem::Tab(_, l) => (l.as_str(), "Switch tab"),
                                    PaletteItem::Lang(lang) => (lang.name(), "Set language"),
                                };
                                let is_sel = idx == *selected;
                                let (rect, r) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 34.0),
                                    Sense::click(),
                                );
                                if is_sel || r.hovered() {
                                    ui.painter().rect_filled(
                                        rect,
                                        widgets::RADIUS_SMALL,
                                        if is_sel {
                                            s.secondary_container
                                        } else {
                                            s.state_layer(s.primary, 18)
                                        },
                                    );
                                }
                                ui.painter().text(
                                    Pos2::new(rect.left() + 10.0, rect.center().y),
                                    Align2::LEFT_CENTER,
                                    label,
                                    theme.type_scale.body_medium.clone(),
                                    if is_sel {
                                        s.on_secondary_container
                                    } else {
                                        s.on_surface
                                    },
                                );
                                if !shortcut.is_empty() {
                                    ui.painter().text(
                                        Pos2::new(rect.right() - 10.0, rect.center().y),
                                        Align2::RIGHT_CENTER,
                                        shortcut,
                                        theme.type_scale.label_small.clone(),
                                        s.primary,
                                    );
                                }
                                let trigger = r.clicked() || (enter && is_sel);
                                if trigger {
                                    match item {
                                        PaletteItem::Act(_, _, a) => run_action = Some(*a),
                                        PaletteItem::Tab(i, _) => switch_tab = Some(*i),
                                        PaletteItem::Lang(l) => set_lang = Some(*l),
                                    }
                                    close = true;
                                }
                            }
                        });
                });

                if let Some(a) = run_action {
                    self.dialog = None;
                    self.do_action(a, ctx);
                    return;
                }
                if let Some(i) = switch_tab {
                    self.active = i;
                    self.dialog = None;
                    return;
                }
                if let Some(l) = set_lang {
                    if let Some(doc) = self.active_doc_mut() {
                        doc.language = l;
                    }
                    self.dialog = None;
                    return;
                }
            }
            Dialog::PickDiff { other } => {
                let mut start_diff = false;
                let active = self.active;
                centered_area(ctx, 440.0, |ui| {
                    dialog_header(ui, &theme, "Compare tabs", Some(crate::icons::VISIBILITY));
                    ui.add_space(8.0);
                    widgets::body_text(
                        ui,
                        &theme,
                        "Select a tab to compare with the active document:",
                    );
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .id_source("pick-diff-scroll")
                        .max_height(240.0)
                        .show(ui, |ui| {
                            for (i, doc) in self.docs.iter().enumerate() {
                                if i == active {
                                    continue;
                                }
                                if menu_row_checked(ui, &theme, &doc.title, *other == i) {
                                    *other = i;
                                }
                            }
                        });
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if widgets::outlined_button(ui, &theme, "Cancel").clicked() {
                            close = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::filled_button(ui, &theme, "Compare", None).clicked() {
                                start_diff = true;
                            }
                        });
                    });
                });
                if start_diff {
                    self.diff_pair = Some((active, *other));
                    close = true;
                }
            }
            Dialog::Stats => {
                let stats = self
                    .active_doc()
                    .map(|d| transform::compute_stats(&d.text))
                    .unwrap_or_default();
                let title = self
                    .active_doc()
                    .map(|d| d.title.as_str())
                    .unwrap_or("Document");
                centered_area(ctx, 380.0, |ui| {
                    dialog_header(ui, &theme, "Document statistics", Some(crate::icons::INFO));
                    ui.add_space(6.0);
                    widgets::caption(ui, &theme, title, s.primary);
                    ui.add_space(8.0);
                    for (label, value) in [
                        ("Lines", stats.lines.to_string()),
                        ("Words", stats.words.to_string()),
                        ("Characters", stats.chars.to_string()),
                        ("Characters (no spaces)", stats.chars_no_ws.to_string()),
                        ("Size", transform::format_bytes(stats.bytes)),
                    ] {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(label)
                                    .font(theme.type_scale.body_medium.clone())
                                    .color(s.on_surface_variant),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(
                                    RichText::new(value)
                                        .font(theme.type_scale.label_large.clone())
                                        .color(s.on_surface),
                                );
                            });
                        });
                    }
                    ui.add_space(14.0);
                    if widgets::filled_button(ui, &theme, "Close", None).clicked() {
                        close = true;
                    }
                });
            }
        }

        if let Some((index, save)) = confirm {
            let mut removed = false;
            if save {
                if self.save_document(index) {
                    self.remove_doc(index);
                    removed = true;
                }
            } else {
                self.remove_doc(index);
                removed = true;
            }
            self.dialog = None;
            if removed && self.close_all_pending {
                self.close_all();
            } else if !removed {
                self.close_all_pending = false;
            }
            return;
        }
        if close {
            self.dialog = None;
            self.close_all_pending = false;
        } else {
            self.dialog = Some(dialog);
        }
    }

    pub(super) fn snackbar_ui(&mut self, ctx: &egui::Context) {
        let Some(snackbar) = &self.snackbar else {
            return;
        };
        if snackbar.created.elapsed() > Duration::from_secs(4) {
            self.snackbar = None;
            return;
        }
        let theme = self.theme.clone();
        let s = theme.scheme;
        egui::Area::new(Id::new("snackbar"))
            .order(Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -56.0))
            .show(ctx, |ui| {
                Frame::none()
                    .fill(s.inverse_surface)
                    .rounding(widgets::RADIUS_SMALL + 2.0)
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 4.0),
                        blur: 18.0,
                        spread: 0.0,
                        color: s.shadow_color(self.theme.dark),
                    })
                    .inner_margin(Margin::symmetric(18.0, 12.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&snackbar.text)
                                .font(theme.type_scale.body_medium.clone())
                                .color(s.inverse_on_surface),
                        );
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}

fn centered_area(ctx: &egui::Context, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Area::new(Id::new("dialog-card"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            let frame = Frame::none()
                .fill(ui.style().visuals.window_fill)
                .rounding(widgets::RADIUS_XL)
                .shadow(egui::epaint::Shadow {
                    offset: Vec2::new(0.0, 12.0),
                    blur: 40.0,
                    spread: 0.0,
                    color: Color32::from_black_alpha(90),
                })
                .inner_margin(Margin::same(24.0));
            frame.show(ui, |ui| {
                ui.set_width(width - 48.0);
                add(ui);
            });
        });
}

fn dialog_header(ui: &mut egui::Ui, theme: &Theme, title: &str, icon: Option<char>) {
    let s = theme.scheme;
    ui.horizontal(|ui| {
        if let Some(icon) = icon {
            widgets::icon(ui, icon, 22.0, s.primary);
        }
        ui.label(
            RichText::new(title)
                .font(theme.type_scale.title_large.clone())
                .color(s.on_surface),
        );
    });
}

fn settings_ui(ui: &mut egui::Ui, theme: &Theme, draft: &mut Settings) {
    let s = theme.scheme;
    ui.label(
        RichText::new("Theme")
            .font(theme.type_scale.label_medium.clone())
            .color(s.primary),
    );
    ui.horizontal(|ui| {
        if widgets::chip(ui, theme, "Light", !draft.dark_mode).clicked() {
            draft.dark_mode = false;
        }
        if widgets::chip(ui, theme, "Dark", draft.dark_mode).clicked() {
            draft.dark_mode = true;
        }
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new("Seed colour")
            .font(theme.type_scale.label_medium.clone())
            .color(s.primary),
    );
    ui.horizontal_wrapped(|ui| {
        if widgets::chip(ui, theme, "System", draft.use_system_accent).clicked() {
            draft.use_system_accent = !draft.use_system_accent;
        }
        for (name, color) in SEEDS {
            let selected =
                !draft.use_system_accent && draft.seed == [color.r(), color.g(), color.b()];
            let (rect, response) = ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
            ui.painter().circle_filled(rect.center(), 15.0, color);
            if selected {
                ui.painter().circle_stroke(
                    rect.center(),
                    17.0,
                    Stroke::new(2.0_f32, theme.scheme.on_surface),
                );
            }
            if response.clicked() {
                draft.use_system_accent = false;
                draft.seed = [color.r(), color.g(), color.b()];
            }
            response.on_hover_text(name);
        }
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Editor font size")
                .font(theme.type_scale.body_medium.clone())
                .color(s.on_surface),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button(ui, theme, crate::icons::ADD, "Increase", false).clicked() {
                draft.editor_font_size = (draft.editor_font_size + 1.0).min(32.0);
            }
            widgets::caption(
                ui,
                theme,
                &format!("{} pt", draft.editor_font_size as i32),
                s.on_surface,
            );
            if widgets::icon_button(ui, theme, crate::icons::REMOVE, "Decrease", false).clicked() {
                draft.editor_font_size = (draft.editor_font_size - 1.0).max(9.0);
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Tab width")
                .font(theme.type_scale.body_medium.clone())
                .color(s.on_surface),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if widgets::icon_button(ui, theme, crate::icons::ADD, "Increase", false).clicked() {
                draft.tab_width = (draft.tab_width + 1).min(16);
            }
            widgets::caption(ui, theme, &format!("{}", draft.tab_width), s.on_surface);
            if widgets::icon_button(ui, theme, crate::icons::REMOVE, "Decrease", false).clicked() {
                draft.tab_width = draft.tab_width.saturating_sub(1).max(1);
            }
        });
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Word wrap")
                .font(theme.type_scale.body_medium.clone())
                .color(s.on_surface),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut value = draft.word_wrap;
            if widgets::switch(ui, theme, Id::new("pref-wrap-2"), &mut value).clicked() {
                draft.word_wrap = value;
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Line numbers")
                .font(theme.type_scale.body_medium.clone())
                .color(s.on_surface),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut value = draft.line_numbers;
            if widgets::switch(ui, theme, Id::new("pref-lines"), &mut value).clicked() {
                draft.line_numbers = value;
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Restore session on start")
                .font(theme.type_scale.body_medium.clone())
                .color(s.on_surface),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut value = draft.restore_session;
            if widgets::switch(ui, theme, Id::new("pref-session"), &mut value).clicked() {
                draft.restore_session = value;
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Auto-save saved files")
                .font(theme.type_scale.body_medium.clone())
                .color(s.on_surface),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut value = draft.auto_save;
            if widgets::switch(ui, theme, Id::new("pref-autosave"), &mut value).clicked() {
                draft.auto_save = value;
            }
        });
    });
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Always on top")
                .font(theme.type_scale.body_medium.clone())
                .color(s.on_surface),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut value = draft.always_on_top;
            if widgets::switch(ui, theme, Id::new("pref-topmost"), &mut value).clicked() {
                draft.always_on_top = value;
            }
        });
    });
}

fn palette_commands() -> [(&'static str, &'static str, Action); 40] {
    [
        ("File: New", "Ctrl+N", Action::New),
        ("File: Open...", "Ctrl+O", Action::Open),
        ("File: Open Folder...", "", Action::OpenFolder),
        ("File: Save", "Ctrl+S", Action::Save),
        ("File: Save As...", "Ctrl+Shift+S", Action::SaveAs),
        ("File: Reload from Disk", "", Action::Reload),
        ("File: Close Tab", "Ctrl+W", Action::CloseTab),
        ("File: Close All Tabs", "Ctrl+Shift+W", Action::CloseAll),
        (
            "File: Reopen Closed Tab",
            "Ctrl+Shift+T",
            Action::ReopenClosedTab,
        ),
        ("Edit: Undo", "Ctrl+Z", Action::Undo),
        ("Edit: Redo", "Ctrl+Y", Action::Redo),
        ("Edit: Duplicate Line", "Ctrl+D", Action::DuplicateLine),
        ("Edit: Delete Line", "Ctrl+Shift+K", Action::DeleteLine),
        ("Edit: Toggle Comment", "Ctrl+/", Action::ToggleComment),
        ("Edit: Select All", "Ctrl+A", Action::SelectAll),
        (
            "Edit: Select All Occurrences",
            "Ctrl+Shift+L",
            Action::SelectAllOccurrences,
        ),
        (
            "Edit: Add Cursor Above",
            "Ctrl+Alt+Up",
            Action::AddCursorAbove,
        ),
        (
            "Edit: Add Cursor Below",
            "Ctrl+Alt+Down",
            Action::AddCursorBelow,
        ),
        ("Search: Find...", "Ctrl+F", Action::Find),
        ("Search: Replace...", "Ctrl+H", Action::Replace),
        ("Search: Go to Line...", "Ctrl+G", Action::GoToLine),
        ("Search: Find in Files", "Ctrl+Shift+F", Action::FindInFiles),
        ("Transform: Format JSON", "", Action::FormatJson),
        ("Transform: Minify JSON", "", Action::MinifyJson),
        ("Transform: Sort Lines (A-Z)", "", Action::SortLinesAsc),
        ("Transform: Sort Lines (Z-A)", "", Action::SortLinesDesc),
        (
            "Transform: Remove Duplicate Lines",
            "",
            Action::RemoveDuplicateLines,
        ),
        (
            "Transform: Remove Empty Lines",
            "",
            Action::RemoveEmptyLines,
        ),
        (
            "Transform: Trim Trailing Whitespace",
            "",
            Action::TrimTrailingSpaces,
        ),
        ("Transform: UPPERCASE", "", Action::Uppercase),
        ("Transform: lowercase", "", Action::Lowercase),
        ("Transform: Title Case", "", Action::TitleCase),
        (
            "Transform: snake_case <-> camelCase",
            "",
            Action::ToggleSnakeCamel,
        ),
        ("View: Toggle Zen Mode", "F11", Action::ToggleZenMode),
        ("View: Toggle Always on Top", "", Action::ToggleAlwaysOnTop),
        (
            "View: Toggle Markdown / CSV Preview",
            "",
            Action::TogglePreview,
        ),
        ("View: Compare Tabs...", "", Action::CompareTabs),
        ("View: Pin / Unpin Tab", "", Action::TogglePinTab),
        ("View: Document Statistics", "", Action::ShowStats),
        ("Preferences...", "Ctrl+,", Action::Settings),
    ]
}
