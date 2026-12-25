use super::*;

impl NotepadApp {
    /// Ctrl + mouse wheel zooms the editor text. The wheel events are consumed so
    /// the editor does not also scroll while zooming.
    pub(super) fn handle_zoom(&mut self, ctx: &egui::Context) {
        let mut steps = 0.0_f32;
        ctx.input(|input| {
            for event in &input.events {
                if let egui::Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                } = event
                {
                    if modifiers.ctrl || modifiers.command {
                        steps += match unit {
                            egui::MouseWheelUnit::Line => delta.y,
                            egui::MouseWheelUnit::Page => delta.y * 10.0,
                            egui::MouseWheelUnit::Point => delta.y / 50.0,
                        };
                    }
                }
            }
        });
        if steps.abs() < 0.001 {
            return;
        }
        ctx.input_mut(|input| {
            input.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::MouseWheel { modifiers, .. }
                        if modifiers.ctrl || modifiers.command
                )
            });
        });

        let current = self.settings.editor_font_size;
        // About 10 % per wheel notch, snapped to half points.
        let factor = (steps * 0.1).exp();
        let next = ((current * factor).clamp(9.0, 32.0) * 2.0).round() / 2.0;
        if (next - current).abs() > 0.01 {
            self.settings.editor_font_size = next;
            self.snackbar = Some(Snackbar {
                text: format!("Font size {next:.1} pt"),
                created: Instant::now(),
            });
        }
    }

    pub(super) fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() {
            if ctx.input(|input| pressed(input, Key::Escape)) {
                self.dialog = None;
                self.close_all_pending = false;
            }
            return;
        }
        let text_field_focused = self.find.has_text_focus(ctx)
            || self.active_doc().is_some_and(|doc| {
                doc.language == Language::Xml
                    && self.xml_views.get(&doc.id).is_some_and(|view| view.open)
                    && ctx.memory(|memory| memory.has_focus(xml::filter_id(doc.id)))
            });
        let mut action: Option<Action> = None;
        let mut modifiers = Modifiers::NONE;
        let mut restore_editor_focus = false;
        ctx.input(|input| {
            let m = input.modifiers;
            modifiers = m;
            if m.ctrl && m.shift {
                if pressed(input, Key::S) {
                    action = Some(Action::SaveAs);
                } else if pressed(input, Key::W) {
                    action = Some(Action::CloseAll);
                } else if pressed(input, Key::T) {
                    action = Some(Action::ReopenClosedTab);
                } else if pressed(input, Key::K) {
                    action = Some(Action::DeleteLine);
                } else if pressed(input, Key::Tab) {
                    action = Some(Action::PrevTab);
                } else if pressed(input, Key::F) {
                    action = Some(Action::FindInFiles);
                } else if pressed(input, Key::P) {
                    action = Some(Action::CommandPalette);
                } else if pressed(input, Key::L) {
                    action = Some(Action::SelectAllOccurrences);
                } else if pressed(input, Key::Z) {
                    action = Some(Action::Redo);
                }
            } else if m.ctrl && m.alt {
                if pressed(input, Key::ArrowUp) {
                    action = Some(Action::AddCursorAbove);
                } else if pressed(input, Key::ArrowDown) {
                    action = Some(Action::AddCursorBelow);
                }
            } else if m.ctrl {
                if pressed(input, Key::N) {
                    action = Some(Action::New);
                } else if pressed(input, Key::O) {
                    action = Some(Action::Open);
                } else if pressed(input, Key::S) {
                    action = Some(Action::Save);
                } else if pressed(input, Key::W) {
                    action = Some(Action::CloseTab);
                } else if pressed(input, Key::Z) {
                    action = Some(Action::Undo);
                } else if pressed(input, Key::Y) {
                    action = Some(Action::Redo);
                } else if pressed(input, Key::F) {
                    action = Some(Action::Find);
                } else if pressed(input, Key::H) {
                    action = Some(Action::Replace);
                } else if pressed(input, Key::G) {
                    action = Some(Action::GoToLine);
                } else if pressed(input, Key::D) {
                    action = Some(Action::DuplicateLine);
                } else if pressed(input, Key::Slash) {
                    action = Some(Action::ToggleComment);
                } else if pressed(input, Key::Tab) {
                    action = Some(Action::NextTab);
                } else if pressed(input, Key::Plus) || pressed(input, Key::Equals) {
                    action = Some(Action::ZoomIn);
                } else if pressed(input, Key::Minus) {
                    action = Some(Action::ZoomOut);
                } else if pressed(input, Key::Num0) {
                    action = Some(Action::ZoomReset);
                } else if pressed(input, Key::Comma) {
                    action = Some(Action::Settings);
                }
            } else if m.alt {
                if pressed(input, Key::Z) {
                    action = Some(Action::ToggleWrap);
                } else if pressed(input, Key::ArrowUp) {
                    action = Some(Action::MoveLineUp);
                } else if pressed(input, Key::ArrowDown) {
                    action = Some(Action::MoveLineDown);
                }
            } else if pressed(input, Key::F3) {
                action = Some(if m.shift {
                    Action::FindPrev
                } else {
                    Action::FindNext
                });
            } else if pressed(input, Key::F1) {
                action = Some(Action::Shortcuts);
            } else if pressed(input, Key::F10) {
                action = Some(Action::Menu);
            } else if pressed(input, Key::F11) {
                action = Some(Action::ToggleZenMode);
            } else if pressed(input, Key::Escape) {
                if self.dialog.is_some() {
                    self.dialog = None;
                } else if self.menu.is_some() {
                    self.menu = None;
                } else if self.find.open {
                    self.find.close();
                    restore_editor_focus = true;
                } else if self.diff_pair.is_some() {
                    self.diff_pair = None;
                } else if self.zen_mode {
                    self.zen_mode = false;
                }
            }
        });
        if restore_editor_focus {
            self.focus_editor(ctx);
        }
        if let Some(action) = action.filter(|action| {
            !text_field_focused
                || !matches!(
                    action,
                    Action::Undo
                        | Action::Redo
                        | Action::DuplicateLine
                        | Action::DeleteLine
                        | Action::ToggleComment
                        | Action::MoveLineUp
                        | Action::MoveLineDown
                        | Action::SelectAllOccurrences
                        | Action::AddCursorAbove
                        | Action::AddCursorBelow
                )
        }) {
            self.do_action(action, ctx);
        }
        // Consume the keys that opened actions so TextEdit does not also see them.
        if modifiers.ctrl {
            for key in [
                Key::N,
                Key::O,
                Key::S,
                Key::W,
                Key::Z,
                Key::Y,
                Key::F,
                Key::H,
                Key::G,
                Key::D,
                Key::P,
                Key::L,
                Key::Slash,
            ] {
                if text_field_focused
                    && matches!(key, Key::Z | Key::Y | Key::D | Key::L | Key::Slash)
                {
                    continue;
                }
                ctx.input_mut(|i| {
                    i.consume_key(Modifiers::CTRL, key);
                    i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, key);
                });
            }
        }
    }

    pub(super) fn do_action(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::New => self.new_document(),
            Action::Open => self.open_dialog(),
            Action::OpenFolder => self.open_folder_dialog(),
            Action::Save => {
                let index = self.active;
                self.save_document(index);
            }
            Action::SaveAs => {
                let index = self.active;
                self.save_document_as(index);
            }
            Action::Reload => {
                if let Some(doc) = self.active_doc_mut() {
                    if let Err(error) = doc.reload() {
                        self.dialog = Some(Dialog::Error {
                            title: "Cannot reload file".to_owned(),
                            message: error.to_string(),
                        });
                    } else {
                        self.find.last_revision = 0;
                    }
                }
            }
            Action::CloseTab => {
                let index = self.active;
                self.close_tab(index);
            }
            Action::CloseAll => self.close_all(),
            Action::ReopenClosedTab => self.reopen_closed_tab(),
            Action::Exit => {
                self.persist_session();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Action::Undo => {
                if let Some(doc) = self.active_doc_mut() {
                    if doc.undo() {
                        self.find.last_revision = 0;
                        self.session_dirty = true;
                    }
                }
            }
            Action::Redo => {
                if let Some(doc) = self.active_doc_mut() {
                    if doc.redo() {
                        self.find.last_revision = 0;
                        self.session_dirty = true;
                    }
                }
            }
            Action::DuplicateLine => {
                if let Some(doc) = self.active_doc_mut() {
                    editor::duplicate_line(doc);
                }
            }
            Action::DeleteLine => {
                if let Some(doc) = self.active_doc_mut() {
                    editor::delete_line(doc);
                }
            }
            Action::ToggleComment => {
                if let Some(doc) = self.active_doc_mut() {
                    editor::toggle_comment(doc);
                }
            }
            Action::MoveLineUp => {
                if let Some(doc) = self.active_doc_mut() {
                    editor::move_line(doc, true);
                }
            }
            Action::MoveLineDown => {
                if let Some(doc) = self.active_doc_mut() {
                    editor::move_line(doc, false);
                }
            }
            Action::SelectAll => {
                if let Some(doc) = self.active_doc_mut() {
                    editor::select_all(doc);
                }
                let id = self.active_doc().map(|d| Id::new(("editor", d.id)));
                if let Some(id) = id {
                    ctx.memory_mut(|m| m.request_focus(id));
                }
            }
            Action::SelectAllOccurrences => {
                if let Some(doc) = self.active_doc_mut() {
                    let count = editor::select_all_occurrences(doc);
                    if count > 1 {
                        self.snackbar = Some(Snackbar {
                            text: format!("{count} cursors active (Esc to exit)"),
                            created: Instant::now(),
                        });
                    }
                }
            }
            Action::AddCursorAbove => {
                if let Some(doc) = self.active_doc_mut() {
                    editor::add_cursor_vertical(doc, false);
                }
            }
            Action::AddCursorBelow => {
                if let Some(doc) = self.active_doc_mut() {
                    editor::add_cursor_vertical(doc, true);
                }
            }
            Action::Find => {
                self.find.open = true;
                self.find.replace = false;
                self.find.focus_query = true;
                self.find.last_revision = 0;
            }
            Action::Replace => {
                self.find.open = true;
                self.find.replace = true;
                self.find.focus_query = true;
                self.find.last_revision = 0;
            }
            Action::FindNext => {
                self.find.open = true;
                let active = self.active;
                if let Some(doc) = self.docs.get_mut(active) {
                    self.find.refresh(doc);
                    self.find.step(doc, true);
                }
            }
            Action::FindPrev => {
                self.find.open = true;
                let active = self.active;
                if let Some(doc) = self.docs.get_mut(active) {
                    self.find.refresh(doc);
                    self.find.step(doc, false);
                }
            }
            Action::GoToLine => {
                let value = self
                    .active_doc()
                    .map(|d| d.cursor.line.to_string())
                    .unwrap_or_default();
                self.dialog = Some(Dialog::GoToLine { value });
            }
            Action::FindInFiles => {
                self.side = Side::Search;
                self.side_open = true;
            }
            Action::ToggleWrap => {
                self.settings.word_wrap = !self.settings.word_wrap;
                if let Some(doc) = self.active_doc_mut() {
                    doc.scroll_to_byte = Some(doc.byte_of(doc.cursor.line, doc.cursor.column));
                }
                self.session_dirty = true;
                self.snackbar = Some(Snackbar {
                    text: format!(
                        "Word wrap {}",
                        if self.settings.word_wrap { "on" } else { "off" }
                    ),
                    created: Instant::now(),
                });
            }
            Action::ToggleLineNumbers => {
                self.settings.line_numbers = !self.settings.line_numbers;
            }
            Action::ToggleZenMode => {
                self.zen_mode = !self.zen_mode;
                self.snackbar = Some(Snackbar {
                    text: if self.zen_mode {
                        "Zen mode on (F11 or Esc to exit)".to_owned()
                    } else {
                        "Zen mode off".to_owned()
                    },
                    created: Instant::now(),
                });
            }
            Action::ToggleAlwaysOnTop => {
                self.settings.always_on_top = !self.settings.always_on_top;
                self.snackbar = Some(Snackbar {
                    text: if self.settings.always_on_top {
                        "Always on top enabled".to_owned()
                    } else {
                        "Always on top disabled".to_owned()
                    },
                    created: Instant::now(),
                });
            }
            Action::TogglePreview => {
                self.preview_open = !self.preview_open;
                if !self.preview_open {
                    self.narrow_preview_visible = false;
                    if !self.find.has_text_focus(ctx) {
                        self.focus_editor(ctx);
                    }
                }
            }
            Action::ToggleTheme => {
                self.settings.dark_mode = !self.settings.dark_mode;
                self.session_dirty = true;
            }
            Action::CompareTabs => {
                if self.docs.len() < 2 {
                    self.snackbar = Some(Snackbar {
                        text: "Open at least two tabs to compare".to_owned(),
                        created: Instant::now(),
                    });
                } else {
                    let other = if self.active == 0 { 1 } else { 0 };
                    self.dialog = Some(Dialog::PickDiff { other });
                }
            }
            Action::TogglePinTab => {
                let idx = self.active;
                self.toggle_pin_tab(idx);
            }
            Action::ShowStats => {
                self.dialog = Some(Dialog::Stats);
            }
            Action::CommandPalette => {
                self.dialog = Some(Dialog::CommandPalette {
                    query: String::new(),
                    selected: 0,
                    focus: true,
                });
            }
            Action::SortLinesAsc => self.apply_transform(|s| transform::sort_lines(s, false)),
            Action::SortLinesDesc => self.apply_transform(|s| transform::sort_lines(s, true)),
            Action::RemoveDuplicateLines => self.apply_transform(transform::remove_duplicate_lines),
            Action::RemoveEmptyLines => self.apply_transform(transform::remove_empty_lines),
            Action::TrimTrailingSpaces => self.apply_transform(transform::trim_trailing_whitespace),
            Action::Uppercase => self.apply_transform(|s| s.to_uppercase()),
            Action::Lowercase => self.apply_transform(|s| s.to_lowercase()),
            Action::TitleCase => self.apply_transform(transform::to_title_case),
            Action::ToggleSnakeCamel => self.apply_transform(transform::toggle_snake_camel),
            Action::FormatJson => self.apply_json_transform(true),
            Action::MinifyJson => self.apply_json_transform(false),
            Action::ZoomIn => {
                self.settings.editor_font_size = (self.settings.editor_font_size + 1.0).min(32.0);
            }
            Action::ZoomOut => {
                self.settings.editor_font_size = (self.settings.editor_font_size - 1.0).max(9.0);
            }
            Action::ZoomReset => self.settings.editor_font_size = 14.0,
            Action::Settings => {
                self.dialog = Some(Dialog::Settings {
                    draft: self.settings.clone(),
                })
            }
            Action::About => self.dialog = Some(Dialog::About),
            Action::Shortcuts => self.dialog = Some(Dialog::Shortcuts),
            Action::Menu => {
                let anchor = Rect::from_min_size(Pos2::new(6.0, 40.0), Vec2::splat(28.0));
                self.anchor_rect = anchor;
                self.menu_pos = anchor.left_bottom();
                self.menu = Some(MenuKind::Main);
            }
            Action::NextTab => {
                if !self.docs.is_empty() {
                    self.active = (self.active + 1) % self.docs.len();
                }
            }
            Action::PrevTab => {
                if !self.docs.is_empty() {
                    self.active = (self.active + self.docs.len() - 1) % self.docs.len();
                }
            }
        }
    }

    fn apply_transform(&mut self, func: impl FnOnce(&str) -> String) {
        let Some(doc) = self.active_doc_mut() else {
            return;
        };
        let before = doc.text.clone();
        let cursor_before = doc
            .selection
            .map(|(a, b)| a.min(b))
            .unwrap_or(0)
            .min(doc.text.len());
        if let Some((a, b)) = doc.selection.filter(|(a, b)| b > a) {
            let a = doc.snap(a);
            let b = doc.snap(b).max(a);
            let replaced = func(&doc.text[a..b]);
            doc.text.replace_range(a..b, &replaced);
            doc.edited();
            let end = a + replaced.len();
            doc.record_change(&before, cursor_before, end);
            doc.requested_selection = Some((a, end));
        } else {
            let replaced = func(&doc.text);
            doc.set_text(replaced);
            doc.record_change(&before, cursor_before, 0);
            doc.requested_selection = Some((0, 0));
        }
        self.find.last_revision = 0;
        self.session_dirty = true;
    }

    fn apply_json_transform(&mut self, pretty: bool) {
        let tab_width = self.settings.tab_width;
        let Some(doc) = self.active_doc_mut() else {
            return;
        };
        let result = if pretty {
            transform::format_json(&doc.text, tab_width)
        } else {
            transform::minify_json(&doc.text)
        };
        match result {
            Ok(formatted) => {
                let before = doc.text.clone();
                doc.set_text(formatted);
                doc.record_change(&before, 0, 0);
                doc.requested_selection = Some((0, 0));
                self.find.last_revision = 0;
                self.session_dirty = true;
                self.snackbar = Some(Snackbar {
                    text: if pretty {
                        "JSON formatted".to_owned()
                    } else {
                        "JSON minified".to_owned()
                    },
                    created: Instant::now(),
                });
            }
            Err(err) => {
                self.dialog = Some(Dialog::Error {
                    title: "Invalid JSON".to_owned(),
                    message: err,
                });
            }
        }
    }

    pub(super) fn toggle_pin_tab(&mut self, index: usize) {
        let Some(doc) = self.docs.get_mut(index) else {
            return;
        };
        doc.pinned = !doc.pinned;
        let target_id = doc.id;
        let active_id = self.docs.get(self.active).map(|d| d.id);
        // Keep pinned tabs grouped on the left while preserving relative order.
        let mut pinned: Vec<Document> = Vec::new();
        let mut unpinned: Vec<Document> = Vec::new();
        for d in self.docs.drain(..) {
            if d.pinned {
                pinned.push(d);
            } else {
                unpinned.push(d);
            }
        }
        self.docs.extend(pinned);
        self.docs.extend(unpinned);
        if let Some(aid) = active_id {
            if let Some(pos) = self.docs.iter().position(|d| d.id == aid) {
                self.active = pos;
            }
        } else if let Some(pos) = self.docs.iter().position(|d| d.id == target_id) {
            self.active = pos;
        }
        self.session_dirty = true;
    }

    pub(super) fn close_others(&mut self, keep_index: usize) {
        let Some(keep_id) = self.docs.get(keep_index).map(|d| d.id) else {
            return;
        };
        let dirty_other = self
            .docs
            .iter()
            .enumerate()
            .find(|(_, d)| d.id != keep_id && !d.pinned && d.is_dirty())
            .map(|(i, _)| i);
        if let Some(idx) = dirty_other {
            self.dialog = Some(Dialog::ConfirmClose { index: idx });
            return;
        }
        let mut kept = Vec::new();
        for mut doc in self.docs.drain(..) {
            if doc.id == keep_id || doc.pinned {
                kept.push(doc);
            } else {
                self.highlight.forget(doc.id);
                session::remove_backup(&format!("{}.txt", doc.id));
                if let Some(old) = doc.backup_name.take() {
                    session::remove_backup(&old);
                }
            }
        }
        self.docs = kept;
        self.active = self.docs.iter().position(|d| d.id == keep_id).unwrap_or(0);
        self.session_dirty = true;
    }

    // ---------------------------------------------------------------- chrome
}
