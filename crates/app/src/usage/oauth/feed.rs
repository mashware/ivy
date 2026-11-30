//! One provider's sign-in read: its consent, its cadence and its last reading, kept per window.
//! D135 requires immediate forgetting on revocation while the physical worker drains before reuse.

use super::super::chip::{Agent, Reading, Source};
use super::{Outcome, Owner, Problem};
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

type Reply = Outcome;

#[cfg(test)]
type Stub = Arc<dyn Fn(&AtomicBool) -> Reply + Send + Sync>;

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
    requested: Option<bool>,
    pending: Option<Pending>,
    last_finished: Option<Instant>,
    /// The provider asked to wait until then.
    not_before: Option<(Instant, Duration)>,
    /// Opening a view asked for a fresher reading than the cadence would give.
    wanted: bool,
    reading: Option<Reading>,
    reading_owner: Option<Owner>,
    problem: Option<Problem>,
    /// Whether the client has a sign-in on disk, once a read has looked.
    signed_in: Option<bool>,
    #[cfg(test)]
    stub: Option<Stub>,
}

impl Feed {
    fn new(agent: Agent) -> Self {
        Self {
            agent,
            enabled: false,
            requested: None,
            pending: None,
            last_finished: None,
            not_before: None,
            wanted: false,
            reading: None,
            reading_owner: None,
            problem: None,
            signed_in: None,
            #[cfg(test)]
            stub: None,
        }
    }

    pub(in super::super) fn set_enabled(&mut self, enabled: bool) {
        if enabled {
            self.enabled = true;
        } else if self.enabled {
            self.disable();
        }
    }
    pub(in super::super) fn take_request(&mut self) -> Option<bool> {
        self.requested.take()
    }

    fn disable(&mut self) {
        self.enabled = false;
        if let Some(pending) = &self.pending {
            pending.cancelled.store(true, Ordering::Relaxed);
        }
        self.last_finished = None;
        self.not_before = None;
        self.wanted = false;
        self.reading = None;
        self.reading_owner = None;
        self.problem = None;
        self.signed_in = None;
    }

    /// What the chip reads for this provider, or `None` when the client's own read is the source:
    /// the reads are off, or the client has no sign-in on disk.
    pub(in super::super) fn source(&self, now: i64) -> Option<Source> {
        if !self.enabled || self.signed_in == Some(false) {
            return None;
        }
        let name = self.agent.name();
        let reading = self.reading.as_ref().map(|reading| {
            let mut reading = reading.clone();
            for named in &mut reading.windows {
                named.window.expired = named.window.resets_at.is_some_and(|at| at <= now);
            }
            if let Some(problem) = self.problem {
                reading.stale = problem == Problem::SignIn;
                reading.last_failure = Some(if reading.stale {
                    problem.text(self.agent).to_owned()
                } else {
                    format!("Last read failed: {}", problem.text(self.agent))
                });
            }
            reading
        });
        Some(match (reading, self.problem) {
            (Some(reading), _) => Source::Read(reading),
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
            Err(mpsc::TryRecvError::Disconnected) => Outcome {
                owner: None,
                result: Err(Problem::Unreachable),
            },
        };
        let current = !pending.cancelled.load(Ordering::Relaxed) && self.enabled;
        self.pending = None;
        if !current {
            return;
        }
        self.last_finished = Some(now);
        match reply.result {
            Ok(Some(reading)) => {
                self.signed_in = Some(true);
                self.reading = Some(reading);
                self.reading_owner = reply.owner;
                self.problem = None;
            }
            Ok(None) => {
                self.signed_in = Some(false);
                self.reading = None;
                self.reading_owner = None;
                self.problem = None;
            }
            Err(problem) => {
                self.signed_in = Some(true);
                if reply.owner.is_none() || reply.owner != self.reading_owner {
                    self.reading = None;
                    self.reading_owner = None;
                }
                if let Problem::Busy(seconds) = problem {
                    self.not_before = Some((now, Duration::from_secs(seconds)));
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
        let held = self.not_before.map_or(Duration::ZERO, |(started, delay)| {
            delay.saturating_sub(now.saturating_duration_since(started))
        });
        Some(wait.max(held))
    }

    fn tick(&mut self, ctx: &egui::Context, now: Instant) {
        match self.due(now) {
            Some(Duration::ZERO) => self.start(ctx),
            // D135 preserves the provider hold separately from the native window's wake horizon.
            Some(wait) => ctx.request_repaint_after(wait.min(CADENCE)),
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
        let stub = self.stub.clone();
        let spawned = std::thread::Builder::new()
            .name("allowance-sign-in-read".into())
            .spawn(move || {
                #[cfg(test)]
                let reply = if cancel.load(Ordering::Relaxed) {
                    Outcome {
                        owner: None,
                        result: Err(Problem::Unreachable),
                    }
                } else {
                    stub.map_or_else(
                        || Outcome {
                            owner: None,
                            result: Err(Problem::Unreachable),
                        },
                        |stub| stub(&cancel),
                    )
                };
                #[cfg(not(test))]
                let reply = super::read_cancelled(
                    agent,
                    super::configured_path(agent),
                    chrono::Utc::now().timestamp(),
                    &cancel,
                );
                #[cfg(test)]
                let _ = agent;
                // Revocation suppresses publication, but physical completion must release admission.
                let _ = sender.send(reply);
                ctx.request_repaint();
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
        let (title, host) = match self.agent {
            Agent::Claude => ("Claude · Allowance from its sign-in", "api.anthropic.com"),
            Agent::Codex => ("Codex · Allowance from its sign-in", "chatgpt.com"),
        };
        let file = match super::configured_path(self.agent) {
            Ok(Some(path)) => path.display().to_string(),
            Ok(None) => "an unavailable sign-in location".into(),
            Err(_) => "an invalid configured sign-in location".into(),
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
            if self.agent == Agent::Codex {
                self.requested = Some(enabled);
            } else {
                self.set_enabled(enabled);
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
    #[cfg(test)]
    pub(in super::super) fn begin_pass(&mut self, ctx: &egui::Context, now: Instant) {
        self.begin_pass_shown(ctx, now, [true, true]);
    }
    pub(in super::super) fn begin_pass_shown(
        &mut self,
        ctx: &egui::Context,
        now: Instant,
        shown: [bool; 2],
    ) {
        for (feed, shown) in [&mut self.claude, &mut self.codex].into_iter().zip(shown) {
            feed.poll(now);
            if shown {
                feed.tick(ctx, now);
            }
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
mod tests {
    use super::*;
    impl Feed {
        pub(in crate::usage) fn stub(&mut self, stub: fn() -> Result<Option<Reading>, Problem>) {
            self.stub_outcome(move |_| Outcome::from_test_result(stub()));
        }

        pub(in crate::usage) fn stub_outcome(
            &mut self,
            stub: impl Fn(&AtomicBool) -> Outcome + Send + Sync + 'static,
        ) {
            self.enabled = true;
            self.stub = Some(Arc::new(stub));
        }

        pub(in crate::usage) fn stub_without_consent(
            &mut self,
            stub: impl Fn(&AtomicBool) -> Outcome + Send + Sync + 'static,
        ) {
            self.stub = Some(Arc::new(stub));
        }

        pub(in crate::usage) fn complete_worker_at_for_test(&mut self, now: Instant) {
            let pending = self
                .pending
                .as_mut()
                .expect("a physical worker was admitted");
            let reply = pending.result.recv_timeout(WAIT).unwrap();
            let (sender, result) = mpsc::sync_channel(1);
            sender.send(reply).unwrap();
            pending.result = result;
            self.poll(now);
        }

        pub(in crate::usage) fn wait_for_reply(&mut self) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while self.pending.is_some() && Instant::now() < deadline {
                self.poll(Instant::now());
                std::thread::sleep(Duration::from_millis(2));
            }
        }

        pub(in crate::usage) fn due_for_test(&self, now: Instant) -> Option<Duration> {
            self.due(now)
        }

        pub(in crate::usage) fn set_finished_for_test(&mut self, at: Instant) {
            self.last_finished = Some(at);
        }

        pub(in crate::usage) fn disable_for_test(&mut self) {
            self.disable();
        }

        pub(in crate::usage) fn fixture_reading(&mut self, reading: Reading) {
            self.enabled = true;
            self.signed_in = Some(true);
            self.reading = Some(reading);
            self.reading_owner = Some(Owner::fixture("display"));
            self.problem = None;
            self.last_finished = Some(Instant::now());
            self.not_before = None;
            self.wanted = false;
        }

        pub(in crate::usage) fn fixture_problem(&mut self, problem: Problem) {
            self.enabled = true;
            self.signed_in = Some(true);
            self.problem = Some(problem);
            self.last_finished = Some(Instant::now());
            self.not_before = None;
            self.wanted = false;
        }
    }

    use super::super::super::chip::{Allowance, FIVE_HOURS, Named};
    use std::sync::{Mutex, atomic::AtomicUsize};

    const WAIT: Duration = Duration::from_secs(5);
    const EPOCH: i64 = 1_800_000_000;

    fn reading(used: f64) -> Reading {
        Reading {
            observed_at: EPOCH,
            windows: vec![Named {
                name: "5-hour session".into(),
                length: FIVE_HOURS,
                extra: false,
                window: Allowance {
                    used: Some(used),
                    resets_at: Some(EPOCH + 60),
                    expired: false,
                },
            }],
            ..Reading::default()
        }
    }

    fn outcome(owner: Option<&str>, result: Result<Option<Reading>, Problem>) -> Outcome {
        Outcome {
            owner: owner.map(Owner::fixture),
            result,
        }
    }

    fn install(feed: &mut Feed, reply: Outcome, now: Instant) {
        let (sender, result) = mpsc::sync_channel(1);
        sender.send(reply).unwrap();
        feed.pending = Some(Pending {
            result,
            cancelled: Arc::new(AtomicBool::new(false)),
        });
        feed.poll(now);
    }

    fn value(feed: &Feed, epoch: i64) -> Reading {
        let Some(Source::Read(reading)) = feed.source(epoch) else {
            panic!("expected the retained reading")
        };
        reading
    }

    #[test]
    fn cached_windows_expire_at_reset_without_renewing_the_observation() {
        let mut feed = Feed::new(Agent::Codex);
        feed.enabled = true;
        let now = Instant::now();
        install(&mut feed, outcome(Some("a"), Ok(Some(reading(42.0)))), now);
        for problem in [None, Some(Problem::Unreachable)] {
            if let Some(problem) = problem {
                install(&mut feed, outcome(Some("a"), Err(problem)), now);
            }
            for (epoch, expired) in [(EPOCH + 59, false), (EPOCH + 60, true), (EPOCH + 61, true)] {
                let read = value(&feed, epoch);
                assert_eq!(read.observed_at, EPOCH);
                assert_eq!(read.windows[0].window.used, Some(42.0));
                assert_eq!(read.windows[0].window.expired, expired);
                assert_eq!(read.last_failure.is_some(), problem.is_some());
            }
        }
        assert!(!feed.reading.as_ref().unwrap().windows[0].window.expired);
    }

    #[test]
    fn a_failed_read_retains_only_the_same_known_owner() {
        let now = Instant::now();
        for owner in [Some("a"), Some("b"), None] {
            let mut feed = Feed::new(Agent::Codex);
            feed.enabled = true;
            install(&mut feed, outcome(Some("a"), Ok(Some(reading(42.0)))), now);
            install(&mut feed, outcome(owner, Err(Problem::Unreachable)), now);
            if owner == Some("a") {
                assert_eq!(value(&feed, EPOCH).windows[0].window.used, Some(42.0));
            } else {
                assert_eq!(
                    feed.source(EPOCH),
                    Some(Source::Failed(
                        Problem::Unreachable.text(Agent::Codex).into()
                    ))
                );
            }
        }
    }

    #[test]
    fn retry_after_is_not_shortened_or_overflowed_by_fast_open_refresh() {
        let mut feed = Feed::new(Agent::Codex);
        feed.enabled = true;
        let now = Instant::now();
        for seconds in [7200, u64::MAX] {
            install(
                &mut feed,
                outcome(Some("a"), Err(Problem::Busy(seconds))),
                now,
            );
            feed.wanted = true;
            assert_eq!(
                feed.due(now + Duration::from_secs(90)),
                Some(Duration::from_secs(seconds - 90))
            );
            if seconds == 7200 {
                assert_eq!(
                    feed.due(now + Duration::from_secs(seconds)),
                    Some(Duration::ZERO)
                );
            }
        }
    }

    #[test]
    fn provider_holds_schedule_safe_native_wakes_without_admitting_an_early_read() {
        for seconds in [u64::MAX, 7200] {
            let mut feed = Feed::new(Agent::Codex);
            feed.enabled = true;
            let now = Instant::now();
            install(
                &mut feed,
                outcome(Some("a"), Err(Problem::Busy(seconds))),
                now,
            );
            feed.wanted = true;
            let ctx = egui::Context::default();
            for _ in 0..4 {
                let mut output = ctx.run_ui(Default::default(), |_| {});
                output.textures_delta.clear();
            }
            let (sender, received) = mpsc::channel();
            ctx.set_request_repaint_callback(move |request| {
                // eframe 0.36.1 native glow and wgpu callbacks add this duration unchecked.
                let deadline = Instant::now() + request.delay;
                sender.send((request.delay, deadline)).unwrap();
            });
            let later = now + Duration::from_secs(90);
            feed.tick(&ctx, later);
            let (delay, deadline) = received
                .recv_timeout(WAIT)
                .expect("the provider hold must schedule a native wake");
            assert!(delay > Duration::ZERO && delay <= CADENCE);
            assert!(deadline > Instant::now());
            assert_eq!(
                feed.due(later),
                Some(Duration::from_secs(seconds - 90)),
                "a bounded wake must not shorten the provider admission hold"
            );
        }
    }

    #[test]
    fn revoked_physical_read_drains_before_reenable_can_start_another() {
        let mut feed = Feed::new(Agent::Codex);
        let ctx = egui::Context::default();
        for _ in 0..4 {
            let mut output = ctx.run_ui(Default::default(), |_| {});
            output.textures_delta.clear();
        }
        let (wake, wakes) = mpsc::channel();
        ctx.set_request_repaint_callback(move |_| {
            let _ = wake.send(());
        });
        let (started, starts) = mpsc::channel();
        let (release, released) = mpsc::sync_channel(1);
        let released = Mutex::new(released);
        let count = Arc::new(AtomicUsize::new(0));
        let active = Arc::new(AtomicUsize::new(0));
        let calls = Arc::clone(&count);
        let running = Arc::clone(&active);
        feed.stub_outcome(move |cancelled| {
            let call = calls.fetch_add(1, Ordering::SeqCst) + 1;
            assert_eq!(
                running.fetch_add(1, Ordering::SeqCst),
                0,
                "physical reads overlap"
            );
            started.send(call).unwrap();
            if call == 1 {
                released.lock().unwrap().recv_timeout(WAIT).unwrap();
                assert!(cancelled.load(Ordering::Relaxed));
            }
            running.fetch_sub(1, Ordering::SeqCst);
            outcome(
                Some("a"),
                Ok(Some(reading(if call == 1 { 99.0 } else { 42.0 }))),
            )
        });
        let now = Instant::now();
        feed.tick(&ctx, now);
        assert_eq!(starts.recv_timeout(WAIT).unwrap(), 1);
        let admission = Arc::clone(&feed.pending.as_ref().unwrap().cancelled);
        feed.reading = Some(reading(7.0));
        feed.problem = Some(Problem::SignIn);
        feed.disable();
        assert_eq!(feed.source(EPOCH), None);
        assert!(feed.reading.is_none());
        assert!(feed.problem.is_none());
        feed.enabled = true;
        for _ in 0..4 {
            feed.tick(&ctx, now);
        }
        assert!(Arc::ptr_eq(
            &admission,
            &feed.pending.as_ref().unwrap().cancelled
        ));
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert_eq!(active.load(Ordering::SeqCst), 1);
        release.send(()).unwrap();
        wakes
            .recv_timeout(WAIT)
            .expect("revoked completion must wake the UI");
        feed.poll(now);
        assert!(feed.pending.is_none());
        assert!(
            feed.reading.is_none(),
            "revoked figure must not be published"
        );
        assert_eq!(feed.due(now), Some(Duration::ZERO));
        for _ in 0..4 {
            let mut output = ctx.run_ui(Default::default(), |_| {});
            output.textures_delta.clear();
        }
        while wakes.try_recv().is_ok() {}
        feed.tick(&ctx, now);
        assert_eq!(starts.recv_timeout(WAIT).unwrap(), 2);
        wakes.recv_timeout(WAIT).unwrap();
        feed.poll(now);
        assert_eq!(value(&feed, EPOCH).windows[0].window.used, Some(42.0));
        assert_eq!(count.load(Ordering::SeqCst), 2);
        assert_eq!(active.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn physical_reads_follow_completion_and_open_view_boundaries() {
        let ctx = egui::Context::default();
        let mut feeds = Feeds::default();
        let (started, starts) = mpsc::channel();
        let (release, released) = mpsc::sync_channel(1);
        let released = Mutex::new(released);
        let calls = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&calls);
        feeds.codex.stub_outcome(move |_| {
            let call = count.fetch_add(1, Ordering::SeqCst) + 1;
            started.send(call).unwrap();
            if call == 1 {
                released.lock().unwrap().recv_timeout(WAIT).unwrap();
            }
            outcome(Some("cadence"), Ok(Some(reading(42.0))))
        });
        let start = Instant::now();
        feeds.begin_pass(&ctx, start);
        assert_eq!(starts.recv_timeout(WAIT).unwrap(), 1);
        let finished = start + Duration::from_secs(600);
        feeds.begin_pass(&ctx, finished);
        assert_eq!(calls.load(Ordering::SeqCst), 1, "first worker still runs");
        release.send(()).unwrap();
        feeds.codex.complete_worker_at_for_test(finished);
        feeds.begin_pass(&ctx, finished + Duration::from_secs(299));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            feeds.codex.due(finished + Duration::from_secs(299)),
            Some(Duration::from_secs(1)),
            "no second physical worker was admitted before completion + 300s"
        );
        let second = finished + Duration::from_secs(300);
        feeds.begin_pass(&ctx, second);
        assert_eq!(starts.recv_timeout(WAIT).unwrap(), 2);
        feeds.codex.complete_worker_at_for_test(second);
        feeds.opened();
        feeds.begin_pass(&ctx, second + Duration::from_secs(59));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(
            feeds.codex.due(second + Duration::from_secs(59)),
            Some(Duration::from_secs(241)),
            "opening a view must not admit a worker before one minute"
        );
        feeds.begin_pass(&ctx, second + Duration::from_secs(60));
        assert_eq!(starts.recv_timeout(WAIT).unwrap(), 3);
        feeds
            .codex
            .complete_worker_at_for_test(second + Duration::from_secs(60));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        assert_eq!(
            value(&feeds.codex, EPOCH).windows[0].window.used,
            Some(42.0)
        );
    }
}
