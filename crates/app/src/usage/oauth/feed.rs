//! One provider's sign-in read: its consent, its cadence and its last reading, kept per window.
//! Off by default; turning it off forgets the reading and drops any read in flight at once.

use super::super::chip::{Agent, Reading, Source};
use super::Problem;
use eframe::egui;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};

/// Read again this long after the last read finished while the chip shows the provider, and on
/// opening the summary or AI usage when the reading is older than `FRESH`.
const CADENCE: Duration = Duration::from_secs(5 * 60);
const FRESH: Duration = Duration::from_secs(60);

type Reply = Result<Option<Reading>, Problem>;

struct Pending {
    result: mpsc::Receiver<Reply>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

pub(in super::super) struct Feed {
    agent: Agent,
    enabled: bool,
    pending: Option<Pending>,
    last_finished: Option<Instant>,
    /// The provider asked to wait until then.
    not_before: Option<Instant>,
    /// Opening a view asked for a fresher reading than the cadence would give.
    wanted: bool,
    reading: Option<Reading>,
    problem: Option<Problem>,
    /// Whether the client has a sign-in on disk, once a read has looked.
    signed_in: Option<bool>,
    #[cfg(test)]
    stub: Option<fn() -> Reply>,
}

impl Feed {
    fn new(agent: Agent) -> Self {
        Self {
            agent,
            enabled: false,
            pending: None,
            last_finished: None,
            not_before: None,
            wanted: false,
            reading: None,
            problem: None,
            signed_in: None,
            #[cfg(test)]
            stub: None,
        }
    }

    fn disable(&mut self) {
        self.enabled = false;
        self.pending = None;
        self.last_finished = None;
        self.not_before = None;
        self.wanted = false;
        self.reading = None;
        self.problem = None;
        self.signed_in = None;
    }

    /// What the chip reads for this provider, or `None` when the client's own read is the source:
    /// the reads are off, or the client has no sign-in on disk.
    pub(in super::super) fn source(&self) -> Option<Source> {
        if !self.enabled || self.signed_in == Some(false) {
            return None;
        }
        let name = self.agent.name();
        Some(match (&self.reading, self.problem) {
            (Some(reading), Some(problem)) => {
                let mut reading = reading.clone();
                reading.stale = problem == Problem::SignIn;
                reading.last_failure = Some(if reading.stale {
                    problem.text(self.agent).to_owned()
                } else {
                    format!("Last read failed: {}", problem.text(self.agent))
                });
                Source::Read(reading)
            }
            (Some(reading), None) => Source::Read(reading.clone()),
            (None, Some(problem)) => Source::Failed(problem.text(self.agent).into()),
            (None, None) if self.pending.is_some() => {
                Source::Waiting(format!("{name} sign-in read · reading now…"))
            }
            (None, None) => Source::Waiting(format!("{name} sign-in read · first read starting")),
        })
    }

    fn poll(&mut self, now: Instant) {
        let Some(pending) = &self.pending else { return };
        let reply = match pending.result.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(Problem::Unreachable),
        };
        let current = !pending.cancelled.load(Ordering::Relaxed) && self.enabled;
        self.pending = None;
        if !current {
            return;
        }
        self.last_finished = Some(now);
        match reply {
            Ok(Some(reading)) => {
                self.signed_in = Some(true);
                self.reading = Some(reading);
                self.problem = None;
            }
            Ok(None) => {
                self.signed_in = Some(false);
                self.reading = None;
                self.problem = None;
            }
            Err(problem) => {
                self.signed_in = Some(true);
                if let Problem::Busy(seconds) = problem {
                    self.not_before = Some(now + Duration::from_secs(seconds));
                }
                self.problem = Some(problem);
            }
        }
    }

    fn due(&self, now: Instant) -> Option<Duration> {
        if !self.enabled || self.pending.is_some() {
            return None;
        }
        let since = self
            .last_finished
            .map(|finished| now.saturating_duration_since(finished));
        let wait = match since {
            None => Duration::ZERO,
            Some(since) if self.wanted && since >= FRESH => Duration::ZERO,
            Some(since) => CADENCE.saturating_sub(since),
        };
        let held = self
            .not_before
            .map_or(Duration::ZERO, |until| until.saturating_duration_since(now));
        Some(wait.max(held))
    }

    fn tick(&mut self, ctx: &egui::Context, now: Instant) {
        match self.due(now) {
            Some(Duration::ZERO) => self.start(ctx),
            Some(wait) => ctx.request_repaint_after(wait),
            None => {}
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.wanted = false;
        let (sender, result) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&cancelled);
        let ctx = ctx.clone();
        let agent = self.agent;
        #[cfg(test)]
        let stub = self.stub;
        let spawned = std::thread::Builder::new()
            .name("allowance-sign-in-read".into())
            .spawn(move || {
                #[cfg(test)]
                let reply = stub.map_or_else(|| Err(Problem::Unreachable), |stub| stub());
                #[cfg(not(test))]
                let reply = super::read(
                    agent,
                    super::sign_in_path(
                        agent,
                        |name| std::env::var_os(name),
                        std::env::home_dir().as_deref(),
                    ),
                    chrono::Utc::now().timestamp(),
                );
                #[cfg(test)]
                let _ = agent;
                if !cancel.load(Ordering::Relaxed) {
                    let _ = sender.send(reply);
                    ctx.request_repaint();
                }
            });
        match spawned {
            Ok(_) => self.pending = Some(Pending { result, cancelled }),
            Err(_) => {
                self.last_finished = Some(Instant::now());
                self.problem = Some(Problem::Unreachable);
            }
        }
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        let (title, file, host) = match self.agent {
            Agent::Claude => (
                "Claude · Allowance from its sign-in",
                "~/.claude/.credentials.json",
                "api.anthropic.com",
            ),
            Agent::Codex => (
                "Codex · Allowance from its sign-in",
                "~/.codex/auth.json",
                "chatgpt.com",
            ),
        };
        ui.strong(title);
        ui.small(format!(
            "Reads the sign-in {} keeps in {file} without changing it, and sends it only to {host} \
             to ask for this account's allowance. It is never renewed, copied or stored.",
            self.agent.name()
        ));
        let mut enabled = self.enabled;
        if ui
            .checkbox(&mut enabled, "Read the allowance with this sign-in")
            .changed()
        {
            if enabled {
                self.enabled = true;
            } else {
                self.disable();
            }
        }
        if self.enabled && self.signed_in == Some(false) {
            ui.small(format!(
                "No {} sign-in found on this machine.",
                self.agent.name()
            ));
        }
        if let Some(problem) = self.problem.filter(|_| self.enabled) {
            ui.small(problem.text(self.agent));
        }
    }
}

/// Both providers' sign-in reads for one window.
pub(in super::super) struct Feeds {
    pub(in super::super) claude: Feed,
    pub(in super::super) codex: Feed,
}

impl Default for Feeds {
    fn default() -> Self {
        Self {
            claude: Feed::new(Agent::Claude),
            codex: Feed::new(Agent::Codex),
        }
    }
}

impl Feeds {
    /// Takes finished reads and starts the due ones. Every enabled provider is on the chip until
    /// its items can be chosen (#283, PR 3), so being enabled is being shown.
    pub(in super::super) fn begin_pass(&mut self, ctx: &egui::Context, now: Instant) {
        for feed in [&mut self.claude, &mut self.codex] {
            feed.poll(now);
            feed.tick(ctx, now);
        }
    }

    /// A view was opened: a reading older than a minute is read again now.
    pub(in super::super) fn opened(&mut self) {
        self.claude.wanted = true;
        self.codex.wanted = true;
    }

    pub(in super::super) fn show(&mut self, ui: &mut egui::Ui) {
        self.claude.show(ui);
        ui.separator();
        self.codex.show(ui);
    }
}

#[cfg(test)]
impl Feed {
    pub(in super::super) fn stub(&mut self, stub: fn() -> Reply) {
        self.enabled = true;
        self.stub = Some(stub);
    }

    pub(in super::super) fn wait_for_reply(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while self.pending.is_some() && Instant::now() < deadline {
            self.poll(Instant::now());
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub(in super::super) fn due_for_test(&self, now: Instant) -> Option<Duration> {
        self.due(now)
    }

    pub(in super::super) fn set_finished_for_test(&mut self, at: Instant) {
        self.last_finished = Some(at);
    }

    pub(in super::super) fn disable_for_test(&mut self) {
        self.disable();
    }
}
