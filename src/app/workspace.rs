use super::*;

const SPLITTER_WIDTH: f32 = 10.0;
const MIN_SOURCE_WIDTH: f32 = 320.0;
const MIN_PREVIEW_WIDTH: f32 = 240.0;

impl NotepadApp {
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
            if !self.find.has_text_focus(ui.ctx()) {
                ui.ctx().memory_mut(|memory| memory.request_focus(id));
            }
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

        let active = self.active;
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

        self.document_workspace(ui, active);
    }

    fn document_workspace(&mut self, ui: &mut egui::Ui, active: usize) {
        let language = self.docs[active].language;
        if !self.preview_open || !matches!(language, Language::Markdown | Language::Csv) {
            self.source_pane(ui, active);
            return;
        }

        let area = ui.available_rect_before_wrap();
        let Some(mut source_width) = source_width(area.width(), self.settings.preview_fraction)
        else {
            let theme = self.theme.clone();
            ui.horizontal(|ui| {
                if widgets::chip(ui, &theme, "Editor", !self.narrow_preview_visible).clicked() {
                    self.narrow_preview_visible = false;
                    if !self.find.has_text_focus(ui.ctx()) {
                        self.focus_editor(ui.ctx());
                    }
                }
                if widgets::chip(ui, &theme, "Preview", self.narrow_preview_visible).clicked() {
                    self.narrow_preview_visible = true;
                    let editor_id = Id::new(("editor", self.docs[active].id));
                    ui.memory_mut(|m| {
                        for id in [
                            editor_id,
                            Id::new(FindState::QUERY_ID),
                            Id::new(FindState::REPLACEMENT_ID),
                        ] {
                            m.surrender_focus(id);
                        }
                    });
                }
            });
            // Opening Find or navigating to a result must reveal its source pane.
            if self.find.focus_query
                || (self.find.open && self.docs[active].scroll_to_byte.is_some())
            {
                self.narrow_preview_visible = false;
            }
            if self.narrow_preview_visible {
                self.preview_pane(ui, active);
            } else {
                self.source_pane(ui, active);
            }
            return;
        };

        ui.allocate_rect(area, Sense::hover());
        let at = |width| {
            Rect::from_min_size(
                Pos2::new(area.left() + width, area.top()),
                Vec2::new(SPLITTER_WIDTH, area.height()),
            )
        };
        let response = ui
            .interact(
                at(source_width),
                ui.make_persistent_id("preview-splitter"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_text("Drag to resize · Double-click to reset");
        let keyboard_delta = if response.has_focus() {
            ui.input_mut(|input| {
                let right = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowRight);
                let left = input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowLeft);
                (i32::from(right) - i32::from(left)) as f32 * 16.0
            })
        } else {
            0.0
        };
        let delta = response.drag_delta().x + keyboard_delta;
        if response.double_clicked() || delta != 0.0 {
            let available = area.width() - SPLITTER_WIDTH;
            self.settings.preview_fraction = if response.double_clicked() {
                session::DEFAULT_PREVIEW_FRACTION
            } else {
                let dragged =
                    (source_width + delta).clamp(MIN_SOURCE_WIDTH, available - MIN_PREVIEW_WIDTH);
                ((available - dragged) / available).clamp(0.15, 0.85)
            };
            source_width = (available * (1.0 - self.settings.preview_fraction))
                .clamp(MIN_SOURCE_WIDTH, available - MIN_PREVIEW_WIDTH);
            self.session_dirty = true;
        }

        let splitter = at(source_width);
        let theme = &self.theme;
        let s = theme.scheme;
        ui.painter().rect_filled(splitter, 0.0, s.surface);
        ui.painter().vline(
            splitter.center().x,
            splitter.y_range(),
            Stroke::new(1.0_f32, s.outline_variant),
        );
        let handle = Rect::from_center_size(splitter.center(), Vec2::new(4.0, 27.0));
        let handle_color = if response.hovered() || response.dragged() || response.has_focus() {
            s.primary
        } else {
            s.outline
        };
        ui.painter().rect_filled(handle, 2.0, handle_color);

        let source = Rect::from_min_max(area.min, Pos2::new(splitter.left(), area.bottom()));
        let preview = Rect::from_min_max(Pos2::new(splitter.right(), area.top()), area.max);
        let clip = ui.clip_rect();
        let mut source_ui = ui.child_ui(source, Layout::top_down(Align::Min));
        source_ui.set_clip_rect(source.intersect(clip));
        self.source_pane(&mut source_ui, active);
        let mut preview_ui = ui.child_ui(preview, Layout::top_down(Align::Min));
        preview_ui.set_clip_rect(preview.intersect(clip));
        self.preview_pane(&mut preview_ui, active);
    }

    fn preview_pane(&mut self, ui: &mut egui::Ui, active: usize) {
        let theme = &self.theme;
        let s = theme.scheme;
        let doc = &self.docs[active];
        let close = Frame::none()
            .fill(s.surface)
            .inner_margin(Margin::symmetric(10.0, 3.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = widgets::icon_button_small(
                        ui,
                        theme,
                        crate::icons::CLOSE,
                        "Close preview",
                        false,
                    )
                    .clicked();
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        widgets::icon(ui, crate::icons::VISIBILITY, 16.0, s.primary);
                        widgets::caption(
                            ui,
                            theme,
                            if doc.language == Language::Markdown {
                                "Markdown preview"
                            } else {
                                "CSV preview"
                            },
                            s.on_surface,
                        );
                    });
                    close
                })
                .inner
            })
            .inner;
        if close {
            self.preview_open = false;
            self.narrow_preview_visible = false;
            if !self.find.has_text_focus(ui.ctx()) {
                self.focus_editor(ui.ctx());
            }
            ui.ctx().request_repaint();
            return;
        }
        ui.push_id(("preview", doc.id), |ui| match doc.language {
            Language::Markdown => preview::show_markdown_preview(ui, theme, &doc.text),
            Language::Csv => preview::show_csv_preview(ui, theme, &doc.text),
            _ => {}
        });
    }

    pub(super) fn focus_editor(&self, ctx: &egui::Context) {
        if let Some(doc) = self.active_doc() {
            ctx.memory_mut(|m| m.request_focus(Id::new(("editor", doc.id))));
        }
    }

    fn source_pane(&mut self, ui: &mut egui::Ui, active: usize) {
        if !self.zen_mode && self.docs[active].language == Language::Xml {
            self.xml_source_pane(ui, active);
        } else {
            self.source_editor(ui, active, None);
        }
    }

    pub(super) fn source_editor(
        &mut self,
        ui: &mut egui::Ui,
        active: usize,
        folds: Option<&mut xml::XmlView>,
    ) {
        if self.find.open {
            self.find_bar(ui, active);
        }
        if self.docs[active].requested_selection.is_some() && !self.find.has_text_focus(ui.ctx()) {
            self.focus_editor(ui.ctx());
        }
        let mut folds = folds;
        let layout = folds
            .as_deref_mut()
            .map(|view| view.editor_layout(&self.docs[active]));
        let prefs = EditorPrefs {
            folds: layout.as_ref(),
            ..self.editor_prefs()
        };
        let event = editor::show(
            ui,
            &self.theme,
            &mut self.docs[active],
            &prefs,
            &self.find.matches,
            self.find.current,
            &mut self.highlight,
        );
        if event.changed {
            self.find.last_revision = 0;
            self.session_dirty = true;
        }
        if let Some(view) = folds {
            if let Some(line) = event.fold_line {
                view.toggle_fold(line, &mut self.docs[active]);
                ui.ctx().request_repaint();
            }
            if view.reveal_cursor(&self.docs[active]) {
                ui.ctx().request_repaint();
            }
        }
    }
}

fn source_width(width: f32, preview_fraction: f32) -> Option<f32> {
    let available = width - SPLITTER_WIDTH;
    (available >= MIN_SOURCE_WIDTH + MIN_PREVIEW_WIDTH).then(|| {
        (available * (1.0 - preview_fraction))
            .clamp(MIN_SOURCE_WIDTH, available - MIN_PREVIEW_WIDTH)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers, PointerButton, RawInput};

    fn document(ctx: &egui::Context, text: &str) -> NotepadApp {
        crate::install_fonts(ctx);
        let mut app = NotepadApp::from_settings(ctx, Settings::default(), None);
        app.new_document();
        let doc = app.active_doc_mut().unwrap();
        doc.language = Language::Markdown;
        doc.set_text(text.to_owned());
        app
    }

    fn frame(
        app: &mut NotepadApp,
        ctx: &egui::Context,
        width: f32,
        events: Vec<Event>,
    ) -> egui::FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, 420.0))),
            modifiers: events
                .iter()
                .find_map(|event| match event {
                    Event::Key { modifiers, .. } => Some(*modifiers),
                    _ => None,
                })
                .unwrap_or_default(),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            app.handle_shortcuts(ctx);
            egui::TopBottomPanel::bottom("test-status")
                .exact_height(24.0)
                .show(ctx, |ui| app.status_bar(ui));
            egui::CentralPanel::default()
                .frame(Frame::none())
                .show(ctx, |ui| app.editor_area(ui));
        })
    }

    fn key(key: Key, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn xml_gutter_folds_without_editing_and_find_reveals_the_hidden_match() {
        let ctx = egui::Context::default();
        let source = "<root>\n  <group>\n    <child>needle</child>\n  </group>\n</root>";
        let mut app = document(&ctx, source);
        app.active_doc_mut().unwrap().language = Language::Xml;
        let output = frame(&mut app, &ctx, 900.0, vec![]);
        let glyph = crate::icons::EXPAND_MORE.to_string();
        let mut arrows = output.shapes.iter().filter_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == glyph && text.pos.x < 22.0 => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        });
        let group = arrows.nth(1).expect("nested XML fold control");
        let click = |pressed| Event::PointerButton {
            pos: group,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(
            &mut app,
            &ctx,
            900.0,
            vec![Event::PointerMoved(group), click(true)],
        );
        frame(&mut app, &ctx, 900.0, vec![click(false)]);
        let revision = app.active_doc().unwrap().revision;
        let folded = frame(&mut app, &ctx, 900.0, vec![]);
        let number_drawn = |out: egui::FullOutput, label| {
            out.shapes.into_iter().any(|shape| {
            matches!(shape.shape, egui::Shape::Text(text) if text.galley.text() == label && text.pos.x < 60.0)
        })
        };
        assert!(!number_drawn(folded, "3"));
        app.find.query = "needle".to_owned();
        app.do_action(Action::FindNext, &ctx);
        let revealed = frame(&mut app, &ctx, 900.0, vec![]);
        assert!(number_drawn(revealed, "3"));
        assert_eq!(app.active_doc().unwrap().text, source);
        assert_eq!(app.active_doc().unwrap().revision, revision);
    }

    #[test]
    fn inline_find_keeps_keyboard_focus_and_does_not_edit_document() {
        let ctx = egui::Context::default();
        let original = "first needle\nsecond needle";
        let mut app = document(&ctx, original);
        let ctrl = Modifiers {
            ctrl: true,
            command: true,
            ..Modifiers::NONE
        };
        frame(&mut app, &ctx, 900.0, vec![]);
        frame(&mut app, &ctx, 900.0, vec![key(Key::F, ctrl)]);
        frame(
            &mut app,
            &ctx,
            900.0,
            vec![Event::Text("needle".to_owned())],
        );
        assert_eq!(app.find.matches.len(), 2);
        frame(
            &mut app,
            &ctx,
            900.0,
            vec![key(Key::Enter, Modifiers::NONE)],
        );
        assert_eq!(app.active_doc().unwrap().selection, Some((6, 12)));
        frame(&mut app, &ctx, 900.0, vec![key(Key::F3, Modifiers::NONE)]);
        assert_eq!(app.find.current, Some(1));
        assert!(app.find.has_text_focus(&ctx));
        frame(
            &mut app,
            &ctx,
            900.0,
            vec![key(Key::A, ctrl), Event::Text("second".to_owned())],
        );
        assert_eq!(app.find.query, "second");
        assert_eq!(app.find.matches.len(), 1);
        assert_eq!(app.active_doc().unwrap().text, original);
        frame(
            &mut app,
            &ctx,
            900.0,
            vec![key(Key::Escape, Modifiers::NONE)],
        );
        assert!(!app.find.open);
        let id = Id::new(("editor", app.active_doc().unwrap().id));
        assert!(ctx.memory(|m| m.has_focus(id)));
    }

    #[test]
    fn preview_can_be_resized_and_find_returns_to_source_at_narrow_widths() {
        let ctx = egui::Context::default();
        let mut app = document(&ctx, "# Title\nSome text");
        app.preview_open = true;
        let width = 1000.0;
        let x = source_width(width, app.settings.preview_fraction).unwrap() + SPLITTER_WIDTH / 2.0;
        let from = Pos2::new(x, 180.0);
        let to = Pos2::new(x + 95.0, from.y);
        let pointer = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&mut app, &ctx, width, vec![Event::PointerMoved(from)]);
        frame(&mut app, &ctx, width, vec![pointer(from, true)]);
        frame(&mut app, &ctx, width, vec![Event::PointerMoved(to)]);
        frame(&mut app, &ctx, width, vec![pointer(to, false)]);
        assert!(app.settings.preview_fraction < 0.32);
        assert!(source_width(569.0, app.settings.preview_fraction).is_none());
        assert_eq!(
            source_width(570.0, app.settings.preview_fraction),
            Some(320.0)
        );
        app.narrow_preview_visible = true;
        frame(&mut app, &ctx, 525.0, vec![]);
        assert!(app.narrow_preview_visible);
        app.do_action(Action::Find, &ctx);
        frame(&mut app, &ctx, 525.0, vec![]);
        assert!(!app.narrow_preview_visible);
        assert!(app.find.has_text_focus(&ctx));
    }

    #[test]
    fn compact_status_keeps_format_controls_visible() {
        let ctx = egui::Context::default();
        let mut app = document(&ctx, "# Title");
        let labels = |output: egui::FullOutput| -> Vec<String> {
            output
                .shapes
                .into_iter()
                .filter_map(|shape| match shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect()
        };
        let wide = labels(frame(&mut app, &ctx, 1000.0, vec![]));
        let narrow = labels(frame(&mut app, &ctx, 525.0, vec![]));
        assert!(wide.iter().any(|label| label.contains("words")));
        assert!(!narrow.iter().any(|label| label.contains("words")));
        for label in ["UTF-8", "LF", "Markdown"] {
            assert!(narrow.iter().any(|text| text == label));
        }
    }
}
