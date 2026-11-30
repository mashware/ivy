use super::*;

impl View {
    pub(super) fn sources(&mut self, ui: &mut egui::Ui) {
        let Some(service) = &self.service else {
            ui.label("The local cache directory is unavailable.");
            return;
        };
        let waiting = self.snapshot.is_none();
        let enabled = self.snapshot.as_ref().is_some_and(|s| s.enabled);
        let supported = self
            .snapshot
            .as_ref()
            .is_none_or(|s| s.status != Status::Unsupported);
        let clearing = self
            .snapshot
            .as_ref()
            .is_some_and(|s| s.status == Status::WaitingToClear);

        ui.strong("Claude Code · Local, unassigned history");
        if let Some(s) = &self.snapshot {
            if let Some(success) = s
                .last_success_at_ms
                .and_then(chrono::DateTime::from_timestamp_millis)
            {
                ui.label(format!(
                    "Last successful collection: {}",
                    success.with_timezone(&Local).format("%Y-%m-%d %H:%M %Z")
                ));
            }
            let scope = if enabled {
                "Selected"
            } else {
                "Previously selected"
            };
            match s.roots.as_slice() {
                [] => {}
                [root] => {
                    ui.small(format!("{scope} folder: {}", root.display()));
                }
                roots => {
                    ui.collapsing(format!("{scope} folders ({})", roots.len()), |ui| {
                        for root in roots {
                            ui.small(root.display().to_string());
                        }
                    });
                }
            }
            if s.has_history && !enabled {
                ui.small("Previously imported history is available.");
            }
        } else {
            ui.label("Loading local usage settings...");
        }
        let incompatible = self
            .snapshot
            .as_ref()
            .is_some_and(|s| s.status == Status::Incompatible);
        if !waiting && supported && !enabled && !clearing && !incompatible {
            ui.label("Choose the local folders containing Claude Code history.");
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.new_root)
                        .hint_text("Absolute folder path")
                        .desired_width(300.0),
                );
                let path = PathBuf::from(self.new_root.trim());
                if ui
                    .add_enabled(
                        path.is_absolute() && !self.roots.contains(&path) && self.roots.len() < 64,
                        egui::Button::new("Add folder"),
                    )
                    .clicked()
                {
                    self.roots.push(path);
                    self.new_root.clear();
                }
            });
            if let Some(default_root) = std::env::home_dir().map(|p| p.join(".claude/projects"))
                && ui
                    .add_enabled(
                        !self.roots.contains(&default_root) && self.roots.len() < 64,
                        egui::Button::new("Add Claude's default folder"),
                    )
                    .clicked()
            {
                self.roots.push(default_root);
            }
            let mut remove = None;
            for (index, root) in self.roots.iter().enumerate() {
                ui.push_id(index, |ui| {
                    ui.horizontal(|ui| {
                        if ui.small_button("Remove").clicked() {
                            remove = Some(index);
                        }
                        ui.label(root.display().to_string());
                    });
                });
            }
            if let Some(index) = remove {
                self.roots.remove(index);
            }
            if ui
                .add_enabled(
                    !self.roots.is_empty(),
                    egui::Button::new("Enable collection"),
                )
                .clicked()
            {
                service.enable(std::mem::take(&mut self.roots));
            }
        }
        let codex_enabled = self.codex.paint(
            ui,
            service,
            self.snapshot.as_ref(),
            !waiting && supported && !clearing && !incompatible,
        );
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    (enabled || codex_enabled) && !clearing,
                    egui::Button::new("Stop collection for all providers"),
                )
                .clicked()
            {
                service.stop();
            }
            let has_history = self.snapshot.as_ref().is_some_and(|s| {
                s.has_history
                    || s.enabled
                    || s.codex_enabled
                    || !s.roots.is_empty()
                    || !s.codex_roots.is_empty()
                    || matches!(s.status, Status::Error | Status::Incompatible)
            });
            if ui
                .add_enabled(
                    supported && has_history && !clearing,
                    egui::Button::new("Clear all collected usage..."),
                )
                .clicked()
            {
                self.confirm_clear = true;
            }
        });
        if self.confirm_clear {
            ui.label("Clear Ivy's stored accounting? If the original logs are gone, this history cannot be rebuilt.");
            ui.horizontal(|ui| {
                if ui.button("Clear all history and stop collection").clicked() {
                    service.clear();
                    self.hide_result = true;
                    self.confirm_clear = false;
                }
                if ui.button("Cancel").clicked() {
                    self.confirm_clear = false;
                }
            });
        }
    }
}
