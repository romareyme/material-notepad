use super::*;

impl NotepadApp {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let full = ui.available_rect_before_wrap();
        let height = full.height();
        let preview_supported = self
            .active_doc()
            .map(|d| matches!(d.language, Language::Markdown | Language::Csv))
            .unwrap_or(false);
        let xml_id = self
            .active_doc()
            .filter(|doc| doc.language == Language::Xml)
            .map(|doc| doc.id);
        let right_count = if preview_supported { 4.0 } else { 3.0 };
        let right_width = right_count * 28.0 + 12.0 + if xml_id.is_some() { 108.0 } else { 0.0 };
        let left_width = 30.0;
        let tab_actions_width = 62.0;
        let tabs_width = (full.width() - left_width - right_width - tab_actions_width).max(0.0);

        let mut left = ui.child_ui(
            Rect::from_min_size(full.min, Vec2::new(left_width, height)),
            Layout::left_to_right(Align::Center),
        );
        let menu_button =
            widgets::icon_button_small(&mut left, &theme, crate::icons::MENU, "Menu", false);
        if menu_button.clicked() {
            self.open_menu(MenuKind::Main, menu_button.rect, ui);
        }

        let tabs_origin = Pos2::new(full.min.x + left_width, full.min.y);
        let mut tabs = ui.child_ui(
            Rect::from_min_size(tabs_origin, Vec2::new(tabs_width, height)),
            Layout::left_to_right(Align::Center),
        );
        let mut activate: Option<usize> = None;
        let mut close: Option<usize> = None;
        let mut context_menu: Option<(usize, Rect)> = None;
        let mut swap_tabs: Option<(usize, usize)> = None;
        let mut tab_rects: Vec<Rect> = Vec::with_capacity(self.docs.len());
        ScrollArea::horizontal()
            .id_source("tabs")
            .auto_shrink([false, true])
            .show(&mut tabs, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (index, doc) in self.docs.iter().enumerate() {
                        let icon = crate::icons::file_texture(ui.ctx(), &doc.title);
                        let tab = widgets::tab_compact(ui, &theme, doc, index == self.active, icon);
                        tab_rects.push(tab.response.rect);
                        if index == self.active && self.focused_doc != Some(doc.id) {
                            tab.response.scroll_to_me(None);
                        }
                        if let Some(path) = &doc.path {
                            tab.response
                                .clone()
                                .on_hover_text(path.display().to_string());
                        }
                        if tab.response.drag_started_by(egui::PointerButton::Primary) {
                            self.dragging_tab = Some(index);
                        }
                        if tab.response.clicked() && !tab.close_clicked {
                            activate = Some(index);
                        }
                        if tab.response.clicked_by(egui::PointerButton::Middle) && !doc.pinned {
                            close = Some(index);
                        }
                        if tab.response.secondary_clicked() {
                            context_menu = Some((index, tab.response.rect));
                        }
                        if tab.close_clicked {
                            close = Some(index);
                        }
                    }
                });
            });

        let mut tab_actions = ui.child_ui(
            Rect::from_min_size(
                Pos2::new(tabs_origin.x + tabs_width, full.top()),
                Vec2::new(tab_actions_width, height),
            ),
            Layout::left_to_right(Align::Center),
        );
        tab_actions.spacing_mut().item_spacing.x = 2.0;
        let add = widgets::icon_button_small(
            &mut tab_actions,
            &theme,
            crate::icons::ADD,
            "New tab (Ctrl+N)",
            false,
        )
        .clicked();
        let tab_menu = widgets::icon_button_small(
            &mut tab_actions,
            &theme,
            crate::icons::EXPAND_MORE,
            "Open tabs",
            self.menu == Some(MenuKind::Tabs),
        );
        if tab_menu.clicked() {
            self.open_menu(MenuKind::Tabs, tab_menu.rect, ui);
        }

        if let Some(drag_idx) = self.dragging_tab {
            if ui.input(|i| i.pointer.primary_down()) {
                if let Some(pos) = ui.ctx().pointer_interact_pos() {
                    if let Some((target_idx, _)) = tab_rects
                        .iter()
                        .enumerate()
                        .find(|(idx, r)| *idx != drag_idx && r.contains(pos))
                    {
                        if self.docs.get(drag_idx).map(|d| d.pinned)
                            == self.docs.get(target_idx).map(|d| d.pinned)
                        {
                            swap_tabs = Some((drag_idx, target_idx));
                        }
                    }
                }
            } else {
                self.dragging_tab = None;
            }
        }

        let mut right = ui.child_ui(
            Rect::from_min_max(Pos2::new(full.right() - right_width, full.min.y), full.max),
            Layout::right_to_left(Align::Center),
        );
        right.spacing_mut().item_spacing.x = 2.0;
        let more = widgets::icon_button_small(
            &mut right,
            &theme,
            crate::icons::MORE_VERT,
            "View options and preferences",
            self.menu == Some(MenuKind::ViewOptions),
        );
        if more.clicked() {
            self.open_menu(MenuKind::ViewOptions, more.rect, ui);
        }
        if preview_supported
            && widgets::icon_button_small(
                &mut right,
                &theme,
                crate::icons::VISIBILITY,
                "Toggle preview",
                self.preview_open,
            )
            .clicked()
        {
            self.do_action(Action::TogglePreview, ui.ctx());
        }
        if widgets::icon_button_small(
            &mut right,
            &theme,
            crate::icons::WRAP_TEXT,
            "Word wrap (Alt+Z)",
            self.settings.word_wrap,
        )
        .clicked()
        {
            self.do_action(Action::ToggleWrap, ui.ctx());
        }
        if widgets::icon_button_small(
            &mut right,
            &theme,
            crate::icons::SEARCH,
            "Find (Ctrl+F)",
            self.find.open,
        )
        .clicked()
        {
            self.do_action(Action::Find, ui.ctx());
        }
        if let Some(id) = xml_id {
            let view = self.xml_views.entry(id).or_default();
            if widgets::chip(&mut right, &theme, "Structure", view.open)
                .on_hover_text("Show or hide the XML structure")
                .clicked()
            {
                view.open = !view.open;
            }
        }

        if let Some((a, b)) = swap_tabs {
            self.docs.swap(a, b);
            if self.active == a {
                self.active = b;
            } else if self.active == b {
                self.active = a;
            }
            self.dragging_tab = Some(b);
            self.session_dirty = true;
        }
        if let Some(index) = activate {
            self.active = index;
        }
        if let Some(index) = close {
            self.close_tab(index);
        }
        if let Some((index, anchor)) = context_menu {
            self.menu_tab = index;
            self.open_menu(MenuKind::Tab, anchor, ui);
        }
        if add {
            self.new_document();
        }
    }

    // ------------------------------------------------------------ side panels

    pub(super) fn side_panel(&mut self, ui: &mut egui::Ui) {
        match self.side {
            Side::Files => self.files_panel(ui),
            Side::Search => self.search_panel(ui),
        }
    }

    fn files_panel(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let s = theme.scheme;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Explorer")
                    .font(theme.type_scale.label_large.clone())
                    .color(s.on_surface_variant),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button_small(ui, &theme, crate::icons::CLOSE, "Hide panel", false)
                    .clicked()
                {
                    self.side_open = false;
                }
                if widgets::icon_button_small(
                    ui,
                    &theme,
                    crate::icons::FOLDER_OPEN,
                    "Open folder",
                    false,
                )
                .clicked()
                {
                    self.open_folder_dialog();
                }
                if widgets::icon_button_small(ui, &theme, crate::icons::REFRESH, "Refresh", false)
                    .clicked()
                {
                    if let Some(tree) = &mut self.tree {
                        tree.refresh();
                    }
                }
            });
        });
        ui.add_space(2.0);
        widgets::divider(ui, &theme);

        ScrollArea::vertical()
            .id_source("files-tree")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(root) = self.tree.as_ref().map(|t| t.root.clone()) {
                    ui.label(
                        RichText::new(self.tree.as_ref().map(|t| t.name()).unwrap_or_default())
                            .font(theme.type_scale.label_medium.clone())
                            .color(s.primary),
                    );
                    self.tree_dir(ui, &root, 0);
                } else {
                    widgets::body_text(
                        ui,
                        &theme,
                        "Open a folder to browse its files. Files open in tabs and keep their own language mode.",
                    );
                    ui.add_space(8.0);
                    if widgets::tonal_button(ui, &theme, "Open folder", Some(crate::icons::FOLDER_OPEN)).clicked() {
                        self.open_folder_dialog();
                    }
                }
                ui.add_space(16.0);
                ui.label(
                    RichText::new("Recent")
                        .font(theme.type_scale.label_medium.clone())
                        .color(s.primary),
                );
                let recent = self.settings.recent.clone();
                if recent.is_empty() {
                    widgets::caption(ui, &theme, "No recent files yet", s.outline);
                }
                for path in recent {
                    let name = Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.clone());
                    let response = file_row(ui, &theme, &name, &path);
                    if response.clicked() {
                        self.open_path(PathBuf::from(&path));
                    }
                }
            });
    }

    fn tree_dir(&mut self, ui: &mut egui::Ui, dir: &Path, depth: usize) {
        if depth > 8 {
            return;
        }
        let theme = self.theme.clone();
        let entries = match self.tree.as_mut() {
            Some(tree) => tree.entries(dir).to_vec(),
            None => return,
        };
        for entry in entries {
            let expanded = self.expanded.contains(&entry.path);
            if entry.is_dir {
                let response = dir_row(ui, &theme, &entry.name, expanded, depth);
                if response.clicked() {
                    if expanded {
                        self.expanded.remove(&entry.path);
                    } else {
                        self.expanded.insert(entry.path.clone());
                    }
                }
                if expanded {
                    self.tree_dir(ui, &entry.path, depth + 1);
                }
            } else {
                let response = file_row_indented(ui, &theme, &entry.name, depth);
                if response.clicked() {
                    self.open_path(entry.path.clone());
                }
            }
        }
    }

    fn search_panel(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let s = theme.scheme;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Find in files")
                    .font(theme.type_scale.label_large.clone())
                    .color(s.on_surface_variant),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button_small(ui, &theme, crate::icons::CLOSE, "Hide panel", false)
                    .clicked()
                {
                    self.side_open = false;
                }
            });
        });
        ui.add_space(2.0);
        let width = ui.available_width() - 4.0;
        widgets::text_field(
            ui,
            &theme,
            Id::new("search-files-query"),
            &mut self.search.query,
            "Search text",
            width,
        );
        ui.horizontal(|ui| {
            if widgets::chip(ui, &theme, "Aa", self.search.options.case_sensitive).clicked() {
                self.search.options.case_sensitive = !self.search.options.case_sensitive;
            }
            if widgets::chip(ui, &theme, "W", self.search.options.whole_word).clicked() {
                self.search.options.whole_word = !self.search.options.whole_word;
            }
            if widgets::chip(ui, &theme, ".*", self.search.options.regex).clicked() {
                self.search.options.regex = !self.search.options.regex;
            }
        });
        let folder = self
            .tree
            .as_ref()
            .map(|t| t.root.clone())
            .or_else(|| self.settings.last_folder.as_ref().map(PathBuf::from));
        ui.horizontal(|ui| {
            let label = folder
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "No folder selected".to_owned());
            widgets::caption(ui, &theme, &truncate(&label, 30), s.outline);
        });
        let mut start = false;
        ui.horizontal(|ui| {
            if widgets::filled_button(ui, &theme, "Search", Some(crate::icons::SEARCH)).clicked() {
                start = true;
            }
            if widgets::text_button(ui, &theme, "Choose folder").clicked() {
                self.open_folder_dialog();
            }
        });
        if start {
            if let (Some(root), false) = (folder.clone(), self.search.query.trim().is_empty()) {
                if let Some(prev_cancel) = self.search.cancel.take() {
                    prev_cancel.store(true, Ordering::Relaxed);
                }
                let cancel = Arc::new(AtomicBool::new(false));
                let cancel_worker = Arc::clone(&cancel);
                let query = self.search.query.clone();
                let options = self.search.options.clone();
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    let res = find_in_files(&root, &query, &options, 500, &cancel_worker)
                        .map_err(|e| e.to_string());
                    if !cancel_worker.load(Ordering::Relaxed) {
                        let _ = tx.send(res);
                    }
                });
                self.search.cancel = Some(cancel);
                self.search.receiver = Some(rx);
                self.search.message = Some("Searching...".to_owned());
                self.search.searched = false;
            }
        }
        if let Some(receiver) = &self.search.receiver {
            match receiver.try_recv() {
                Ok(Ok(hits)) => {
                    self.search.message = Some(format!("{} matches", hits.len()));
                    self.search.results = hits;
                    self.search.receiver = None;
                    self.search.cancel = None;
                    self.search.searched = true;
                }
                Ok(Err(err)) => {
                    self.search.message = Some(format!("Search error: {err}"));
                    self.search.results.clear();
                    self.search.receiver = None;
                    self.search.cancel = None;
                    self.search.searched = false;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ui.ctx().request_repaint_after(Duration::from_millis(50));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.search.receiver = None;
                    self.search.cancel = None;
                }
            }
        }
        ui.add_space(4.0);
        if let Some(message) = &self.search.message {
            widgets::caption(ui, &theme, message, s.on_surface_variant);
        }
        widgets::divider(ui, &theme);
        ScrollArea::vertical()
            .id_source("search-results")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.search.searched && self.search.results.is_empty() {
                    widgets::body_text(ui, &theme, "No matches found.");
                }
                let mut open: Option<(PathBuf, usize, usize)> = None;
                for hit in &self.search.results {
                    let name = hit
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let (rect, response) = ui
                        .allocate_exact_size(Vec2::new(ui.available_width(), 46.0), Sense::click());
                    if response.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            widgets::RADIUS_SMALL,
                            s.state_layer(s.primary, 18),
                        );
                    }
                    ui.painter().text(
                        rect.left_top() + Vec2::new(6.0, 4.0),
                        Align2::LEFT_TOP,
                        format!("{name}:{}", hit.line),
                        theme.type_scale.label_medium.clone(),
                        s.on_surface,
                    );
                    ui.painter().text(
                        rect.left_top() + Vec2::new(6.0, 22.0),
                        Align2::LEFT_TOP,
                        truncate(hit.line_text.trim_start(), 44),
                        theme.type_scale.label_small.clone(),
                        s.on_surface_variant,
                    );
                    if response.clicked() {
                        open = Some((hit.path.clone(), hit.line, hit.column));
                    }
                }
                if let Some((path, line, column)) = open {
                    self.open_path(path);
                    if let Some(doc) = self.active_doc_mut() {
                        let byte = doc.byte_of(line, column);
                        doc.requested_selection = Some((byte, byte));
                        doc.scroll_to_byte = Some(byte);
                    }
                }
            });
    }

    pub(super) fn empty_state(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let s = theme.scheme;
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.18);
            widgets::logo(ui, 84.0);
            ui.add_space(16.0);
            ui.label(
                RichText::new("Nothing open")
                    .font(theme.type_scale.headline_small.clone())
                    .color(s.on_surface),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Create a document or open a file to start editing.")
                    .font(theme.type_scale.body_medium.clone())
                    .color(s.on_surface_variant),
            );
            ui.add_space(16.0);
            ui.horizontal(|ui| {
                if widgets::filled_button(ui, &theme, "New file", Some(crate::icons::ADD)).clicked()
                {
                    self.new_document();
                }
                if widgets::tonal_button(ui, &theme, "Open file", Some(crate::icons::FOLDER_OPEN))
                    .clicked()
                {
                    self.open_dialog();
                }
            });
            if !self.settings.recent.is_empty() {
                ui.add_space(28.0);
                ui.label(
                    RichText::new("Recent")
                        .font(theme.type_scale.label_large.clone())
                        .color(s.primary),
                );
                for path in self.settings.recent.clone().into_iter().take(6) {
                    let name = Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.clone());
                    if file_row(ui, &theme, &name, &path).clicked() {
                        self.open_path(PathBuf::from(path));
                    }
                }
            }
        });
    }

    // ------------------------------------------------------------- status bar

    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let s = theme.scheme;
        let Some(doc) = self.active_doc() else { return };
        let cursor = doc.cursor;
        let rect = ui.max_rect().intersect(ui.clip_rect());
        let layout = |label: &str, color| {
            ui.fonts(|fonts| {
                fonts.layout_no_wrap(
                    label.to_owned(),
                    theme.type_scale.label_small.clone(),
                    color,
                )
            })
        };
        let arrow = ui.fonts(|fonts| {
            fonts.layout_no_wrap(
                crate::icons::EXPAND_MORE.to_string(),
                widgets::icon_font(13.0),
                s.on_surface_variant,
            )
        });
        let mut right = rect.right() - 3.0;
        let mut menu = None;
        for (label, tooltip, kind) in [
            (doc.language.name(), "Syntax language", MenuKind::Language),
            (doc.eol.label(), "Line endings", MenuKind::Eol),
            (doc.encoding.label(), "Text encoding", MenuKind::Encoding),
        ] {
            let galley = layout(label, s.on_surface_variant);
            let width = galley.size().x + arrow.size().x + 14.0;
            let item = Rect::from_min_max(
                Pos2::new(right - width, rect.top()),
                Pos2::new(right, rect.bottom()),
            );
            let response = status_button(ui, &theme, item, tooltip);
            let label_x = item.left() + 6.0;
            let arrow_x = label_x + galley.size().x + 4.0;
            ui.painter().galley(
                Pos2::new(label_x, item.center().y - galley.size().y / 2.0),
                galley,
                s.on_surface_variant,
            );
            ui.painter().galley(
                Pos2::new(arrow_x, item.center().y - arrow.size().y / 2.0),
                arrow.clone(),
                s.on_surface_variant,
            );
            if response.clicked() {
                menu = Some((kind, item));
            }
            right = item.left() - 4.0;
        }

        let mut left = rect.left() + 3.0;
        let mut put = |label: &str, tooltip: Option<&str>, color| {
            let galley = layout(label, color);
            let width = galley.size().x + 12.0;
            if left + width > right {
                return false;
            }
            let item = Rect::from_min_max(
                Pos2::new(left, rect.top()),
                Pos2::new(left + width, rect.bottom()),
            );
            let clicked =
                tooltip.is_some_and(|hint| status_button(ui, &theme, item, hint).clicked());
            ui.painter()
                .galley(item.center() - galley.size() / 2.0, galley, color);
            left = item.right() + 4.0;
            clicked
        };
        let go_to = put(
            &format!("Ln {}, Col {}", cursor.line, cursor.column),
            Some("Go to line (Ctrl+G)"),
            s.on_surface,
        );
        let multi = doc.multi_cursors.len();
        if multi > 1 {
            put(&format!("{multi} cursors"), None, s.primary);
        } else if cursor.selection_chars > 0 {
            put(&format!("Sel {}", cursor.selection_chars), None, s.primary);
        }
        let statistics = if rect.width() >= 700.0 {
            let words_id = Id::new("status-word-count");
            let cached: Option<(u64, u64, usize)> = ui.data_mut(|data| data.get_temp(words_id));
            let words = if let Some((_, _, words)) =
                cached.filter(|(id, rev, _)| *id == doc.id && *rev == doc.revision)
            {
                words
            } else {
                let words = doc.text.split_whitespace().count();
                ui.data_mut(|data| data.insert_temp(words_id, (doc.id, doc.revision, words)));
                words
            };
            put(
                &format!("{} lines · {words} words", doc.line_count()),
                Some("Document statistics"),
                s.on_surface_variant,
            )
        } else {
            false
        };
        if statistics {
            self.dialog = Some(Dialog::Stats);
        }
        if go_to {
            self.do_action(Action::GoToLine, ui.ctx());
        }
        if let Some((kind, anchor)) = menu {
            self.open_menu(kind, anchor, ui);
        }
    }

    // ----------------------------------------------------------------- menus
}

fn status_button(ui: &egui::Ui, theme: &Theme, rect: Rect, hint: &str) -> egui::Response {
    let response = ui.interact(
        rect,
        ui.make_persistent_id(("status", hint)),
        Sense::click(),
    );
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(
            rect,
            widgets::RADIUS_SMALL,
            theme.scheme.state_layer(theme.scheme.on_surface, 24),
        );
    }
    response
        .on_hover_text(hint)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn file_row(ui: &mut egui::Ui, theme: &Theme, name: &str, path: &str) -> egui::Response {
    file_row_indented(ui, theme, name, 0).on_hover_text(path)
}

fn file_row_indented(ui: &mut egui::Ui, theme: &Theme, name: &str, depth: usize) -> egui::Response {
    let s = theme.scheme;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, widgets::RADIUS_SMALL, s.state_layer(s.primary, 18));
        }
        let icon_color = s.on_surface_variant;
        let x = rect.left() + 4.0 + depth as f32 * 14.0;
        let g = ui.fonts(|f| {
            f.layout_no_wrap(
                crate::icons::DESCRIPTION.to_string(),
                widgets::icon_font(15.0),
                icon_color,
            )
        });
        ui.painter().galley(
            Pos2::new(x, rect.center().y - g.size().y / 2.0),
            g,
            icon_color,
        );
        ui.painter().text(
            Pos2::new(x + 22.0, rect.center().y),
            Align2::LEFT_CENTER,
            truncate(name, 34),
            theme.type_scale.label_medium.clone(),
            s.on_surface,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn dir_row(
    ui: &mut egui::Ui,
    theme: &Theme,
    name: &str,
    expanded: bool,
    depth: usize,
) -> egui::Response {
    let s = theme.scheme;
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() {
            ui.painter()
                .rect_filled(rect, widgets::RADIUS_SMALL, s.state_layer(s.on_surface, 16));
        }
        let x = rect.left() + 2.0 + depth as f32 * 14.0;
        let icon = if expanded {
            crate::icons::FOLDER_OPEN
        } else {
            crate::icons::FOLDER
        };
        let g =
            ui.fonts(|f| f.layout_no_wrap(icon.to_string(), widgets::icon_font(16.0), s.primary));
        ui.painter().galley(
            Pos2::new(x, rect.center().y - g.size().y / 2.0),
            g,
            s.primary,
        );
        ui.painter().text(
            Pos2::new(x + 22.0, rect.center().y),
            Align2::LEFT_CENTER,
            truncate(name, 30),
            theme.type_scale.label_medium.clone(),
            s.on_surface,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn truncate(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push_str("...");
    }
    out
}
