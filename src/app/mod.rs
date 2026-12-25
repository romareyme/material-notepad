//! Application shell: Material You chrome, document management, commands.

mod actions;
mod dialogs;
mod find_bar;
mod menus;
mod panels;
mod workspace;
mod xml;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, Frame, Id, Key, Layout, Margin, Modifiers, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, Vec2,
};

use crate::document::{Document, Encoding, Eol};
use crate::editor::{self, EditorPrefs, HighlightCache};
use crate::files::{find_in_files, FileHit, FileTree};
use crate::highlight::Language;
use crate::preview;
use crate::search::{next_match, Finder, SearchOptions};
use crate::session::{self, Session, SessionFile, Settings};
use crate::theme::{Theme, SEEDS};
use crate::transform;
use crate::widgets;

enum Side {
    Files,
    Search,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    Main,
    ViewOptions,
    Tabs,
    Encoding,
    Eol,
    Language,
    Tab,
}

/// Snapshot of a closed tab, enough to rebuild it via "Reopen closed tab".
struct ClosedTab {
    path: Option<PathBuf>,
    /// Backup file holding the buffer text at close time.
    backup: String,
    line: usize,
    column: usize,
    encoding: Encoding,
    eol: Eol,
    language: Language,
    pinned: bool,
}

enum Dialog {
    Settings {
        draft: Settings,
    },
    About,
    Shortcuts,
    GoToLine {
        value: String,
    },
    ConfirmClose {
        index: usize,
    },
    Error {
        title: String,
        message: String,
    },
    CommandPalette {
        query: String,
        selected: usize,
        focus: bool,
    },
    PickDiff {
        other: usize,
    },
    Stats,
}

struct Snackbar {
    text: String,
    created: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    New,
    Open,
    OpenFolder,
    Save,
    SaveAs,
    Reload,
    CloseTab,
    CloseAll,
    ReopenClosedTab,
    Exit,
    Undo,
    Redo,
    DuplicateLine,
    DeleteLine,
    ToggleComment,
    MoveLineUp,
    MoveLineDown,
    SelectAll,
    SelectAllOccurrences,
    AddCursorAbove,
    AddCursorBelow,
    Find,
    Replace,
    FindNext,
    FindPrev,
    GoToLine,
    FindInFiles,
    ToggleWrap,
    ToggleLineNumbers,
    ToggleZenMode,
    ToggleAlwaysOnTop,
    TogglePreview,
    ToggleTheme,
    CompareTabs,
    TogglePinTab,
    ShowStats,
    CommandPalette,
    SortLinesAsc,
    SortLinesDesc,
    RemoveDuplicateLines,
    RemoveEmptyLines,
    TrimTrailingSpaces,
    Uppercase,
    Lowercase,
    TitleCase,
    ToggleSnakeCamel,
    FormatJson,
    MinifyJson,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Settings,
    About,
    Shortcuts,
    NextTab,
    PrevTab,
    Menu,
}

struct FindState {
    open: bool,
    replace: bool,
    query: String,
    replacement: String,
    options: SearchOptions,
    matches: Vec<std::ops::Range<usize>>,
    current: Option<usize>,
    error: Option<String>,
    focus_query: bool,
    finder: Finder,
    last_query: String,
    last_options: SearchOptions,
    last_revision: u64,
    last_doc: u64,
}

impl FindState {
    const QUERY_ID: &'static str = "find-query";
    const REPLACEMENT_ID: &'static str = "replace-field";

    fn has_text_focus(&self, ctx: &egui::Context) -> bool {
        self.open
            && ctx.memory(|m| {
                m.has_focus(Id::new(Self::QUERY_ID))
                    || (self.replace && m.has_focus(Id::new(Self::REPLACEMENT_ID)))
            })
    }

    fn new() -> Self {
        Self {
            open: false,
            replace: false,
            query: String::new(),
            replacement: String::new(),
            options: SearchOptions::default(),
            matches: Vec::new(),
            current: None,
            error: None,
            focus_query: false,
            finder: Finder::new(),
            last_query: String::new(),
            last_options: SearchOptions::default(),
            last_revision: 0,
            last_doc: 0,
        }
    }

    fn refresh(&mut self, doc: &Document) {
        if !self.open {
            return;
        }
        if self.last_query == self.query
            && self.last_options == self.options
            && self.last_revision == doc.revision
            && self.last_doc == doc.id
        {
            return;
        }
        let changed_query = self.last_doc != doc.id
            || self.last_query != self.query
            || self.last_options != self.options;
        self.matches = self.finder.matches(&doc.text, &self.query, &self.options);
        self.error = self.finder.error().map(str::to_owned);
        self.last_query = self.query.clone();
        self.last_options = self.options.clone();
        self.last_revision = doc.revision;
        self.last_doc = doc.id;
        if self.matches.is_empty() {
            self.current = None;
        } else if changed_query || self.current.is_none_or(|c| c >= self.matches.len()) {
            self.current = Some(0);
        }
    }

    /// Close the bar and drop the highlights it painted.
    fn close(&mut self) {
        self.open = false;
        self.focus_query = false;
        self.matches.clear();
        self.current = None;
        self.last_revision = 0;
    }

    fn step(&mut self, doc: &mut Document, forward: bool) {
        if self.matches.is_empty() {
            return;
        }
        let from = doc
            .selection
            .map(|(a, b)| if forward { b } else { a })
            .unwrap_or(0);
        if let Some(index) = next_match(&self.matches, from, forward, self.options.wrap) {
            self.current = Some(index);
            let range = self.matches[index].clone();
            doc.requested_selection = Some((range.start, range.end));
            doc.selection = Some((range.start, range.end));
            doc.scroll_to_byte = Some(range.start);
        }
    }

    fn replace_current(&mut self, doc: &mut Document) -> bool {
        let Some(index) = self.current else {
            return false;
        };
        let Some(range) = self.matches.get(index).cloned() else {
            return false;
        };
        let replacement = match self.finder.replace_match(
            &doc.text[range.clone()],
            &self.query,
            &self.options,
            &self.replacement,
        ) {
            Ok(text) => text,
            Err(error) => {
                self.error = Some(error);
                return false;
            }
        };
        let before = doc.text.clone();
        let cursor_before = range.start;
        doc.text.replace_range(range.clone(), &replacement);
        doc.edited();
        let cursor = (range.start + replacement.len()).min(doc.text.len());
        doc.record_change(&before, cursor_before, cursor);
        doc.requested_selection = Some((cursor, cursor));
        self.last_revision = 0;
        self.refresh(doc);
        self.current = next_match(&self.matches, cursor, true, true);
        true
    }

    fn replace_all(&mut self, doc: &mut Document) -> usize {
        if self.matches.is_empty() {
            return 0;
        }
        let replacement = self.replacement.clone();
        match self
            .finder
            .replace_all(&doc.text, &self.query, &self.options, &replacement)
        {
            Ok(text) => {
                let count = self.matches.len();
                let before = doc.text.clone();
                doc.set_text(text);
                doc.record_change(&before, 0, 0);
                self.last_revision = 0;
                self.refresh(doc);
                self.current = None;
                self.error = None;
                count
            }
            Err(error) => {
                self.error = Some(error);
                0
            }
        }
    }
}

struct SearchState {
    query: String,
    options: SearchOptions,
    results: Vec<FileHit>,
    message: Option<String>,
    receiver: Option<Receiver<Result<Vec<FileHit>, String>>>,
    cancel: Option<Arc<AtomicBool>>,
    searched: bool,
}

impl SearchState {
    fn new() -> Self {
        Self {
            query: String::new(),
            options: SearchOptions::default(),
            results: Vec::new(),
            message: None,
            receiver: None,
            cancel: None,
            searched: false,
        }
    }
}

pub struct NotepadApp {
    docs: Vec<Document>,
    active: usize,
    next_doc_id: u64,
    untitled_counter: usize,
    settings: Settings,
    system_accent: Option<[u8; 3]>,
    theme: Theme,
    theme_signature: Option<(bool, [u8; 3], f32, f32)>,
    find: FindState,
    search: SearchState,
    side: Side,
    side_open: bool,
    zen_mode: bool,
    preview_open: bool,
    xml_views: std::collections::HashMap<u64, xml::XmlView>,
    narrow_preview_visible: bool,
    diff_pair: Option<(usize, usize)>,
    applied_topmost: Option<bool>,
    dragging_tab: Option<usize>,
    tree: Option<FileTree>,
    expanded: std::collections::HashSet<PathBuf>,
    dialog: Option<Dialog>,
    menu: Option<MenuKind>,
    menu_tab: usize,
    menu_pos: Pos2,
    menu_rect: Rect,
    anchor_rect: Rect,
    snackbar: Option<Snackbar>,
    highlight: HighlightCache,
    last_session_save: Instant,
    last_auto_save: Instant,
    last_poll: Instant,
    /// Set when the session on disk is out of date; cleared by persist_session.
    session_dirty: bool,
    close_all_pending: bool,
    /// Recently closed tabs, oldest first, for "Reopen closed tab".
    closed_tabs: Vec<ClosedTab>,
    window_title: String,
    /// Document that last received keyboard focus; a change re-focuses the editor.
    focused_doc: Option<u64>,
}

impl NotepadApp {
    pub fn new(cc: &eframe::CreationContext<'_>, settings: Settings, files: Vec<PathBuf>) -> Self {
        let mut app =
            Self::from_settings(&cc.egui_ctx, settings, session::read_windows_accent_color());
        if files.is_empty() {
            app.restore_session();
        } else {
            app.open_startup_files(files);
        }
        app
    }

    fn from_settings(
        ctx: &egui::Context,
        settings: Settings,
        system_accent: Option<[u8; 3]>,
    ) -> Self {
        let seed_color = settings.effective_seed_color(system_accent);
        let theme = Theme::new(
            settings.dark_mode,
            seed_color,
            settings.ui_scale,
            settings.editor_font_size,
        );
        theme.apply(ctx);

        Self {
            docs: Vec::new(),
            active: 0,
            next_doc_id: 1,
            untitled_counter: 0,
            theme_signature: Some((
                settings.dark_mode,
                [seed_color.r(), seed_color.g(), seed_color.b()],
                settings.ui_scale,
                settings.editor_font_size,
            )),
            system_accent,
            settings,
            theme,
            find: FindState::new(),
            search: SearchState::new(),
            side: Side::Files,
            side_open: false,
            zen_mode: false,
            preview_open: false,
            xml_views: Default::default(),
            narrow_preview_visible: false,
            diff_pair: None,
            applied_topmost: None,
            dragging_tab: None,
            tree: None,
            expanded: std::collections::HashSet::new(),
            dialog: None,
            menu: None,
            menu_tab: 0,
            menu_pos: Pos2::ZERO,
            menu_rect: Rect::NOTHING,
            anchor_rect: Rect::NOTHING,
            snackbar: None,
            highlight: HighlightCache::default(),
            last_session_save: Instant::now(),
            last_auto_save: Instant::now(),
            last_poll: Instant::now(),
            session_dirty: true,
            close_all_pending: false,
            closed_tabs: Vec::new(),
            window_title: String::new(),
            focused_doc: None,
        }
    }

    /// Open files or folders passed on the command line instead of the previous session.
    fn open_startup_files(&mut self, files: Vec<PathBuf>) {
        for path in files {
            if path.is_dir() {
                self.settings.last_folder = Some(path.to_string_lossy().into_owned());
                self.expanded.clear();
                self.expanded.insert(path.clone());
                self.tree = Some(FileTree::new(path));
                self.side = Side::Files;
                self.side_open = true;
            } else {
                self.open_path(path);
            }
        }
        if self.docs.is_empty() {
            self.new_document();
        }
    }

    fn restore_session(&mut self) {
        if !self.settings.restore_session {
            self.new_document();
            return;
        }
        let saved = session::load_session();
        for file in saved.files {
            let mut restored = None;
            if let Some(path) = &file.path {
                if let Ok(mut doc) = Document::from_path(self.next_doc_id, Path::new(path)) {
                    if let Some(backup) = &file.backup {
                        if let Some(text) = session::read_backup(backup) {
                            doc.set_text(text);
                            doc.saved_revision = 0;
                            doc.backup_name = Some(backup.clone());
                        }
                    }
                    restored = Some(doc);
                }
            } else if let Some(backup) = &file.backup {
                if let Some(text) = session::read_backup(backup) {
                    let mut doc = Document::untitled(self.next_doc_id, self.untitled_counter + 1);
                    self.untitled_counter += 1;
                    doc.set_text(text);
                    doc.saved_revision = 0;
                    doc.backup_name = Some(backup.clone());
                    restored = Some(doc);
                }
            }
            if let Some(mut doc) = restored {
                self.next_doc_id += 1;
                if doc.is_dirty() {
                    doc.encoding = file.encoding;
                    doc.eol = file.eol;
                }
                doc.pinned = file.pinned;
                let byte = doc.byte_of(file.line.max(1), file.column.max(1));
                doc.requested_selection = Some((byte, byte));
                doc.selection = Some((byte, byte));
                doc.update_cursor(byte, None);
                doc.scroll_to_byte = Some(byte);
                self.docs.push(doc);
            }
        }
        if self.docs.is_empty() {
            self.new_document();
        } else {
            self.active = saved.active.min(self.docs.len().saturating_sub(1));
        }
        if let Some(folder) = &self.settings.last_folder {
            let path = PathBuf::from(folder);
            if path.is_dir() {
                self.tree = Some(FileTree::new(path));
                self.expanded.insert(PathBuf::from(folder));
            }
        }
    }

    fn active_doc(&self) -> Option<&Document> {
        self.docs.get(self.active)
    }

    fn active_doc_mut(&mut self) -> Option<&mut Document> {
        self.docs.get_mut(self.active)
    }

    fn new_document(&mut self) {
        self.untitled_counter += 1;
        let doc = Document::untitled(self.next_doc_id, self.untitled_counter);
        self.next_doc_id += 1;
        self.docs.push(doc);
        self.active = self.docs.len() - 1;
        self.dialog = None;
        self.session_dirty = true;
    }

    fn open_path(&mut self, path: PathBuf) {
        if let Some(index) = self
            .docs
            .iter()
            .position(|d| d.path.as_deref() == Some(path.as_path()))
        {
            self.active = index;
            return;
        }
        match Document::from_path(self.next_doc_id, &path) {
            Ok(mut doc) => {
                self.next_doc_id += 1;
                doc.requested_selection = Some((0, 0));
                self.docs.push(doc);
                self.active = self.docs.len() - 1;
                self.settings.push_recent(&path);
                self.settings.last_folder = path
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .or_else(|| self.settings.last_folder.clone());
                self.session_dirty = true;
            }
            Err(error) => {
                self.dialog = Some(Dialog::Error {
                    title: "Cannot open file".to_owned(),
                    message: format!("{}\n\n{error}", path.display()),
                });
            }
        }
    }

    fn open_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new()
            .add_filter(
                "Text and code",
                &[
                    "txt", "md", "rs", "c", "h", "cpp", "hpp", "cs", "java", "py", "js", "ts",
                    "json", "toml", "yaml", "yml", "xml", "html", "css", "scss", "ini", "cfg",
                    "log", "sh", "bat", "ps1", "sql", "lua", "rb", "go", "php", "swift", "kt",
                ],
            )
            .add_filter("All files", &["*"]);
        if let Some(folder) = &self.settings.last_folder {
            dialog = dialog.set_directory(folder);
        }
        if let Some(path) = dialog.pick_file() {
            self.open_path(path);
        }
    }

    fn open_folder_dialog(&mut self) {
        let mut dialog = rfd::FileDialog::new();
        if let Some(folder) = &self.settings.last_folder {
            dialog = dialog.set_directory(folder);
        }
        if let Some(folder) = dialog.pick_folder() {
            self.settings.last_folder = Some(folder.to_string_lossy().into_owned());
            self.tree = Some(FileTree::new(folder.clone()));
            self.expanded.clear();
            self.expanded.insert(folder);
            self.side = Side::Files;
            self.side_open = true;
        }
    }

    fn save_document(&mut self, index: usize) -> bool {
        let needs_path = self
            .docs
            .get(index)
            .map(|d| d.path.is_none())
            .unwrap_or(false);
        if needs_path {
            return self.save_document_as(index);
        }
        let result = self.docs[index].save();
        match result {
            Ok(()) => {
                let path = self.docs[index].path.clone();
                if let Some(path) = path {
                    self.settings.push_recent(&path);
                }
                session::remove_backup(&format!("{}.txt", self.docs[index].id));
                if let Some(old_backup) = self.docs[index].backup_name.take() {
                    session::remove_backup(&old_backup);
                }
                let name = self.docs[index].title.clone();
                self.snackbar = Some(Snackbar {
                    text: format!("Saved {name}"),
                    created: Instant::now(),
                });
                true
            }
            Err(error) => {
                self.dialog = Some(Dialog::Error {
                    title: "Cannot save file".to_owned(),
                    message: error.to_string(),
                });
                false
            }
        }
    }

    fn save_document_as(&mut self, index: usize) -> bool {
        let mut dialog = rfd::FileDialog::new();
        if let Some(path) = &self.docs[index].path {
            if let Some(parent) = path.parent() {
                dialog = dialog.set_directory(parent);
            }
            dialog = dialog.set_file_name(&self.docs[index].title);
        } else if let Some(folder) = &self.settings.last_folder {
            dialog = dialog.set_directory(folder);
        }
        let Some(path) = dialog.save_file() else {
            return false;
        };
        match self.docs[index].save_as(&path) {
            Ok(()) => {
                self.settings.push_recent(&path);
                session::remove_backup(&format!("{}.txt", self.docs[index].id));
                if let Some(old_backup) = self.docs[index].backup_name.take() {
                    session::remove_backup(&old_backup);
                }
                self.snackbar = Some(Snackbar {
                    text: format!("Saved {}", self.docs[index].title),
                    created: Instant::now(),
                });
                true
            }
            Err(error) => {
                self.dialog = Some(Dialog::Error {
                    title: "Cannot save file".to_owned(),
                    message: error.to_string(),
                });
                false
            }
        }
    }

    fn close_tab(&mut self, index: usize) {
        if index >= self.docs.len() {
            return;
        }
        if self.docs[index].is_dirty() {
            self.dialog = Some(Dialog::ConfirmClose { index });
            return;
        }
        self.remove_doc(index);
    }

    fn remove_doc(&mut self, index: usize) {
        if index >= self.docs.len() {
            return;
        }
        let mut doc = self.docs.remove(index);
        let id = doc.id;
        self.highlight.forget(id);
        self.xml_views.remove(&id);
        session::remove_backup(&format!("{id}.txt"));
        if let Some(old_backup) = doc.backup_name.take() {
            session::remove_backup(&old_backup);
        }
        // Snapshot for "Reopen closed tab" (the old backups were just removed,
        // so the buffer is re-persisted under the same id).
        self.snapshot_closed(&doc);
        self.session_dirty = true;
        if self.docs.is_empty() {
            self.new_document();
            return;
        }
        if self.active >= self.docs.len() {
            self.active = self.docs.len() - 1;
        } else if index < self.active {
            self.active -= 1;
        }
    }

    /// Record a closed document so "Reopen closed tab" can rebuild it.
    fn snapshot_closed(&mut self, doc: &Document) {
        if let Some(backup) = session::write_backup(doc.id, &doc.text) {
            self.closed_tabs.push(ClosedTab {
                path: doc.path.clone(),
                backup,
                line: doc.cursor.line,
                column: doc.cursor.column,
                encoding: doc.encoding,
                eol: doc.eol,
                language: doc.language,
                pinned: doc.pinned,
            });
            while self.closed_tabs.len() > 32 {
                let old = self.closed_tabs.remove(0);
                session::remove_backup(&old.backup);
            }
        }
    }

    /// Rebuild the most recently closed tab from its backup snapshot.
    fn reopen_closed_tab(&mut self) {
        let Some(tab) = self.closed_tabs.pop() else {
            self.snackbar = Some(Snackbar {
                text: "No closed tab to reopen".to_owned(),
                created: Instant::now(),
            });
            return;
        };
        // The file may already be open in another tab; activate it instead of
        // creating a duplicate (and drop the now-unneeded snapshot).
        if let Some(path) = &tab.path {
            if let Some(index) = self
                .docs
                .iter()
                .position(|d| d.path.as_deref() == Some(path.as_path()))
            {
                session::remove_backup(&tab.backup);
                self.active = index;
                return;
            }
        }
        let mut restored = None;
        if let Some(path) = &tab.path {
            if let Ok(mut doc) = Document::from_path(self.next_doc_id, path) {
                if let Some(text) = session::read_backup(&tab.backup) {
                    doc.set_text(text);
                    doc.saved_revision = 0;
                    doc.backup_name = Some(tab.backup.clone());
                }
                restored = Some(doc);
            }
        }
        if restored.is_none() {
            if let Some(text) = session::read_backup(&tab.backup) {
                self.untitled_counter += 1;
                let mut doc = Document::untitled(self.next_doc_id, self.untitled_counter);
                doc.set_text(text);
                doc.saved_revision = 0;
                doc.backup_name = Some(tab.backup.clone());
                restored = Some(doc);
            }
        }
        let Some(mut doc) = restored else {
            self.snackbar = Some(Snackbar {
                text: "Closed tab content is no longer available".to_owned(),
                created: Instant::now(),
            });
            return;
        };
        self.next_doc_id += 1;
        doc.encoding = tab.encoding;
        doc.eol = tab.eol;
        doc.language = tab.language;
        doc.pinned = tab.pinned;
        let byte = doc.byte_of(tab.line.max(1), tab.column.max(1));
        doc.requested_selection = Some((byte, byte));
        doc.selection = Some((byte, byte));
        doc.update_cursor(byte, None);
        doc.scroll_to_byte = Some(byte);
        self.docs.push(doc);
        self.active = self.docs.len() - 1;
        self.session_dirty = true;
    }

    fn close_all(&mut self) {
        let dirty: Vec<usize> = self
            .docs
            .iter()
            .enumerate()
            .filter(|(_, d)| d.is_dirty())
            .map(|(i, _)| i)
            .collect();
        if dirty.is_empty() {
            self.close_all_pending = false;
            let docs = std::mem::take(&mut self.docs);
            for mut doc in docs {
                self.highlight.forget(doc.id);
                session::remove_backup(&format!("{}.txt", doc.id));
                if let Some(old_backup) = doc.backup_name.take() {
                    session::remove_backup(&old_backup);
                }
                self.snapshot_closed(&doc);
            }
            self.new_document();
        } else {
            self.close_all_pending = true;
            self.dialog = Some(Dialog::ConfirmClose { index: dirty[0] });
        }
    }

    fn ensure_theme(&mut self, ctx: &egui::Context) {
        let seed_color = self.settings.effective_seed_color(self.system_accent);
        let seed_rgb = [seed_color.r(), seed_color.g(), seed_color.b()];
        let signature = (
            self.settings.dark_mode,
            seed_rgb,
            self.settings.ui_scale,
            self.settings.editor_font_size,
        );
        if self.theme_signature != Some(signature) {
            self.theme = Theme::new(
                self.settings.dark_mode,
                seed_color,
                self.settings.ui_scale,
                self.settings.editor_font_size,
            );
            self.theme.apply(ctx);
            self.theme_signature = Some(signature);
        }
        if self.applied_topmost != Some(self.settings.always_on_top) {
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                if self.settings.always_on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else {
                    egui::WindowLevel::Normal
                },
            ));
            self.applied_topmost = Some(self.settings.always_on_top);
        }
    }

    fn editor_prefs(&self) -> EditorPrefs<'static> {
        EditorPrefs {
            tab_width: self.settings.tab_width,
            use_spaces: self.settings.spaces_for_tabs,
            word_wrap: self.settings.word_wrap,
            line_numbers: self.settings.line_numbers,
            folds: None,
        }
    }

    fn persist_session(&mut self) {
        let mut files = Vec::new();
        for doc in &self.docs {
            let backup = if doc.is_dirty() || doc.path.is_none() {
                session::write_backup(doc.id, &doc.text)
            } else {
                None
            };
            files.push(SessionFile {
                path: doc.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
                backup,
                line: doc.cursor.line,
                column: doc.cursor.column,
                encoding: doc.encoding,
                eol: doc.eol,
                pinned: doc.pinned,
            });
        }
        let session = Session {
            files,
            active: self.active,
            side_panel: self.side_open,
        };
        let _ = session::save_session(&session);
        let _ = session::save_settings(&self.settings);
        self.session_dirty = false;
    }

    fn tick(&mut self, ctx: &egui::Context) {
        if self.last_poll.elapsed() >= Duration::from_secs(2) {
            for doc in &mut self.docs {
                if doc.path.is_some() {
                    doc.poll_external_change();
                }
            }
            self.last_poll = Instant::now();
        }
        if self.settings.auto_save
            && (self.last_auto_save.elapsed() >= Duration::from_secs(5)
                || !ctx.input(|i| i.focused))
        {
            for doc in &mut self.docs {
                if doc.is_dirty()
                    && doc.path.is_some()
                    && !doc.external_change
                    && doc.save().is_ok()
                {
                    session::remove_backup(&format!("{}.txt", doc.id));
                    if let Some(old) = doc.backup_name.take() {
                        session::remove_backup(&old);
                    }
                }
            }
            self.last_auto_save = Instant::now();
        }
        if self.session_dirty && self.last_session_save.elapsed() > Duration::from_secs(20) {
            self.persist_session();
            self.last_session_save = Instant::now();
        }
        let title = match self.active_doc() {
            Some(doc) => format!(
                "{}{} - Material Notepad",
                if doc.is_dirty() { "*" } else { "" },
                doc.title
            ),
            None => "Material Notepad".to_owned(),
        };
        if title != self.window_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }
        if !ctx.input(|i| i.raw.dropped_files.is_empty()) {
            let dropped = ctx.input(|i| i.raw.dropped_files.clone());
            for file in dropped {
                if let Some(path) = file.path {
                    self.open_path(path);
                }
            }
        }
    }
}

impl eframe::App for NotepadApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.tick(ctx);
        self.handle_zoom(ctx);
        self.handle_shortcuts(ctx);
        self.ensure_theme(ctx);

        let s = self.theme.scheme;
        if !self.zen_mode {
            egui::TopBottomPanel::top("app-bar")
                .exact_height(40.0)
                .frame(
                    Frame::none()
                        .fill(s.surface)
                        .inner_margin(Margin::symmetric(6.0, 2.0)),
                )
                .show(ctx, |ui| self.top_bar(ui));

            egui::TopBottomPanel::bottom("status-bar")
                .exact_height(24.0)
                .frame(
                    Frame::none()
                        .fill(s.surface)
                        .inner_margin(Margin::symmetric(6.0, 1.0)),
                )
                .show(ctx, |ui| self.status_bar(ui));

            if self.side_open {
                egui::SidePanel::left("side-panel")
                    .default_width(260.0)
                    .width_range(220.0..=380.0)
                    .frame(
                        Frame::none()
                            .fill(s.surface_container_low)
                            .inner_margin(Margin::symmetric(8.0, 4.0)),
                    )
                    .show(ctx, |ui| self.side_panel(ui));
            }
        }

        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(s.surface)
                    .inner_margin(Margin::same(0.0)),
            )
            .show(ctx, |ui| self.editor_area(ui));

        self.menus(ctx);
        self.dialogs(ctx);
        self.snackbar_ui(ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(cancel) = &self.search.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        self.persist_session();
    }
}

// ------------------------------------------------------------------ helpers

/// Physical-key aware key press check.
///
/// winit reports Ctrl+<letter> as a control character on Windows, so the
/// logical key can be lost.  Fall back to the physical key code.
fn pressed(input: &egui::InputState, key: Key) -> bool {
    if input.key_pressed(key) {
        return true;
    }
    input.events.iter().any(|event| match event {
        egui::Event::Key {
            key: logical,
            physical_key,
            pressed: true,
            ..
        } => *logical == key || physical_key == &Some(key),
        _ => false,
    })
}
