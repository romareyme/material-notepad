use super::*;

impl NotepadApp {
    pub(super) fn top_bar(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let full = ui.available_rect_before_wrap();
        let height = full.height();
        let show_preview_btn = self
            .active_doc()
            .map(|d| matches!(d.language, Language::Markdown | Language::Csv))
            .unwrap_or(false)
            || self.preview_open;
        let right_count = if show_preview_btn { 6.0 } else { 5.0 };
        let right_width = right_count * 28.0 + 12.0;
        let left_width = 30.0;
        let tabs_width = (full.width() - left_width - right_width).max(80.0);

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
        let mut add = false;
        let mut tab_rects: Vec<Rect> = Vec::with_capacity(self.docs.len());
        ScrollArea::horizontal()
            .id_source("tabs")
            .auto_shrink([false, true])
            .show(&mut tabs, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    for (index, doc) in self.docs.iter().enumerate() {
                        let tab = widgets::tab_compact(
                            ui,
                            &theme,
                            &doc.title,
                            doc.is_dirty(),
                            index == self.active,
                            doc.pinned,
                            true,
                        );
                        tab_rects.push(tab.response.rect);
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
                    if widgets::icon_button_small(ui, &theme, crate::icons::ADD, "New tab", false)
                        .clicked()
                    {
                        add = true;
                    }
                });
            });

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
            Rect::from_min_max(Pos2::new(tabs_origin.x + tabs_width, full.min.y), full.max),
            Layout::right_to_left(Align::Center),
        );
        right.spacing_mut().item_spacing.x = 2.0;
        if widgets::icon_button_small(
            &mut right,
            &theme,
            crate::icons::SETTINGS,
            "Preferences",
            false,
        )
        .clicked()
        {
            self.dialog = Some(Dialog::Settings {
                draft: self.settings.clone(),
            });
        }
        let theme_icon = if self.settings.dark_mode {
            crate::icons::LIGHT_MODE
        } else {
            crate::icons::DARK_MODE
        };
        if widgets::icon_button_small(&mut right, &theme, theme_icon, "Toggle theme", false)
            .clicked()
        {
            self.settings.dark_mode = !self.settings.dark_mode;
        }
        if widgets::icon_button_small(
            &mut right,
            &theme,
            crate::icons::PIN,
            "Always on top",
            self.settings.always_on_top,
        )
        .clicked()
        {
            self.settings.always_on_top = !self.settings.always_on_top;
        }
        if show_preview_btn
            && widgets::icon_button_small(
                &mut right,
                &theme,
                crate::icons::VISIBILITY,
                "Toggle preview",
                self.preview_open,
            )
            .clicked()
        {
            self.preview_open = !self.preview_open;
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
        if widgets::icon_button_small(&mut right, &theme, crate::icons::SEARCH, "Find", false)
            .clicked()
        {
            self.find.open = true;
            self.find.focus_query = true;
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

    // ---------------------------------------------------------------- editor

    pub(super) fn editor_area(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let s = theme.scheme;
        if self.docs.is_empty() {
            self.empty_state(ui);
            return;
        }
        if self.active >= self.docs.len() {
            self.active = self.docs.len() - 1;
        }
        let doc_id = self.docs[self.active].id;
        // Focus the editor of the document shown on screen, so typing (and Enter)
        // works straight after launch, opening a file or switching tabs.
        if self.focused_doc != Some(doc_id) {
            let id = Id::new(("editor", doc_id));
            ui.ctx().memory_mut(|memory| memory.request_focus(id));
            self.focused_doc = Some(doc_id);
        }

        // External change banner.
        if self.docs[self.active].external_change {
            Frame::none()
                .fill(s.tertiary_container)
                .rounding(widgets::RADIUS_MEDIUM)
                .inner_margin(Margin::symmetric(14.0, 8.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        widgets::icon(ui, crate::icons::WARNING, 18.0, s.on_tertiary_container);
                        ui.label(
                            RichText::new("This file changed on disk.")
                                .font(theme.type_scale.label_medium.clone())
                                .color(s.on_tertiary_container),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if widgets::text_button(ui, &theme, "Ignore").clicked() {
                                self.docs[self.active].external_change = false;
                            }
                            if widgets::text_button(ui, &theme, "Reload").clicked() {
                                let _ = self.docs[self.active].reload();
                                self.find.last_revision = 0;
                            }
                        });
                    });
                });
            ui.add_space(6.0);
        }

        let prefs = self.editor_prefs();
        let active = self.active;
        self.find.refresh(&self.docs[active]);

        if let Some((a, b)) = self.diff_pair {
            if let (Some(left), Some(right)) = (self.docs.get(a), self.docs.get(b)) {
                let left_title = left.title.clone();
                let left_text = left.text.clone();
                let right_title = right.title.clone();
                let right_text = right.text.clone();
                let mut close_diff = false;
                Frame::none()
                    .fill(s.surface_container_lowest)
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if widgets::outlined_button(ui, &theme, "Close diff").clicked() {
                                close_diff = true;
                            }
                        });
                        ui.add_space(6.0);
                        preview::show_diff_view(
                            ui,
                            &theme,
                            &left_title,
                            &left_text,
                            &right_title,
                            &right_text,
                        );
                    });
                if close_diff {
                    self.diff_pair = None;
                }
                return;
            } else {
                self.diff_pair = None;
            }
        }

        let show_preview = self.preview_open
            && matches!(
                self.docs[active].language,
                Language::Markdown | Language::Csv
            );

        if show_preview {
            let total_w = ui.available_width();
            let half_w = (total_w - 6.0).max(200.0) * 0.5;
            let height = ui.available_height() - 4.0;
            ui.horizontal(|ui| {
                ui.allocate_ui(Vec2::new(half_w, height), |ui| {
                    Frame::none()
                        .fill(s.surface_container_lowest)
                        .inner_margin(Margin::same(0.0))
                        .show(ui, |ui| {
                            ui.set_min_height(height);
                            let current_match = self.find.current;
                            let doc = &mut self.docs[active];
                            let event = editor::show(
                                ui,
                                &self.theme,
                                doc,
                                &prefs,
                                &self.find.matches,
                                current_match,
                                &mut self.highlight,
                            );
                            if event.changed {
                                self.find.last_revision = 0;
                                self.session_dirty = true;
                            }
                        });
                });
                ui.allocate_ui(Vec2::new(half_w, height), |ui| {
                    ui.set_min_height(height);
                    let lang = self.docs[active].language;
                    let text = &self.docs[active].text;
                    match lang {
                        Language::Markdown => preview::show_markdown_preview(ui, &theme, text),
                        Language::Csv => preview::show_csv_preview(ui, &theme, text),
                        _ => {}
                    }
                });
            });
        } else {
            Frame::none()
                .fill(s.surface_container_lowest)
                .inner_margin(Margin::same(0.0))
                .show(ui, |ui| {
                    ui.set_min_height(ui.available_height() - 4.0);
                    let current_match = self.find.current;
                    let (docs, find, highlight, theme, prefs) = (
                        &mut self.docs,
                        &mut self.find,
                        &mut self.highlight,
                        &self.theme,
                        &prefs,
                    );
                    let doc = &mut docs[active];
                    let event = editor::show(
                        ui,
                        theme,
                        doc,
                        prefs,
                        &find.matches,
                        current_match,
                        highlight,
                    );
                    if event.changed {
                        find.last_revision = 0;
                        self.session_dirty = true;
                    }
                });
        }

        // Floating find bar.
        if self.find.open && self.docs.get(active).is_some() {
            self.find_bar(ui);
        }
    }

    fn find_bar(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let s = theme.scheme;
        let editor_rect = ui.max_rect();
        let width = 520.0_f32.min(editor_rect.width() - 48.0).max(340.0);
        let pos = Pos2::new(editor_rect.right() - width - 24.0, editor_rect.top() + 12.0);
        let query_id = Id::new("find-query");
        let mut close = false;
        let mut step: Option<bool> = None;
        let mut replace_one = false;
        let mut replace_everything = false;
        let mut enter = false;

        egui::Area::new(Id::new("find-bar"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                Frame::none()
                    .fill(s.surface_container_high)
                    .rounding(widgets::RADIUS_LARGE)
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 6.0),
                        blur: 22.0,
                        spread: 0.0,
                        color: s.shadow_color(self.theme.dark),
                    })
                    .inner_margin(Margin::same(14.0))
                    .show(ui, |ui| {
                        ui.set_width(width - 28.0);
                        ui.horizontal(|ui| {
                            let field_width = width - 160.0;
                            let response = widgets::text_field(
                                ui,
                                &theme,
                                query_id,
                                &mut self.find.query,
                                "Find",
                                field_width,
                            );
                            if self.find.focus_query {
                                response.request_focus();
                                self.find.focus_query = false;
                            }
                            if response.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                enter = true;
                            }
                            let count = match (self.find.matches.len(), self.find.current) {
                                (0, _) => "0/0".to_owned(),
                                (total, Some(current)) => format!("{}/{}", current + 1, total),
                                (total, None) => format!("0/{total}"),
                            };
                            widgets::caption(ui, &theme, &count, s.on_surface_variant);
                            if widgets::icon_button(
                                ui,
                                &theme,
                                crate::icons::ARROW_UP,
                                "Previous (Shift+F3)",
                                false,
                            )
                            .clicked()
                            {
                                step = Some(false);
                            }
                            if widgets::icon_button(
                                ui,
                                &theme,
                                crate::icons::ARROW_DOWN,
                                "Next (F3)",
                                false,
                            )
                            .clicked()
                            {
                                step = Some(true);
                            }
                            if widgets::icon_button(ui, &theme, crate::icons::CLOSE, "Close", false)
                                .clicked()
                            {
                                close = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            if widgets::chip(ui, &theme, "Aa", self.find.options.case_sensitive)
                                .clicked()
                            {
                                self.find.options.case_sensitive =
                                    !self.find.options.case_sensitive;
                                self.find.last_revision = 0;
                            }
                            if widgets::chip(ui, &theme, "Word", self.find.options.whole_word)
                                .clicked()
                            {
                                self.find.options.whole_word = !self.find.options.whole_word;
                                self.find.last_revision = 0;
                            }
                            if widgets::chip(ui, &theme, "Regex", self.find.options.regex).clicked()
                            {
                                self.find.options.regex = !self.find.options.regex;
                                self.find.last_revision = 0;
                            }
                            if widgets::chip(ui, &theme, "Wrap", self.find.options.wrap).clicked() {
                                self.find.options.wrap = !self.find.options.wrap;
                                self.find.last_revision = 0;
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if widgets::text_button(
                                    ui,
                                    &theme,
                                    if self.find.replace {
                                        "Hide replace"
                                    } else {
                                        "Replace"
                                    },
                                )
                                .clicked()
                                {
                                    self.find.replace = !self.find.replace;
                                }
                            });
                        });
                        if let Some(error) = &self.find.error {
                            ui.label(
                                RichText::new(format!("Invalid pattern: {error}"))
                                    .font(theme.type_scale.label_small.clone())
                                    .color(s.error),
                            );
                        }
                        if self.find.replace {
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                widgets::text_field(
                                    ui,
                                    &theme,
                                    Id::new("replace-field"),
                                    &mut self.find.replacement,
                                    "Replace with",
                                    width - 210.0,
                                );
                                if widgets::tonal_button(ui, &theme, "Replace", None).clicked() {
                                    replace_one = true;
                                }
                                if widgets::filled_button(ui, &theme, "All", None).clicked() {
                                    replace_everything = true;
                                }
                            });
                        }
                    });
            });

        if close {
            self.find.close();
        }
        if let Some(forward) = step {
            let active = self.active;
            if let Some(doc) = self.docs.get_mut(active) {
                self.find.refresh(doc);
                self.find.step(doc, forward);
            }
        }
        if enter {
            let active = self.active;
            if let Some(doc) = self.docs.get_mut(active) {
                self.find.refresh(doc);
                self.find.step(doc, true);
            }
        }
        if replace_one {
            let active = self.active;
            if let Some(doc) = self.docs.get_mut(active) {
                if self.find.replace_current(doc) {
                    self.session_dirty = true;
                }
            }
        }
        if replace_everything {
            let active = self.active;
            if let Some(doc) = self.docs.get_mut(active) {
                let count = self.find.replace_all(doc);
                if count > 0 {
                    self.snackbar = Some(Snackbar {
                        text: format!(
                            "Replaced {count} occurrence{}",
                            if count == 1 { "" } else { "s" }
                        ),
                        created: Instant::now(),
                    });
                    self.session_dirty = true;
                }
            }
        }
    }

    fn empty_state(&mut self, ui: &mut egui::Ui) {
        let theme = self.theme.clone();
        let s = theme.scheme;
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.18);
            widgets::logo(ui, &theme, 84.0);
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
        let Some(doc) = self.active_doc() else {
            return;
        };
        let cursor: CursorInfo = doc.cursor;
        let lines = doc.line_count();
        let words = doc.text.split_whitespace().count();
        let bytes = doc.text.len();
        let multi = doc.multi_cursors.len();
        let encoding = doc.encoding;
        let eol = doc.eol;
        let language = doc.language;

        // Painted by hand so the text sits exactly in the middle of the strip:
        // the panel's layout would otherwise place the row against its bottom.
        let rect = ui
            .max_rect()
            .intersect(ui.clip_rect())
            .intersect(ui.ctx().screen_rect());
        let center_y = rect.center().y;
        let font = theme.type_scale.label_small.clone();
        let painter = ui.painter();

        let mut x = rect.left() + 10.0;
        let put = |x: &mut f32, text: &str, color: Color32| {
            if text.is_empty() {
                return;
            }
            let galley =
                ui.fonts(|fonts| fonts.layout_no_wrap(text.to_owned(), font.clone(), color));
            let size = galley.size();
            painter.galley(Pos2::new(*x, center_y - size.y / 2.0), galley, color);
            *x += size.x;
        };

        put(
            &mut x,
            &format!("Ln {}, Col {}", cursor.line, cursor.column),
            s.on_surface_variant,
        );
        if multi > 1 {
            x += 12.0;
            put(&mut x, &format!("{multi} cursors"), s.primary);
        } else if cursor.selection_chars > 0 {
            x += 12.0;
            put(
                &mut x,
                &format!("Sel {}", cursor.selection_chars),
                s.primary,
            );
        }
        x += 12.0;
        let stats_start = x;
        put(
            &mut x,
            &format!(
                "{lines} lines · {words} words · {}",
                transform::format_bytes(bytes)
            ),
            s.outline,
        );
        let stats_rect = Rect::from_min_max(
            Pos2::new(stats_start - 4.0, rect.top() + 1.0),
            Pos2::new(x + 4.0, rect.bottom() - 1.0),
        );
        if ui
            .interact(stats_rect, Id::new("status-stats"), Sense::click())
            .on_hover_text("Document statistics")
            .clicked()
        {
            self.dialog = Some(Dialog::Stats);
        }

        // Right side: encoding, line endings and language, each opening a menu.
        // Labels are laid out once; the same galley is measured and painted.
        let item_labels: [(&str, MenuKind); 3] = [
            (encoding.label(), MenuKind::Encoding),
            (eol.label(), MenuKind::Eol),
            (language.name(), MenuKind::Language),
        ];
        let galleys: Vec<std::sync::Arc<egui::Galley>> = item_labels
            .iter()
            .map(|(label, _)| {
                ui.fonts(|fonts| {
                    fonts.layout_no_wrap((*label).to_owned(), font.clone(), s.on_surface_variant)
                })
            })
            .collect();
        let gap = 14.0;
        let pad_x = 6.0;
        let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + pad_x * 2.0).collect();
        let mut right = rect.right() - 8.0;
        let mut clicks: Vec<(MenuKind, Rect)> = Vec::new();
        for (index, (_, kind)) in item_labels.iter().enumerate().rev() {
            let width = widths[index];
            let item_rect = Rect::from_min_max(
                Pos2::new(right - width, rect.top() + 1.0),
                Pos2::new(right, rect.bottom() - 1.0),
            );
            right -= width + gap;
            let response = ui.interact(item_rect, Id::new(("status-item", index)), Sense::click());
            if response.hovered() {
                painter.rect_filled(
                    item_rect,
                    widgets::RADIUS_SMALL,
                    s.state_layer(s.on_surface, 24),
                );
            }
            let color = s.on_surface_variant;
            let galley = galleys[index].clone();
            painter.galley(
                Pos2::new(
                    item_rect.center().x - galley.size().x / 2.0,
                    center_y - galley.size().y / 2.0,
                ),
                galley,
                color,
            );
            let _ = color;
            if response.clicked() {
                clicks.push((*kind, item_rect));
            }
        }
        for (kind, anchor) in clicks {
            self.open_menu(kind, anchor, ui);
        }
    }

    // ----------------------------------------------------------------- menus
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

fn truncate(text: &str, max: usize) -> String {
    let mut out: String = text.chars().take(max).collect();
    if text.chars().count() > max {
        out.push_str("...");
    }
    out
}
