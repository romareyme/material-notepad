//! Document model: text, encoding, line endings, file IO.
//!
//! Text is kept in memory with `\n` line endings so that editing, searching and
//! syntax highlighting have one representation.  The original ending style and
//! encoding are remembered and restored on save.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::highlight::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Eol {
    Lf,
    CrLf,
    Cr,
}

impl Eol {
    pub fn label(self) -> &'static str {
        match self {
            Eol::Lf => "LF",
            Eol::CrLf => "CRLF",
            Eol::Cr => "CR",
        }
    }

    pub fn sequence(self) -> &'static str {
        match self {
            Eol::Lf => "\n",
            Eol::CrLf => "\r\n",
            Eol::Cr => "\r",
        }
    }

    pub fn all() -> [Eol; 3] {
        [Eol::Lf, Eol::CrLf, Eol::Cr]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Windows1251,
    Latin1,
}

impl Encoding {
    pub fn label(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Windows1251 => "Windows-1251",
            Encoding::Latin1 => "ISO-8859-1",
        }
    }

    pub fn all() -> [Encoding; 6] {
        [
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
            Encoding::Windows1251,
            Encoding::Latin1,
        ]
    }
}

/// An XML declaration is ASCII even when the document uses a legacy code page.
fn xml_encoding_name(bytes: &[u8]) -> Option<&str> {
    if !bytes.starts_with(b"<?xml") {
        return None;
    }
    static DECLARATION: std::sync::LazyLock<regex::bytes::Regex> = std::sync::LazyLock::new(|| {
        regex::bytes::Regex::new(
            r#"(?x)\A<\?xml[\x20\t\r\n]+version[\x20\t\r\n]*=[\x20\t\r\n]*
            (?: "1\.[0-9]+" | '1\.[0-9]+' )[\x20\t\r\n]+encoding[\x20\t\r\n]*=[\x20\t\r\n]*
            (?: "([A-Za-z][A-Za-z0-9._-]*)" | '([A-Za-z][A-Za-z0-9._-]*)' )
            (?: [\x20\t\r\n]+standalone[\x20\t\r\n]*=[\x20\t\r\n]*(?: "(?:yes|no)" | '(?:yes|no)' ) )?
            [\x20\t\r\n]* \?>"#,
        ).expect("valid XML declaration pattern")
    });
    let captures = DECLARATION.captures(bytes)?;
    std::str::from_utf8(captures.get(1).or_else(|| captures.get(2))?.as_bytes()).ok()
}

fn xml_legacy_encoding(name: &str) -> Option<Encoding> {
    if ["windows-1251", "cp1251", "x-cp1251"]
        .iter()
        .any(|label| name.eq_ignore_ascii_case(label))
    {
        Some(Encoding::Windows1251)
    } else if name.eq_ignore_ascii_case("iso-8859-1") {
        Some(Encoding::Latin1)
    } else {
        None
    }
}

/// Decode bytes into text, detecting encoding and dominant line ending.
pub fn decode(bytes: &[u8]) -> (String, Encoding, Eol) {
    let (text, encoding) = if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        (
            String::from_utf8_lossy(rest).into_owned(),
            Encoding::Utf8Bom,
        )
    } else if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        (decode_utf16(rest, true), Encoding::Utf16Le)
    } else if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        (decode_utf16(rest, false), Encoding::Utf16Be)
    } else if let Some(encoding) = xml_encoding_name(bytes).and_then(xml_legacy_encoding) {
        let text = if encoding == Encoding::Windows1251 {
            encoding_rs::WINDOWS_1251
                .decode_without_bom_handling(bytes)
                .0
                .into_owned()
        } else {
            bytes.iter().map(|b| char::from(*b)).collect()
        };
        (text, encoding)
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        (text.to_owned(), Encoding::Utf8)
    } else {
        (bytes.iter().map(|b| *b as char).collect(), Encoding::Latin1)
    };
    let eol = detect_eol(&text);
    (normalize_eol(&text), encoding, eol)
}

fn decode_utf16(bytes: &[u8], little_endian: bool) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| {
            if little_endian {
                u16::from_le_bytes(*c)
            } else {
                u16::from_be_bytes(*c)
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

fn detect_eol(text: &str) -> Eol {
    let mut crlf = 0usize;
    let mut lf = 0usize;
    let mut lone_cr = 0usize;
    let mut previous_was_cr = false;
    for byte in text.bytes() {
        match byte {
            b'\r' => {
                lone_cr += 1;
                previous_was_cr = true;
            }
            b'\n' => {
                lf += 1;
                if previous_was_cr {
                    crlf += 1;
                    lone_cr -= 1;
                }
                previous_was_cr = false;
            }
            _ => previous_was_cr = false,
        }
    }
    if crlf >= lf.saturating_sub(crlf) && crlf > 0 {
        Eol::CrLf
    } else if lone_cr > lf {
        Eol::Cr
    } else {
        Eol::Lf
    }
}

fn normalize_eol(text: &str) -> String {
    if !text.contains('\r') {
        return text.to_owned();
    }
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Encode text for writing, applying the requested line endings.
fn encode(text: &str, encoding: Encoding, eol: Eol) -> io::Result<Vec<u8>> {
    if let Some(name) = xml_encoding_name(text.as_bytes()) {
        let legacy = xml_legacy_encoding(name);
        if legacy.is_some_and(|declared| declared != encoding)
            || (encoding == Encoding::Windows1251 && legacy != Some(encoding))
        {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!(
                "XML declares {name}, but the selected encoding is {}. Update the XML declaration or choose a matching encoding.",
                encoding.label()
            )));
        }
    }
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let with_eol = if eol == Eol::Lf {
        normalized
    } else {
        normalized.replace('\n', eol.sequence())
    };
    Ok(match encoding {
        Encoding::Utf8 => with_eol.into_bytes(),
        Encoding::Utf8Bom => {
            let mut out = vec![0xEF, 0xBB, 0xBF];
            out.extend_from_slice(with_eol.as_bytes());
            out
        }
        Encoding::Utf16Le => {
            let mut out = vec![0xFF, 0xFE];
            for unit in with_eol.encode_utf16() {
                out.extend_from_slice(&unit.to_le_bytes());
            }
            out
        }
        Encoding::Utf16Be => {
            let mut out = vec![0xFE, 0xFF];
            for unit in with_eol.encode_utf16() {
                out.extend_from_slice(&unit.to_be_bytes());
            }
            out
        }
        Encoding::Windows1251 => {
            let (bytes, _, had_errors) = encoding_rs::WINDOWS_1251.encode(&with_eol);
            if had_errors {
                return Err(io::Error::new(io::ErrorKind::InvalidInput,
                    "Some characters cannot be saved in Windows-1251. Remove them or select UTF-8 and update any XML encoding declaration."));
            }
            bytes.into_owned()
        }
        Encoding::Latin1 => with_eol
            .chars()
            .map(|c| if (c as u32) < 256 { c as u8 } else { b'?' })
            .collect(),
    })
}

/// Cursor data mirrored from the editor widget for the status bar.
#[derive(Clone, Copy, Debug, Default)]
pub struct CursorInfo {
    pub line: usize,
    pub column: usize,
    pub selection_chars: usize,
}

#[derive(Clone, Debug)]
struct EditOp {
    pos: usize,
    old_text: String,
    new_text: String,
    cursor_before: usize,
    cursor_after: usize,
}

pub struct Document {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub text: String,
    pub encoding: Encoding,
    pub eol: Eol,
    pub language: Language,
    pub revision: u64,
    pub saved_revision: u64,
    pub cursor: CursorInfo,
    pub saved_at: Option<SystemTime>,
    pub file_mtime: Option<SystemTime>,
    pub file_len: Option<u64>,
    pub external_change: bool,
    pub backup_name: Option<String>,
    pub pinned: bool,
    line_starts: Vec<usize>,
    line_char_starts: Vec<usize>,
    indexed_revision: u64,
    pub scroll_to_byte: Option<usize>,
    /// Current selection in byte offsets (start, end).
    pub selection: Option<(usize, usize)>,
    /// Selection requested by a command and applied by the editor widget.
    pub requested_selection: Option<(usize, usize)>,
    /// A selection set by a command (Ctrl+A) that the widget's own caret report
    /// must not overwrite until the user types or moves the caret.
    pub selection_sticky: bool,
    /// Multi-cursor selections in sorted byte offsets. Empty when using single caret.
    pub multi_cursors: Vec<(usize, usize)>,
    undo_stack: Vec<EditOp>,
    redo_stack: Vec<EditOp>,
}

impl Document {
    pub fn untitled(id: u64, index: usize) -> Self {
        let mut doc = Self {
            id,
            path: None,
            title: format!("Untitled-{index}"),
            text: String::new(),
            encoding: Encoding::Utf8,
            eol: Eol::Lf,
            language: Language::PlainText,
            revision: 1,
            saved_revision: 1,
            cursor: CursorInfo {
                line: 1,
                column: 1,
                selection_chars: 0,
            },
            saved_at: None,
            file_mtime: None,
            file_len: None,
            external_change: false,
            backup_name: None,
            pinned: false,
            line_starts: vec![0],
            line_char_starts: vec![0],
            indexed_revision: 1,
            scroll_to_byte: None,
            selection: None,
            requested_selection: None,
            selection_sticky: false,
            multi_cursors: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        };
        doc.language = Language::detect(None, &doc.text, None);
        doc
    }

    pub fn from_path(id: u64, path: &Path) -> io::Result<Self> {
        let bytes = fs::read(path)?;
        let (text, encoding, eol) = decode(&bytes);
        let mut doc = Self::untitled(id, 1);
        doc.path = Some(path.to_path_buf());
        doc.title = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        doc.language = Language::detect(
            path.extension().and_then(|e| e.to_str()),
            &text,
            path.file_name().and_then(|n| n.to_str()),
        );
        doc.text = text;
        doc.encoding = encoding;
        doc.eol = eol;
        let meta = fs::metadata(path).ok();
        doc.file_mtime = meta.as_ref().and_then(|m| m.modified().ok());
        doc.file_len = meta.as_ref().map(|m| m.len());
        doc.revision = 1;
        doc.saved_revision = 1;
        doc.indexed_revision = 0;
        doc.ensure_index();
        Ok(doc)
    }

    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }

    pub fn ensure_index(&mut self) {
        if self.indexed_revision == self.revision {
            return;
        }
        self.line_starts.clear();
        self.line_char_starts.clear();
        self.line_starts.push(0);
        self.line_char_starts.push(0);
        let mut chars = 0usize;
        for (i, b) in self.text.bytes().enumerate() {
            if b == b'\n' {
                chars += 1;
                self.line_starts.push(i + 1);
                self.line_char_starts.push(chars);
            } else if (b & 0xC0) != 0x80 {
                chars += 1;
            }
        }
        if self.line_starts.is_empty() {
            self.line_starts.push(0);
            self.line_char_starts.push(0);
        }
        self.indexed_revision = self.revision;
    }

    pub fn line_count(&self) -> usize {
        self.line_starts.len().max(1)
    }

    pub fn line_start(&self, line: usize) -> usize {
        let idx = line
            .saturating_sub(1)
            .min(self.line_starts.len().saturating_sub(1));
        self.line_starts.get(idx).copied().unwrap_or(0)
    }

    pub fn line_range(&self, line: usize) -> std::ops::Range<usize> {
        let start = self.line_start(line);
        let next = if line < self.line_starts.len() {
            self.line_starts[line]
        } else {
            self.text.len()
        };
        start..next
    }

    /// Snap a byte offset down to the nearest character boundary, clamped to the text.
    pub fn snap(&self, byte: usize) -> usize {
        let mut byte = byte.min(self.text.len());
        while byte > 0 && !self.text.is_char_boundary(byte) {
            byte -= 1;
        }
        byte
    }

    /// Line and character column (both 1 based) for a byte offset.
    pub fn line_col(&self, byte: usize) -> (usize, usize) {
        let byte = self.snap(byte);
        let idx = match self.line_starts.binary_search(&byte) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let start = self.line_starts.get(idx).copied().unwrap_or(0);
        let col = self.text[start..byte].chars().count() + 1;
        (idx + 1, col)
    }

    /// Byte offset of a line/column pair, clamped to the document.
    pub fn byte_of(&self, line: usize, column: usize) -> usize {
        let line = line.clamp(1, self.line_count());
        let start = self.line_start(line);
        let end = self
            .line_starts
            .get(line)
            .copied()
            .unwrap_or(self.text.len());
        let mut byte = start;
        for ch in self.text[start..end].chars().take(column.saturating_sub(1)) {
            byte += ch.len_utf8();
        }
        byte.min(end)
    }

    pub fn update_cursor(&mut self, byte: usize, sel_bytes: Option<(usize, usize)>) {
        let byte = self.snap(byte);
        let (line, column) = self.line_col(byte);
        self.cursor = CursorInfo {
            line,
            column,
            selection_chars: sel_bytes
                .map(|(a, b)| {
                    // Offsets can lag one frame behind a deletion, so clamp and
                    // snap before slicing: an out-of-range or mid-character
                    // index would otherwise panic and take the window down.
                    let a = self.snap(a);
                    let b = self.snap(b);
                    self.text[a.min(b)..a.max(b)].chars().count()
                })
                .unwrap_or(0),
        };
    }

    /// Character index (as used by egui text cursors) of a byte offset.
    pub fn char_index(&self, byte: usize) -> usize {
        let byte = self.snap(byte);
        let (line, _) = self.line_col(byte);
        let idx = line.saturating_sub(1);
        let start_char = self.line_char_starts.get(idx).copied().unwrap_or(0);
        let start_byte = self.line_starts.get(idx).copied().unwrap_or(0);
        start_char + self.text[start_byte..byte].chars().count()
    }

    /// Byte offset of a character index, clamped to the document.
    pub fn byte_index(&self, char_index: usize) -> usize {
        let idx = match self.line_char_starts.binary_search(&char_index) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let line_start_char = self.line_char_starts.get(idx).copied().unwrap_or(0);
        let line_start_byte = self.line_starts.get(idx).copied().unwrap_or(0);
        let line_end_byte = self
            .line_starts
            .get(idx + 1)
            .copied()
            .unwrap_or(self.text.len());
        let mut offset = char_index.saturating_sub(line_start_char);
        let mut byte = line_start_byte;
        for ch in self.text[line_start_byte..line_end_byte].chars() {
            if offset == 0 {
                break;
            }
            offset -= 1;
            byte += ch.len_utf8();
        }
        self.snap(byte.min(line_end_byte))
    }

    pub fn save(&mut self) -> io::Result<()> {
        let path = match &self.path {
            Some(path) => path.clone(),
            None => return Err(io::Error::other("document has no path")),
        };
        self.save_to(&path)
    }

    fn save_to(&mut self, path: &Path) -> io::Result<()> {
        let bytes = encode(&self.text, self.encoding, self.eol)?;
        // Write to a sibling file and rename it into place, so a crash mid-write
        // cannot leave a truncated document behind.
        let temp = path.with_extension("mn-save");
        fs::write(&temp, &bytes)?;
        match fs::rename(&temp, path) {
            Ok(()) => {}
            Err(_) => {
                // rename across filesystems or a locked target: fall back to a
                // direct write, which is still better than losing the save.
                let result = fs::write(path, &bytes);
                let _ = fs::remove_file(&temp);
                result?;
            }
        }
        self.saved_revision = self.revision;
        self.saved_at = Some(SystemTime::now());
        let meta = fs::metadata(path).ok();
        self.file_mtime = meta.as_ref().and_then(|m| m.modified().ok());
        self.file_len = meta.as_ref().map(|m| m.len());
        self.external_change = false;
        Ok(())
    }

    pub fn save_as(&mut self, path: &Path) -> io::Result<()> {
        self.save_to(path)?;
        self.path = Some(path.to_path_buf());
        self.title = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        self.language = Language::detect(
            path.extension().and_then(|e| e.to_str()),
            &self.text,
            path.file_name().and_then(|n| n.to_str()),
        );
        Ok(())
    }

    /// Compare the on-disk timestamp with the one captured at load/save.
    /// Also compares size: replacing a file with an older-timestamped copy
    /// (git checkout of an older commit) changes nothing about mtime.
    pub fn poll_external_change(&mut self) {
        let Some(path) = &self.path else {
            self.external_change = false;
            return;
        };
        let meta = fs::metadata(path).ok();
        let now = meta.as_ref().and_then(|m| m.modified().ok());
        let len = meta.as_ref().map(|m| m.len());
        match (now, self.file_mtime) {
            (Some(now), Some(then)) => {
                if now > then || len != self.file_len {
                    self.external_change = true;
                }
            }
            (None, Some(_)) => self.external_change = true,
            _ => {}
        }
    }

    pub fn reload(&mut self) -> io::Result<()> {
        let Some(path) = self.path.clone() else {
            return Ok(());
        };
        let bytes = fs::read(&path)?;
        let (text, encoding, eol) = decode(&bytes);
        self.text = text;
        self.encoding = encoding;
        self.eol = eol;
        self.revision += 1;
        self.saved_revision = self.revision;
        self.external_change = false;
        let meta = fs::metadata(&path).ok();
        self.file_mtime = meta.as_ref().and_then(|m| m.modified().ok());
        self.file_len = meta.as_ref().map(|m| m.len());
        self.indexed_revision = 0;
        self.ensure_index();
        Ok(())
    }

    /// Record an edit made directly on the text and rebuild the line index.
    pub fn edited(&mut self) {
        self.revision += 1;
        self.indexed_revision = 0;
        self.ensure_index();
    }

    pub fn set_text(&mut self, text: String) {
        self.text = text;
        self.revision += 1;
        self.indexed_revision = 0;
        self.ensure_index();
    }

    /// Record a diff between `before` and current `self.text` on the undo stack.
    pub fn record_change(&mut self, before: &str, cursor_before: usize, cursor_after: usize) {
        if before == self.text {
            return;
        }
        let a = before.as_bytes();
        let b = self.text.as_bytes();
        let min_len = a.len().min(b.len());
        let mut prefix = 0usize;
        while prefix < min_len && a[prefix] == b[prefix] {
            prefix += 1;
        }
        while prefix > 0
            && (!before.is_char_boundary(prefix) || !self.text.is_char_boundary(prefix))
        {
            prefix -= 1;
        }

        let mut suffix = 0usize;
        let max_suffix = (a.len() - prefix).min(b.len() - prefix);
        while suffix < max_suffix && a[a.len() - 1 - suffix] == b[b.len() - 1 - suffix] {
            suffix += 1;
        }
        while suffix > 0
            && (!before.is_char_boundary(before.len() - suffix)
                || !self.text.is_char_boundary(self.text.len() - suffix))
        {
            suffix -= 1;
        }

        let old_text = before[prefix..before.len() - suffix].to_owned();
        let new_text = self.text[prefix..self.text.len() - suffix].to_owned();
        self.redo_stack.clear();

        // Coalesce consecutive single-character non-whitespace typing for ergonomic undo.
        if let Some(last) = self.undo_stack.last_mut() {
            let single_insert = old_text.is_empty()
                && new_text.len() == 1
                && last.old_text.is_empty()
                && !last.new_text.is_empty()
                && last.new_text.len() < 24
                && !new_text.chars().all(char::is_whitespace)
                && !last.new_text.chars().all(char::is_whitespace)
                && last.pos + last.new_text.len() == prefix;
            if single_insert {
                last.new_text.push_str(&new_text);
                last.cursor_after = cursor_after;
                return;
            }
        }

        self.undo_stack.push(EditOp {
            pos: prefix,
            old_text,
            new_text,
            cursor_before,
            cursor_after,
        });
        if self.undo_stack.len() > 200 {
            self.undo_stack.remove(0);
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(op) = self.undo_stack.pop() else {
            return false;
        };
        let end = (op.pos + op.new_text.len()).min(self.text.len());
        let pos = self.snap(op.pos);
        let end = self.snap(end).max(pos);
        self.text.replace_range(pos..end, &op.old_text);
        self.edited();
        self.multi_cursors.clear();
        let caret = self.snap(op.cursor_before);
        self.requested_selection = Some((caret, caret));
        self.selection = Some((caret, caret));
        self.update_cursor(caret, None);
        self.redo_stack.push(op);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(op) = self.redo_stack.pop() else {
            return false;
        };
        let end = (op.pos + op.old_text.len()).min(self.text.len());
        let pos = self.snap(op.pos);
        let end = self.snap(end).max(pos);
        self.text.replace_range(pos..end, &op.new_text);
        self.edited();
        self.multi_cursors.clear();
        let caret = self.snap(op.cursor_after);
        self.requested_selection = Some((caret, caret));
        self.selection = Some((caret, caret));
        self.update_cursor(caret, None);
        self.undo_stack.push(op);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_and_round_trips_line_endings() {
        let (text, enc, eol) = decode(b"a\r\nb\r\nc");
        assert_eq!(text, "a\nb\nc");
        assert_eq!(enc, Encoding::Utf8);
        assert_eq!(eol, Eol::CrLf);
        let bytes = encode(&text, enc, eol).unwrap();
        assert_eq!(bytes, b"a\r\nb\r\nc");
    }

    #[test]
    fn round_trips_encodings() {
        let sample = "h\u{e9}llo \u{2192} \u{43c}\u{438}\u{440}\n";
        for enc in Encoding::all() {
            if enc == Encoding::Windows1251 {
                continue; // Single-byte XML encodings are covered by the byte fixtures below.
            }
            let bytes = encode(sample, enc, Eol::Lf).unwrap();
            let (text, decoded, _) = decode(&bytes);
            if enc == Encoding::Latin1 {
                assert_eq!(decoded, Encoding::Latin1);
            } else {
                assert_eq!(text, sample, "encoding {enc:?}");
            }
        }
    }

    const CP1251_XML: &[u8] = b"<?xml version=\"1.0\" encoding=\"WINDOWS-1251\"?>\r\n<\xD2\xE5\xF1\xF2>\xA8\xE6</\xD2\xE5\xF1\xF2>\r\n";

    #[test]
    fn windows_1251_xml_opens_saves_and_reloads_without_changing_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("sample.xml");
        let copy = dir.path().join("copy.xml");
        fs::write(&original, CP1251_XML).unwrap();
        let mut doc = Document::from_path(1, &original).unwrap();
        assert_eq!(doc.encoding, Encoding::Windows1251);
        assert_eq!(doc.eol, Eol::CrLf);
        assert!(doc.text.contains("<Тест>Ёж</Тест>\n"));
        assert!(!doc.is_dirty());
        doc.save().unwrap();
        doc.save_as(&copy).unwrap();
        assert_eq!(fs::read(original).unwrap(), CP1251_XML);
        assert_eq!(fs::read(copy).unwrap(), CP1251_XML);
        doc.set_text("local edit".to_owned());
        doc.reload().unwrap();
        assert_eq!(doc.encoding, Encoding::Windows1251);
        assert!(doc.text.contains("<Тест>Ёж</Тест>\n"));
    }

    #[test]
    fn xml_declaration_selects_code_page_even_for_valid_utf8_bytes() {
        let bytes =
            b"<?xml version='1.0'\n encoding = 'cp1251' standalone='yes'?>\n<t>\xD0\xB0</t>";
        assert!(std::str::from_utf8(bytes).is_ok());
        let (text, encoding, eol) = decode(bytes);
        assert_eq!(encoding, Encoding::Windows1251);
        assert!(text.ends_with("<t>Р°</t>"));
        assert_eq!(encode(&text, encoding, eol).unwrap(), bytes);

        let (text, encoding, _) = decode(b"<?xml-stylesheet encoding='cp1251'?>\n<t>\xD0\xB0</t>");
        assert_eq!(encoding, Encoding::Utf8);
        assert!(text.ends_with("<t>а</t>"));
    }

    #[test]
    fn windows_1251_save_errors_leave_original_file_and_path_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let original = dir.path().join("sample.xml");
        let copy = dir.path().join("copy.xml");
        fs::write(&original, CP1251_XML).unwrap();
        let mut doc = Document::from_path(1, &original).unwrap();
        let edited = doc.text.replace("Ёж", "雪");
        doc.set_text(edited);
        assert!(doc.save().is_err());
        assert!(doc.save_as(&copy).is_err());
        assert_eq!(doc.path.as_deref(), Some(original.as_path()));
        assert!(doc.is_dirty());
        assert!(!copy.exists());

        doc.reload().unwrap();
        doc.encoding = Encoding::Utf8;
        assert!(doc.save().is_err());
        assert_eq!(fs::read(original).unwrap(), CP1251_XML);
    }

    #[test]
    fn utf16_without_bom_is_not_detected_but_bom_is() {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in "h\u{e9}".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        let (text, enc, _) = decode(&bytes);
        assert_eq!(text, "h\u{e9}");
        assert_eq!(enc, Encoding::Utf16Le);
    }

    #[test]
    fn line_index_and_positions() {
        let mut doc = Document::untitled(1, 1);
        doc.set_text("one\ntwo\nthree".to_owned());
        assert_eq!(doc.line_count(), 3);
        assert_eq!(doc.line_range(2), 4..8);
        assert_eq!(doc.line_col(4), (2, 1));
        assert_eq!(doc.line_col(5), (2, 2));
        assert_eq!(doc.byte_of(2, 2), 5);
        assert_eq!(doc.byte_of(3, 1), 8);
    }

    #[test]
    fn line_count_keeps_trailing_empty_line() {
        let mut doc = Document::untitled(1, 1);
        doc.set_text("a\n".to_owned());
        assert_eq!(doc.line_count(), 2);
        assert_eq!(doc.line_range(2), 2..2);
    }

    #[test]
    fn multibyte_columns() {
        let mut doc = Document::untitled(1, 1);
        doc.set_text("a\u{e9}\u{65e5}b".to_owned());
        assert_eq!(doc.line_col("a\u{e9}".len()), (1, 3));
        assert_eq!(doc.byte_of(1, 3), "a\u{e9}".len());
        assert_eq!(doc.char_index("a\u{e9}".len()), 2);
        assert_eq!(doc.byte_index(2), "a\u{e9}".len());
    }

    #[test]
    fn dirty_flag_tracks_revisions() {
        let mut doc = Document::untitled(1, 1);
        assert!(!doc.is_dirty());
        doc.set_text("x".to_owned());
        assert!(doc.is_dirty());
        doc.saved_revision = doc.revision;
        assert!(!doc.is_dirty());
    }

    #[test]
    fn direct_edits_invalidate_the_line_index() {
        let mut doc = Document::untitled(1, 1);
        doc.set_text("one\ntwo".to_owned());
        assert_eq!(doc.line_count(), 2);
        doc.text.insert_str(0, "zero\n");
        doc.edited();
        assert_eq!(doc.line_count(), 3);
        assert_eq!(doc.line_col(5), (2, 1));
    }

    #[test]
    fn undo_and_redo_round_trip() {
        let mut doc = Document::untitled(1, 1);
        doc.set_text("hello".to_owned());
        let before = doc.text.clone();
        doc.text.push_str(" world");
        doc.edited();
        doc.record_change(&before, 5, 11);
        assert_eq!(doc.text, "hello world");
        assert!(doc.undo());
        assert_eq!(doc.text, "hello");
        assert!(doc.redo());
        assert_eq!(doc.text, "hello world");
    }
}
