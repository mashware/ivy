//! Explicit source selection and preview for a retained native review (D133).
use super::{Action, SessionReview};
use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    Changes,
    Document,
    Image,
}

impl SessionReview {
    pub(crate) fn show(
        &mut self,
        ui: &mut egui::Ui,
        theme: &crate::theme::Theme,
        can_send: bool,
    ) -> Option<Action> {
        self.poll_diff(ui.ctx());
        self.local.poll(ui.ctx());
        self.image.poll(ui.ctx());
        ui.push_id(("native-review", self.id), |ui| {
            tabs(self, ui);
            if !self.message.is_empty() {
                ui.label(&self.message);
            }
            feedback_status(self, ui);
            let ready = can_send && self.pending.is_none() && !self.uncertain;
            match self.tab {
                Tab::Changes => changes(self, ui, theme, ready),
                Tab::Document | Tab::Image => local(self, ui, theme, ready),
            }
        })
        .inner
    }
}

fn tabs(state: &mut SessionReview, ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        for (tab, label) in [
            (Tab::Changes, "Changes"),
            (Tab::Document, "Document"),
            (Tab::Image, "Image"),
        ] {
            if ui.selectable_label(state.tab == tab, label).clicked() {
                if state.tab != tab && (!state.draft.is_empty() || state.pending.is_some()) {
                    state.message = "Send or clear feedback before switching sources.".into();
                } else {
                    state.tab = tab;
                }
            }
        }
        if ui.button("Close review").clicked() {
            state.open = false;
        }
    });
}

fn feedback_status(state: &mut SessionReview, ui: &mut egui::Ui) {
    if state.read_pending {
        ui.label("Reading changes…");
    }
    if let Some(pending) = &state.pending {
        ui.label("Waiting for feedback acceptance…");
        egui::ScrollArea::vertical()
            .id_salt("pending-feedback-text")
            .max_height(60.0)
            .show(ui, |ui| {
                ui.label(&pending.text);
            });
    }
    if state.uncertain {
        ui.colored_label(
            egui::Color32::YELLOW,
            "Delivery is uncertain. Check the session before allowing another send.",
        );
        if ui
            .button("I checked the session; allow sending again")
            .clicked()
        {
            state.uncertain = false;
            state.pending = None;
        }
    }
    let clear = state.pending.is_none() && !state.uncertain && state.has_unsent();
    if ui
        .add_enabled(clear, egui::Button::new("Clear unsent feedback"))
        .clicked()
    {
        state.draft.clear();
        state.version = state.version.wrapping_add(1);
        if let Some(diff) = &mut state.diff {
            diff.review.discard_comments();
        }
    }
}

fn changes(
    state: &mut SessionReview,
    ui: &mut egui::Ui,
    theme: &crate::theme::Theme,
    ready: bool,
) -> Option<Action> {
    let mut action = None;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(!state.read_pending, egui::Button::new("Refresh changes"))
            .clicked()
        {
            action = Some(Action::Refresh);
        }
        if state.truncated {
            ui.label("Changes list truncated.");
        }
    });
    let unsent = state.has_unsent();
    egui::ScrollArea::horizontal()
        .id_salt("native-changes")
        .max_height(65.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                for change in &state.changes {
                    let label = format!(
                        "{} / {}  +{} −{}",
                        change.label, change.path, change.added, change.deleted
                    );
                    if ui
                        .add_enabled(!state.read_pending, egui::Button::new(label))
                        .clicked()
                    {
                        if unsent {
                            state.message =
                                "Send or clear the current review before opening another diff."
                                    .into();
                        } else {
                            action = Some(Action::Diff {
                                root: change.root.clone(),
                                path: change.path.clone(),
                            });
                        }
                    }
                }
            });
        });
    if let Some(diff) = &mut state.diff {
        let suffix = if diff.truncated { " · truncated" } else { "" };
        ui.label(format!(
            "Session #{} · {} · HEAD at read{suffix}",
            state.id, diff.path
        ))
        .on_hover_text(format!(
            "Root: {:?}\nSnapshot: {:016x}\nObserved: {:?}",
            diff.root, diff.digest, diff.observed
        ));
        diff.review.native();
        diff.review.set_theme(*theme);
        let source = format!(
            "{} / root {:?} / {} / HEAD at read / {:016x} / {:?}",
            state.id, diff.root, diff.path, diff.digest, diff.observed
        );
        let size = egui::vec2(
            ui.available_width(),
            ui.available_height().clamp(180.0, 420.0),
        );
        let rect = egui::Rect::from_min_size(ui.next_widget_position(), size);
        let identity =
            egui::Id::new(("native-diff", state.id, &diff.root, &diff.path, diff.digest));
        let mut body = ui.new_child(
            egui::UiBuilder::new()
                .id(identity)
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let submitted =
            diff.review
                .show(&mut body, &diff.document, &source, &state.directory, ready);
        ui.advance_cursor_after_rect(body.min_rect());
        if let Some(text) = submitted {
            action = Some(Action::Send(text));
        }
    }
    action
}

fn local(
    state: &mut SessionReview,
    ui: &mut egui::Ui,
    theme: &crate::theme::Theme,
    ready: bool,
) -> Option<Action> {
    let local = if state.tab == Tab::Document {
        &mut state.local
    } else {
        &mut state.image
    };
    ui.horizontal(|ui| {
        ui.label("Local path:");
        ui.text_edit_singleline(&mut local.path);
        if ui.button("Open").clicked() {
            if !state.draft.is_empty() || state.pending.is_some() {
                state.message =
                    "Send or clear feedback before opening a different local source.".into();
            } else {
                local.start(&state.directory, ui.ctx());
            }
        }
    });
    if let Some(path) = &local.source {
        ui.label(path.display().to_string()).on_hover_text(format!(
            "Snapshot: {:016x}\nObserved: {:?}",
            local.digest, local.observed
        ));
    }
    if !local.error.is_empty() {
        ui.label(&local.error);
    }
    ui.allocate_ui_with_layout(
        egui::vec2(
            ui.available_width(),
            (ui.available_height() - 205.0).clamp(80.0, 320.0),
        ),
        egui::Layout::top_down(egui::Align::Min),
        |ui| local.show(ui, theme),
    );
    ui.label("Feedback for this source");
    let editor = egui::TextEdit::multiline(&mut state.draft)
        .desired_rows(2)
        .desired_width(f32::INFINITY);
    if ui.add_enabled(!local.loading(), editor).changed() {
        state.version = state.version.wrapping_add(1);
    }
    let text = format!(
        "Review for Gentle session {}\nLaunch directory: {:?}\nLocal source: {:?}\nContent fingerprint: {:016x}\nObserved: {:?}\n\n{}",
        state.id, state.directory, local.source, local.digest, local.observed, state.draft
    );
    let safe = text
        .chars()
        .all(|c| !c.is_control() || matches!(c, '\n' | '\t'));
    ui.label("Preview:");
    egui::ScrollArea::vertical()
        .id_salt("local-review-preview")
        .max_height(60.0)
        .show(ui, |ui| {
            ui.add(egui::Label::new(&text).selectable(true));
        });
    if !safe || text.len() > 16 * 1024 {
        ui.label("Feedback must be at most 16 KiB and contain no control characters except tabs and newlines.");
    }
    let allowed = ready
        && !local.loading()
        && local.source.is_some()
        && !state.draft.trim().is_empty()
        && safe
        && text.len() <= 16 * 1024;
    ui.add_enabled(allowed, egui::Button::new("Send to session"))
        .clicked()
        .then_some(Action::Send(text))
}
