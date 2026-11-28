//! Review state belongs to one native session and never follows console focus.
mod local;
mod ui;

use super::{diff::Document, review::Review};
use std::path::PathBuf;

pub(crate) struct Change {
    pub root: String,
    pub path: String,
    pub label: String,
    pub added: u64,
    pub deleted: u64,
}

pub(crate) enum Action {
    Refresh,
    Diff { root: String, path: String },
    Send(String),
}

struct Diff {
    root: String,
    path: String,
    digest: u64,
    observed: std::time::SystemTime,
    truncated: bool,
    document: Document,
    review: Review,
}

struct Pending {
    id: u64,
    text: String,
    draft: String,
    version: u64,
    comment_ids: Vec<u64>,
}

pub(crate) struct SessionReview {
    id: u64,
    directory: PathBuf,
    pub open: bool,
    changes: Vec<Change>,
    truncated: bool,
    diff: Option<Diff>,
    local: local::Local,
    image: local::Local,
    tab: ui::Tab,
    message: String,
    draft: String,
    version: u64,
    pending: Option<Pending>,
    next_submission: u64,
    awaiting_receipt: Option<u64>,
    uncertain: bool,
    read_pending: bool,
}

impl SessionReview {
    pub(crate) fn new(id: u64, directory: PathBuf) -> Self {
        Self {
            id,
            directory,
            open: false,
            changes: Vec::new(),
            truncated: false,
            diff: None,
            local: local::Local::default(),
            image: local::Local::default(),
            tab: ui::Tab::Changes,
            message: String::new(),
            draft: String::new(),
            version: 0,
            pending: None,
            next_submission: 0,
            awaiting_receipt: None,
            uncertain: false,
            read_pending: false,
        }
    }

    pub(crate) fn set_changes(&mut self, changes: Vec<Change>, truncated: bool) {
        self.read_pending = false;
        self.changes = changes;
        self.truncated = truncated;
        self.message.clear();
    }

    pub(crate) fn install_diff(
        &mut self,
        root: String,
        path: String,
        text: String,
        truncated: bool,
    ) {
        self.read_pending = false;
        use std::hash::{Hash, Hasher};
        if self.has_unsent() {
            self.message = "Send or clear the current review before opening another diff.".into();
            return;
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        text.hash(&mut hash);
        match Document::parse(&text) {
            Ok(document) => {
                self.diff = Some(Diff {
                    root,
                    path,
                    digest: hash.finish(),
                    observed: std::time::SystemTime::now(),
                    truncated,
                    document,
                    review: Review::default(),
                });
                self.message.clear();
                self.tab = ui::Tab::Changes;
            }
            Err(error) => self.message = error,
        }
    }

    pub(crate) fn fail(&mut self, reason: String) {
        self.read_pending = false;
        self.message = reason;
    }
    pub(crate) fn begin_read(&mut self) -> bool {
        if self.read_pending {
            return false;
        }
        self.read_pending = true;
        true
    }
    pub(crate) fn has_unsent(&self) -> bool {
        !self.draft.is_empty()
            || self.pending.is_some()
            || self.uncertain
            || self.diff.as_ref().is_some_and(|d| d.review.has_comments())
    }
    pub(crate) fn is_pending(&self) -> bool {
        self.pending.is_some() && !self.uncertain
    }
    pub(crate) fn awaiting_receipt(&self) -> bool {
        self.awaiting_receipt.is_some()
    }
    pub(crate) fn is_uncertain(&self) -> bool {
        self.uncertain
    }
    pub(crate) fn begin_submission(&mut self, text: &str) {
        let comment_ids = if self.tab == ui::Tab::Changes {
            self.diff
                .as_ref()
                .map_or_else(Vec::new, |d| d.review.comment_ids())
        } else {
            Vec::new()
        };
        self.next_submission += 1;
        self.awaiting_receipt = Some(self.next_submission);
        self.pending = Some(Pending {
            id: self.next_submission,
            text: text.to_owned(),
            draft: self.draft.clone(),
            version: self.version,
            comment_ids,
        });
    }
    pub(crate) fn accepted(&mut self) {
        let receipt = self.awaiting_receipt.take();
        if self
            .pending
            .as_ref()
            .is_some_and(|pending| Some(pending.id) == receipt)
            && let Some(pending) = self.pending.take()
        {
            if pending.comment_ids.is_empty()
                && self.version == pending.version
                && self.draft == pending.draft
            {
                self.draft.clear();
            }
            if let Some(diff) = &mut self.diff {
                diff.review.remove_submitted(&pending.comment_ids);
            }
        }
        self.uncertain = false;
        self.message = "Feedback accepted by the session.".into();
    }
    pub(crate) fn rejected(&mut self, reason: String, uncertain: bool) {
        if !uncertain {
            self.pending = None;
            self.awaiting_receipt = None;
        }
        self.uncertain = uncertain;
        self.message = reason;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;
    use std::time::{Duration, Instant};

    fn rendered(state: &mut SessionReview, ctx: &egui::Context) -> String {
        let output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1000.0, 850.0),
                )),
                ..Default::default()
            },
            |ui| {
                state.show(ui, &crate::theme::Theme::default(), true);
            },
        );
        fn collect(shape: &egui::Shape, text: &mut String) {
            match shape {
                egui::Shape::Text(label) => {
                    text.push_str(&label.galley.job.text);
                    text.push('\n');
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        collect(shape, text);
                    }
                }
                _ => {}
            }
        }
        let mut text = String::new();
        for shape in &output.shapes {
            collect(&shape.shape, &mut text);
        }
        output.drop_without_applying_deltas();
        text
    }

    #[test]
    fn late_acceptance_preserves_visible_edits_after_uncertain_delivery() {
        let ctx = egui::Context::default();
        let mut state = SessionReview::new(7, std::env::temp_dir().join("worktree-a"));
        state.tab = ui::Tab::Document;
        state.draft = "first feedback".into();
        state.begin_submission("exact submitted feedback");
        state.draft.push_str(" plus late edit");
        state.version += 1;
        state.rejected("Connection outcome unknown".into(), true);
        let unknown = rendered(&mut state, &ctx);
        assert!(unknown.contains("Delivery is uncertain"), "{unknown}");
        assert!(
            unknown.contains("first feedback plus late edit"),
            "{unknown}"
        );
        state.accepted();
        let accepted = rendered(&mut state, &ctx);
        assert!(
            accepted.contains("Feedback accepted by the session"),
            "{accepted}"
        );
        assert!(
            accepted.contains("first feedback plus late edit"),
            "{accepted}"
        );
        assert!(!accepted.contains("Delivery is uncertain"), "{accepted}");
        state.begin_submission("exact submitted updated feedback");
        state.accepted();
        let cleared = rendered(&mut state, &ctx);
        assert!(
            !cleared.contains("first feedback plus late edit"),
            "{cleared}"
        );
    }

    struct Directory(PathBuf);
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn local_documents_keep_their_observed_content_across_worktree_switches() {
        let mut nonce = [0; 8];
        getrandom::fill(&mut nonce).unwrap();
        let root = Directory(std::env::temp_dir().join(format!(
            "ivy-native-snapshot-{:x}",
            u64::from_ne_bytes(nonce)
        )));
        eprintln!("owned snapshot fixture: {}", root.0.display());
        for name in ["a", "b"] {
            std::fs::create_dir_all(root.0.join(name)).unwrap();
        }
        std::fs::write(root.0.join("a/plan.md"), "# OBSERVED_A_PLAN\n").unwrap();
        std::fs::write(root.0.join("b/plan.md"), "# OBSERVED_B_PLAN\n").unwrap();
        let ctx = egui::Context::default();
        let mut a = SessionReview::new(1, root.0.join("a"));
        let mut b = SessionReview::new(2, root.0.join("b"));
        for state in [&mut a, &mut b] {
            state.tab = ui::Tab::Document;
            state.local.path = "plan.md".into();
            state.local.start(&state.directory, &ctx);
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if rendered(&mut a, &ctx).contains("OBSERVED_A_PLAN")
                && rendered(&mut b, &ctx).contains("OBSERVED_B_PLAN")
            {
                break;
            }
            assert!(Instant::now() < deadline, "local snapshots did not load");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::fs::write(root.0.join("a/plan.md"), "# CHANGED_ON_DISK\n").unwrap();
        let a_text = rendered(&mut a, &ctx);
        let b_text = rendered(&mut b, &ctx);
        assert!(a_text.contains("OBSERVED_A_PLAN"), "{a_text}");
        assert!(
            !a_text.contains("CHANGED_ON_DISK") && !a_text.contains("OBSERVED_B_PLAN"),
            "{a_text}"
        );
        assert!(
            b_text.contains("OBSERVED_B_PLAN") && !b_text.contains("OBSERVED_A_PLAN"),
            "{b_text}"
        );
    }
}
