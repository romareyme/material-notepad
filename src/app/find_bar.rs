use super::*;

impl NotepadApp {
    pub(super) fn find_bar(&mut self, ui: &mut egui::Ui, active: usize) {
        let theme = self.theme.clone();
        let s = theme.scheme;
        let query_id = Id::new(FindState::QUERY_ID);
        let replacement_id = Id::new(FindState::REPLACEMENT_ID);
        if self.find.focus_query {
            ui.memory_mut(|m| m.request_focus(query_id));
            self.find.focus_query = false;
        }
        self.find.refresh(&self.docs[active]);
        let query_focused = ui.memory(|m| m.has_focus(query_id));
        let mut step = query_focused
            .then(|| {
                ui.input_mut(|input| {
                    if input.consume_key(egui::Modifiers::SHIFT, egui::Key::Enter) {
                        Some(false)
                    } else if input.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                        Some(true)
                    } else {
                        None
                    }
                })
            })
            .flatten();
        let mut close = false;
        let mut replace_one = false;
        let mut replace_all = false;
        let mut query_changed = false;

        Frame::none()
            .fill(s.surface)
            .inner_margin(Margin::symmetric(8.0, 4.0))
            .show(ui, |ui| {
                let width = ui.available_width();
                ui.set_width(width);
                let inline_options = width >= 635.0;
                let field_width = if inline_options {
                    (width - 411.0).clamp(170.0, 360.0)
                } else {
                    (width - 104.0).clamp(80.0, 360.0)
                };
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let count = if self.find.query.is_empty() || self.find.error.is_some() {
                        String::new()
                    } else if self.find.matches.is_empty() {
                        "No matches".to_owned()
                    } else if let Some(index) = self.find.current {
                        format!("{} of {}", index + 1, self.find.matches.len())
                    } else {
                        format!("{} matches", self.find.matches.len())
                    };
                    query_changed = find_input(
                        ui,
                        &theme,
                        query_id,
                        &mut self.find.query,
                        "Find",
                        &count,
                        field_width,
                    )
                    .changed();
                    ui.add_enabled_ui(!self.find.matches.is_empty() || query_changed, |ui| {
                        if widgets::icon_button_small(
                            ui,
                            &theme,
                            crate::icons::ARROW_UP,
                            "Previous (Shift+Enter / Shift+F3)",
                            false,
                        )
                        .clicked()
                        {
                            step = Some(false);
                        }
                        if widgets::icon_button_small(
                            ui,
                            &theme,
                            crate::icons::ARROW_DOWN,
                            "Next (Enter / F3)",
                            false,
                        )
                        .clicked()
                        {
                            step = Some(true);
                        }
                    });
                    if inline_options {
                        self.find_options(ui, &theme);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close = widgets::icon_button_small(
                            ui,
                            &theme,
                            crate::icons::CLOSE,
                            "Close search (Esc)",
                            false,
                        )
                        .clicked();
                    });
                });
                if !inline_options {
                    ui.horizontal_wrapped(|ui| self.find_options(ui, &theme));
                }

                self.find.refresh(&self.docs[active]);
                if let Some(error) = &self.find.error {
                    ui.label(
                        RichText::new(format!("Invalid pattern: {error}"))
                            .font(theme.type_scale.label_small.clone())
                            .color(s.error),
                    );
                }
                if self.find.replace {
                    let mut response = |ui: &mut egui::Ui, find: &mut FindState| {
                        find_input(
                            ui,
                            &theme,
                            replacement_id,
                            &mut find.replacement,
                            "Replace with",
                            "",
                            (width - 204.0).clamp(88.0, 360.0),
                        );
                        ui.add_enabled_ui(!find.matches.is_empty(), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                replace_one =
                                    widgets::tonal_button(ui, &theme, "Replace", None).clicked();
                                replace_all =
                                    widgets::text_button(ui, &theme, "Replace all").clicked();
                            });
                        });
                    };
                    ui.horizontal_wrapped(|ui| response(ui, &mut self.find));
                }
            });

        if close {
            self.find.close();
            self.focus_editor(ui.ctx());
            return;
        }
        let doc = &mut self.docs[active];
        if let Some(forward) = step {
            self.find.step(doc, forward);
            if query_focused {
                ui.memory_mut(|m| m.request_focus(query_id));
            }
        }
        if replace_one && self.find.replace_current(doc) {
            self.session_dirty = true;
        }
        if replace_all {
            let count = self.find.replace_all(doc);
            if count > 0 {
                self.session_dirty = true;
                self.snackbar = Some(Snackbar {
                    text: format!(
                        "Replaced {count} occurrence{}",
                        if count == 1 { "" } else { "s" }
                    ),
                    created: Instant::now(),
                });
            }
        }
        if query_changed || step.is_some() || replace_one || replace_all {
            ui.ctx().request_repaint();
        }
    }

    fn find_options(&mut self, ui: &mut egui::Ui, theme: &Theme) {
        for (label, tooltip, enabled) in [
            ("Aa", "Match case", &mut self.find.options.case_sensitive),
            (
                "Word",
                "Match whole word",
                &mut self.find.options.whole_word,
            ),
            (".*", "Regular expression", &mut self.find.options.regex),
            (
                "Wrap",
                "Continue from the other end of the document",
                &mut self.find.options.wrap,
            ),
        ] {
            if widgets::chip(ui, theme, label, *enabled)
                .on_hover_text(tooltip)
                .clicked()
            {
                *enabled = !*enabled;
                ui.ctx().request_repaint();
            }
        }
        let label = if self.find.replace {
            "Hide replace"
        } else {
            "Replace…"
        };
        if widgets::text_button(ui, theme, label).clicked() {
            self.find.replace = !self.find.replace;
            if !self.find.replace && ui.memory(|m| m.has_focus(Id::new(FindState::REPLACEMENT_ID)))
            {
                ui.memory_mut(|m| m.request_focus(Id::new(FindState::QUERY_ID)));
            }
        }
    }
}

fn find_input(
    ui: &mut egui::Ui,
    theme: &Theme,
    id: Id,
    value: &mut String,
    hint: &str,
    suffix: &str,
    width: f32,
) -> egui::Response {
    let s = theme.scheme;
    let focused = ui.memory(|m| m.has_focus(id));
    let suffix_width = if suffix.is_empty() {
        0.0
    } else {
        ui.fonts(|fonts| {
            fonts
                .layout_no_wrap(
                    suffix.to_owned(),
                    theme.type_scale.label_small.clone(),
                    s.on_surface_variant,
                )
                .size()
                .x
                + 6.0
        })
        .min(width * 0.48)
    };
    Frame::none()
        .fill(s.surface_container_lowest)
        .rounding(widgets::RADIUS_SMALL)
        .stroke(Stroke::new(
            1.0_f32,
            if focused {
                s.primary
            } else {
                s.outline_variant
            },
        ))
        .inner_margin(Margin::symmetric(8.0, 6.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let response = ui.add(
                    egui::TextEdit::singleline(value)
                        .id(id)
                        .frame(false)
                        .margin(Margin::ZERO)
                        .font(theme.type_scale.body_medium.clone())
                        .hint_text(hint)
                        .desired_width((width - 16.0 - suffix_width).max(28.0)),
                );
                if !suffix.is_empty() {
                    ui.allocate_ui_with_layout(
                        Vec2::new(suffix_width - 4.0, 0.0),
                        Layout::right_to_left(Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(suffix)
                                        .font(theme.type_scale.label_small.clone())
                                        .color(s.on_surface_variant),
                                )
                                .truncate(true),
                            );
                        },
                    );
                }
                response
            })
            .inner
        })
        .inner
}
