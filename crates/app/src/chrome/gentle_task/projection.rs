//! Native Board identities come from the launch worktree and producer questions (D133).
use super::*;
use std::sync::mpsc;

#[derive(Default)]
pub(super) struct Project {
    identity: Option<crate::project::Identity>,
    job: Option<mpsc::Receiver<Result<crate::project::Identity, String>>>,
    started: bool,
}

impl Project {
    pub(super) fn poll(&mut self, directory: &std::path::Path, ctx: &egui::Context) {
        if !self.started {
            self.started = true;
            let path = directory.to_owned();
            let wake = ctx.clone();
            let (send, receive) = mpsc::sync_channel(1);
            if std::thread::Builder::new()
                .name("gentle-project".into())
                .spawn(move || {
                    let _ = send.send(crate::project::resolve(&path));
                    wake.request_repaint();
                })
                .is_ok()
            {
                self.job = Some(receive);
            }
        }
        if let Some(job) = &self.job {
            match job.try_recv() {
                Ok(result) => {
                    self.identity = result.ok();
                    self.job = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.job = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
    }
}

pub(crate) struct Entry {
    pub(crate) destination: crate::board::Destination,
    pub(crate) directory: PathBuf,
    pub(crate) project: Option<crate::project::Identity>,
    pub(crate) questions: Vec<String>,
    pub(crate) connected: bool,
}

pub(crate) fn entries(window: &Window) -> Vec<Entry> {
    if !window.gentle_enabled {
        return Vec::new();
    }
    window
        .chrome
        .gentle_task
        .sessions
        .iter()
        .map(|(&id, task)| Entry {
            destination: crate::board::Destination::Gentle(id),
            directory: task.directory.clone(),
            project: task.project.identity.clone(),
            questions: task
                .dialogs
                .iter()
                .filter(|dialog| {
                    matches!(dialog.status, Status::Waiting | Status::Uncertain)
                        && dialog
                            .question
                            .deadline
                            .is_none_or(|at| at > std::time::Instant::now())
                })
                .map(|dialog| dialog.question.title.clone())
                .collect(),
            connected: task.session.is_some(),
        })
        .collect()
}

pub(crate) fn open(window: &mut Window, id: u64, ctx: &egui::Context) {
    if window.gentle_enabled && window.chrome.gentle_task.sessions.contains_key(&id) {
        window.chrome.gentle_task.selected_conversation = Some(id);
        window.chrome.gentle_task.conversation_focus = true;
        crate::sidebar::close(window, ctx);
        ctx.request_repaint();
    }
}
