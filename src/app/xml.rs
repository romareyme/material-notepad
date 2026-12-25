use super::*;
use quick_xml::{events::Event, Reader};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

struct Node {
    key: u64,
    label: String,
    parent: Option<usize>,
    depth: usize,
    start: usize,
    end: usize,
    line: usize,
    last_hidden_line: usize,
    children: bool,
}

#[derive(Default)]
pub(super) struct XmlView {
    pub open: bool,
    filter: String,
    revision: Option<u64>,
    nodes: Vec<Node>,
    error: Option<(usize, usize, String)>,
    collapsed_tree: HashSet<u64>,
    collapsed_source: HashSet<u64>,
}

impl XmlView {
    fn update(&mut self, doc: &Document) {
        if self.revision == Some(doc.revision) {
            return;
        }
        self.revision = Some(doc.revision);
        self.nodes.clear();
        self.error = None;
        let source = &doc.text;
        let line_starts: Vec<_> = std::iter::once(0)
            .chain(source.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        let line_at = |byte: usize| line_starts.partition_point(|start| *start <= byte);
        let mut reader = Reader::from_str(source);
        let mut stack: Vec<usize> = Vec::new();
        let mut siblings = HashMap::new();
        loop {
            let start = reader.buffer_position() as usize;
            match reader.read_event() {
                Ok(event @ (Event::Start(_) | Event::Empty(_))) => {
                    let (tag, empty) = match event {
                        Event::Start(tag) => (tag, false),
                        Event::Empty(tag) => (tag, true),
                        _ => unreachable!(),
                    };
                    let name = String::from_utf8_lossy(tag.name().as_ref()).into_owned();
                    let mut identifier = None;
                    for attribute in tag.attributes().flatten() {
                        let key = String::from_utf8_lossy(attribute.key.local_name().as_ref())
                            .to_lowercase();
                        if matches!(key.as_str(), "id" | "code" | "name" | "код" | "ид" | "имя")
                        {
                            let raw = String::from_utf8_lossy(&attribute.value);
                            let value = quick_xml::escape::unescape(&raw).unwrap_or(raw.clone());
                            let value = super::panels::truncate(value.trim(), 48);
                            if !value.is_empty() {
                                identifier = Some(value);
                                break;
                            }
                        }
                    }
                    let label = identifier
                        .map_or_else(|| name.clone(), |value| format!("{name} · {value}"));
                    let parent = stack.last().copied();
                    let parent_key = parent.map(|i| self.nodes[i].key);
                    let count = siblings
                        .entry((parent_key, label.clone()))
                        .or_insert(0usize);
                    let mut hash = DefaultHasher::new();
                    (parent_key, &label, *count).hash(&mut hash);
                    *count += 1;
                    if let Some(parent) = parent {
                        self.nodes[parent].children = true;
                    }
                    let index = self.nodes.len();
                    let line = line_at(start);
                    self.nodes.push(Node {
                        key: hash.finish(),
                        label,
                        parent,
                        depth: stack.len(),
                        start,
                        end: if empty {
                            reader.buffer_position() as usize
                        } else {
                            source.len()
                        },
                        line,
                        last_hidden_line: line,
                        children: false,
                    });
                    if !empty {
                        stack.push(index);
                    }
                }
                Ok(Event::End(_)) => {
                    if let Some(index) = stack.pop() {
                        let node = &mut self.nodes[index];
                        node.end = reader.buffer_position() as usize;
                        let end_line = line_at(node.end.saturating_sub(1));
                        let tail = source[node.end..].split('\n').next().unwrap_or_default();
                        node.last_hidden_line = if tail.trim().is_empty() {
                            end_line
                        } else {
                            end_line.saturating_sub(1)
                        };
                    }
                }
                Ok(Event::Eof) => {
                    if let Some(&index) = stack.last() {
                        let node = &self.nodes[index];
                        self.error =
                            Some((node.start, node.line, "Unclosed XML element".to_owned()));
                    }
                    break;
                }
                Err(error) => {
                    let byte = reader.error_position() as usize;
                    self.error = Some((byte, line_at(byte), error.to_string()));
                    break;
                }
                _ => {}
            }
        }
        let keys: HashSet<_> = self.nodes.iter().map(|node| node.key).collect();
        self.collapsed_source.retain(|key| keys.contains(key));
        self.collapsed_tree.retain(|key| keys.contains(key));
    }

    fn current(&self, byte: usize) -> Option<usize> {
        let mut index = self
            .nodes
            .partition_point(|node| node.start <= byte)
            .checked_sub(1)?;
        loop {
            let node = &self.nodes[index];
            if byte < node.end {
                return Some(index);
            }
            index = node.parent?;
        }
    }

    pub(super) fn reveal_cursor(&mut self, doc: &Document) -> bool {
        if self.collapsed_source.is_empty() {
            return false;
        }
        let line = doc
            .requested_selection
            .map(|(_, end)| doc.line_col(end).0)
            .unwrap_or(doc.cursor.line);
        let target = doc.scroll_to_byte.map(|byte| doc.line_col(byte).0);
        let before = self.collapsed_source.len();
        for node in &self.nodes {
            let contains = |line| node.line < line && line <= node.last_hidden_line;
            if contains(line) || target.is_some_and(contains) {
                self.collapsed_source.remove(&node.key);
            }
        }
        before != self.collapsed_source.len()
    }

    pub(super) fn editor_layout(&mut self, doc: &Document) -> editor::FoldLayout {
        self.update(doc);
        self.reveal_cursor(doc);
        let mut markers = BTreeMap::new();
        let mut hidden: Vec<std::ops::Range<usize>> = Vec::new();
        for node in &self.nodes {
            if node.last_hidden_line <= node.line || markers.contains_key(&node.line) {
                continue;
            }
            let collapsed = self.collapsed_source.contains(&node.key);
            markers.insert(node.line, collapsed);
            if collapsed
                && hidden
                    .last()
                    .is_none_or(|range| !range.contains(&node.line))
            {
                hidden.push(node.line + 1..node.last_hidden_line + 1);
            }
        }
        editor::FoldLayout {
            revision: doc.revision,
            markers,
            hidden,
        }
    }

    pub(super) fn toggle_fold(&mut self, line: usize, doc: &mut Document) {
        self.update(doc);
        if let Some(node) = self
            .nodes
            .iter()
            .find(|node| node.line == line && node.last_hidden_line > line)
        {
            if !self.collapsed_source.remove(&node.key) {
                self.collapsed_source.insert(node.key);
                if line < doc.cursor.line && doc.cursor.line <= node.last_hidden_line {
                    jump(doc, node.start);
                }
            }
        }
    }

    fn panel(
        &mut self,
        ui: &mut egui::Ui,
        theme: &Theme,
        current: Option<usize>,
        filter_id: Id,
    ) -> Option<usize> {
        let s = theme.scheme;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Structure").font(theme.type_scale.title_medium.clone()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button_small(
                    ui,
                    theme,
                    crate::icons::CLOSE,
                    "Close structure",
                    false,
                )
                .clicked()
                {
                    self.open = false;
                    ui.ctx().request_repaint();
                }
            });
        });
        widgets::text_field(
            ui,
            theme,
            filter_id,
            &mut self.filter,
            "Filter nodes…",
            ui.available_width(),
        );
        let mut target = None;
        if let Some((byte, line, message)) = &self.error {
            if ui
                .button(RichText::new(format!("XML · line {line}")).color(s.error))
                .on_hover_text(message)
                .clicked()
            {
                target = Some(*byte);
            }
        }
        let query = self.filter.trim().to_lowercase();
        let mut shown = vec![query.is_empty(); self.nodes.len()];
        if !query.is_empty() {
            for i in (0..self.nodes.len()).rev() {
                let node = &self.nodes[i];
                shown[i] |= node.label.to_lowercase().contains(&query);
                if shown[i] {
                    if let Some(parent) = node.parent {
                        shown[parent] = true;
                    }
                }
            }
        }
        let mut visible = Vec::new();
        let mut hidden_from = None;
        for (i, node) in self.nodes.iter().enumerate() {
            if hidden_from.is_some_and(|depth| node.depth <= depth) {
                hidden_from = None;
            }
            if !shown[i] || hidden_from.is_some() {
                continue;
            }
            visible.push(i);
            if query.is_empty() && self.collapsed_tree.contains(&node.key) {
                hidden_from = Some(node.depth);
            }
        }
        if visible.is_empty() {
            widgets::caption(
                ui,
                theme,
                if query.is_empty() {
                    "No XML elements"
                } else {
                    "No matching nodes"
                },
                s.on_surface_variant,
            );
        }
        ScrollArea::vertical()
            .id_source("xml-nodes")
            .auto_shrink([false, false])
            .show_rows(ui, 29.0, visible.len(), |ui, rows| {
                for i in rows {
                    let index = visible[i];
                    let node = &self.nodes[index];
                    Frame::none()
                        .rounding(widgets::RADIUS_SMALL)
                        .fill(if current == Some(index) {
                            s.secondary_container
                        } else {
                            Color32::TRANSPARENT
                        })
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(node.depth.min(6) as f32 * 14.0);
                                if node.children && query.is_empty() {
                                    let closed = self.collapsed_tree.contains(&node.key);
                                    let glyph = if closed {
                                        crate::icons::CHEVRON_RIGHT
                                    } else {
                                        crate::icons::EXPAND_MORE
                                    };
                                    if widgets::icon_button_small(
                                        ui,
                                        theme,
                                        glyph,
                                        if closed {
                                            "Expand node"
                                        } else {
                                            "Collapse node"
                                        },
                                        false,
                                    )
                                    .clicked()
                                    {
                                        if closed {
                                            self.collapsed_tree.remove(&node.key);
                                        } else {
                                            self.collapsed_tree.insert(node.key);
                                        }
                                        ui.ctx().request_repaint();
                                    }
                                } else {
                                    ui.allocate_space(Vec2::new(28.0, 28.0));
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    widgets::caption(ui, theme, &node.line.to_string(), s.outline);
                                    let label = egui::Label::new(RichText::new(&node.label).color(
                                        if current == Some(index) {
                                            s.primary
                                        } else {
                                            s.on_surface
                                        },
                                    ))
                                    .sense(Sense::click())
                                    .truncate(true);
                                    let response = ui
                                        .with_layout(Layout::left_to_right(Align::Center), |ui| {
                                            ui.add_sized([ui.available_width(), 27.0], label)
                                        })
                                        .inner
                                        .on_hover_text(&node.label)
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if response.clicked() {
                                        target = Some(node.start);
                                    }
                                });
                            })
                        });
                }
            });
        target
    }

    fn breadcrumbs(
        &self,
        ui: &mut egui::Ui,
        theme: &Theme,
        current: Option<usize>,
    ) -> Option<usize> {
        let mut ancestors = Vec::new();
        let mut next = current;
        while let Some(index) = next {
            ancestors.push(index);
            next = self.nodes[index].parent;
        }
        let mut target = None;
        let s = theme.scheme;
        Frame::none()
            .fill(s.surface_container_low)
            .inner_margin(Margin::symmetric(10.0, 4.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    if ancestors.is_empty() {
                        widgets::caption(ui, theme, "XML document", s.on_surface_variant);
                    }
                    // Keep the current node reachable when the path is very deep.
                    let keep = if ui.available_width() < 430.0 { 2 } else { 4 };
                    if ancestors.len() > keep
                        && ui
                            .small_button("…")
                            .on_hover_text("Go to root element")
                            .clicked()
                    {
                        target = ancestors.last().map(|index| self.nodes[*index].start);
                    }
                    let width =
                        ((ui.available_width() - 13.0 * keep as f32) / keep as f32).max(38.0);
                    for (i, index) in ancestors.into_iter().take(keep).rev().enumerate() {
                        if i > 0 {
                            widgets::icon(ui, crate::icons::CHEVRON_RIGHT, 13.0, s.outline);
                        }
                        let node = &self.nodes[index];
                        let color = if current == Some(index) {
                            s.primary
                        } else {
                            s.on_surface_variant
                        };
                        let label = egui::Label::new(RichText::new(&node.label).color(color))
                            .truncate(true)
                            .sense(Sense::click());
                        if ui
                            .allocate_ui(Vec2::new(width, 0.0), |ui| ui.add(label))
                            .inner
                            .on_hover_text(&node.label)
                            .clicked()
                        {
                            target = Some(node.start);
                        }
                    }
                });
            });
        target
    }
}

fn jump(doc: &mut Document, byte: usize) {
    doc.requested_selection = Some((byte, byte));
    doc.scroll_to_byte = Some(byte);
    doc.update_cursor(byte, None);
}

impl NotepadApp {
    pub(super) fn xml_source_pane(&mut self, ui: &mut egui::Ui, active: usize) {
        let doc = &self.docs[active];
        let id = doc.id;
        let mut view = self.xml_views.remove(&id).unwrap_or_default();
        view.update(doc);
        let caret = doc.byte_of(doc.cursor.line, doc.cursor.column);
        let current = view.current(caret);
        let theme = self.theme.clone();
        if view.open {
            let panel = egui::SidePanel::left(Id::new(("xml-structure", id)))
                .resizable(true)
                .default_width(246.0)
                .width_range(148.0..=340.0)
                .frame(
                    Frame::none()
                        .fill(theme.scheme.surface_container_low)
                        .inner_margin(Margin::same(8.0)),
                )
                .show_inside(ui, |ui| view.panel(ui, &theme, current, filter_id(id)));
            if let Some(byte) = panel.inner {
                jump(&mut self.docs[active], byte);
            }
        }
        if let Some(byte) = view.breadcrumbs(ui, &theme, current) {
            jump(&mut self.docs[active], byte);
        }
        self.source_editor(ui, active, Some(&mut view));
        let doc = &self.docs[active];
        if caret != doc.byte_of(doc.cursor.line, doc.cursor.column) {
            ui.ctx().request_repaint();
        }
        self.xml_views.insert(id, view);
    }
}

pub(super) fn filter_id(doc_id: u64) -> Id {
    Id::new(("xml-filter", doc_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_namespaced_nodes_and_folds_real_source_lines() {
        let mut doc = Document::untitled(1, 1);
        let source = "<?xml version='1.0' encoding='windows-1251'?>\n<Каталог xmlns:x='urn:demo'>\n  <!-- <ложный/> -->\n  <x:Товар код='А-101'>\n    <Цена><![CDATA[<пример>]]></Цена>\n  </x:Товар>\n</Каталог>\n";
        doc.set_text(source.to_owned());
        let mut view = XmlView::default();
        view.update(&doc);
        assert!(view.error.is_none());
        assert_eq!(view.nodes.len(), 3);
        let item = &view.nodes[1];
        assert_eq!((item.label.as_str(), item.line), ("x:Товар · А-101", 4));
        assert_eq!(item.start, source.find("<x:Товар").unwrap());
        assert_eq!(view.current(source.find("<пример>").unwrap()), Some(2));
        assert_eq!(view.nodes[2].parent, Some(1));
        let revision = doc.revision;
        view.toggle_fold(4, &mut doc);
        assert!(view
            .editor_layout(&doc)
            .hidden
            .into_iter()
            .eq(std::iter::once(5..7)));
        assert_eq!(doc.text, source);
        assert_eq!(doc.revision, revision);
        jump(&mut doc, source.find("<Цена>").unwrap());
        assert!(view.editor_layout(&doc).hidden.is_empty());
    }

    #[test]
    fn keeps_shared_closing_lines_visible_and_reports_incomplete_xml() {
        let mut doc = Document::untitled(1, 1);
        doc.set_text("<root>\n<a>\n<b/>\n</a><c/>\n</root>".to_owned());
        let mut view = XmlView::default();
        view.toggle_fold(2, &mut doc);
        assert!(view
            .editor_layout(&doc)
            .hidden
            .into_iter()
            .eq(std::iter::once(3..4)));
        doc.set_text("<root>\n<a>\n<b/>".to_owned());
        assert!(view.editor_layout(&doc).hidden.is_empty());
        assert_eq!(view.error.as_ref().map(|error| error.1), Some(2));
    }
}
