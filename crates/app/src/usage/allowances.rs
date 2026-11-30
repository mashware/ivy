use eframe::egui;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod native;
#[cfg(all(test, windows))]
mod native {
    mod tests {
        crate::windows_unix_omission!(
            failed_reads_carry_the_account_actually_seen_before_the_failure,
            "unix-only: requires Linux x86_64 private-stdio Codex client fixtures"
        );
        crate::windows_unix_omission!(
            internal_failures_and_version_eof_name_the_operation_that_stopped,
            "unix-only: requires Linux x86_64 private-stdio Codex client fixtures"
        );
        crate::windows_unix_omission!(
            scripted_reply_is_independent_of_shared_cleanup_capacity,
            "unix-only: requires Linux x86_64 private-stdio Codex client fixtures"
        );
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod wire;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
use wire::bind_observation;

/// The longest window a reading may name: a year and a day, in seconds.
const MAX_WINDOW: i64 = 366 * 24 * 60 * 60;

pub(super) const SUPPORTED_PLATFORM: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));

#[derive(Clone, Debug, Eq, PartialEq)]
struct Account {
    session: String,
    user: String,
    workspace: String,
    label: String,
}

impl Account {
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn matches(&self, other: &Self) -> bool {
        self.session == other.session
            && self.user == other.user
            && self.workspace == other.workspace
    }
}

#[derive(Debug)]
struct Observation {
    account: Account,
    observed_at: i64,
    buckets: Vec<Bucket>,
    main_bucket: Option<String>,
}

#[derive(Debug)]
struct Bucket {
    id: String,
    label: String,
    primary: Option<AllowanceWindow>,
    secondary: Option<AllowanceWindow>,
}

#[derive(Debug)]
struct AllowanceWindow {
    used: Option<f64>,
    minutes: Option<i64>,
    resets_at: Option<i64>,
}

#[derive(Debug)]
enum Failure {
    Unsupported,
    #[cfg(any(test, all(target_os = "linux", target_arch = "x86_64")))]
    Unavailable,
    Internal(&'static str),
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    SameAccount(Account),
    /// The client answered, but without the evidence a verified reading needs; the text names
    /// what was missing or what the client refused (D134).
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    Refused(&'static str),
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    Identity(&'static str),
    /// The client's server closed its output before answering.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    Exited,
    /// The client answered a request with a JSON-RPC error this read does not name otherwise.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    Rpc {
        method: &'static str,
        code: i64,
    },
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    WithAccount {
        account: Option<Account>,
        failure: Box<Failure>,
    },
}

impl Failure {
    fn drops_reading(&self, observation: Option<&Observation>) -> bool {
        match self {
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::Identity(_) => true,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::SameAccount(account) => {
                !observation.is_some_and(|observation| account.matches(&observation.account))
            }
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            Self::WithAccount { account, failure } => {
                account.as_ref().is_none_or(|account| {
                    !observation.is_some_and(|observation| account.matches(&observation.account))
                }) || matches!(failure.as_ref(), Self::Identity(_))
            }
            _ => {
                let _ = observation;
                true
            }
        }
    }
}

type Reply = Result<Observation, Failure>;

/// What a failed read tells a person, in AI usage and under the chip alike.
fn failure_text(failure: &Failure) -> String {
    match failure {
        Failure::Unsupported => "No Codex client that can do verified reads.".into(),
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        Failure::Refused(reason) | Failure::Identity(reason) => (*reason).into(),
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        Failure::Exited => "Codex's app-server closed before answering.".into(),
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        Failure::Rpc { method, code } => format!("Codex answered {method} with error {code}."),
        #[cfg(any(test, all(target_os = "linux", target_arch = "x86_64")))]
        Failure::Unavailable => "Ivy could not complete the allowance read.".into(),
        Failure::Internal(reason) => (*reason).into(),
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        Failure::SameAccount(_) => "Codex returned invalid allowance data.".into(),
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        Failure::WithAccount { failure, .. } => failure_text(failure),
    }
}

struct Pending {
    result: mpsc::Receiver<Reply>,
    cancelled: Arc<AtomicBool>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// While the chip shows Codex, it is read again this long after the last read finished (D134):
/// each read starts the official client, so the cadence is the cost a person pays for a live chip.
const CADENCE: Duration = Duration::from_secs(5 * 60);

/// When the next background read is due.
#[derive(Debug, PartialEq)]
enum Next {
    Now,
    After(Duration),
    Never,
}

/// Never while a read is in flight, so two clients are never asked at once; at once when nothing
/// has been read since enabling, so the chip does not wait five minutes for its first figure.
fn next_read(
    enabled: bool,
    shown: bool,
    pending: bool,
    last_finished: Option<Instant>,
    now: Instant,
) -> Next {
    if !enabled || !shown || pending {
        return Next::Never;
    }
    match last_finished.map(|finished| finished + CADENCE) {
        Some(due) if due > now => Next::After(due - now),
        _ => Next::Now,
    }
}

#[derive(Default)]
pub(super) struct AllowanceView {
    enabled: bool,
    requested: Option<bool>,
    pending: Option<Pending>,
    last_finished: Option<Instant>,
    observation: Option<Observation>,
    failure: Option<Failure>,
    painted_fixture_windows: Option<usize>,
    #[cfg(test)]
    stub_reads: bool,
}

impl AllowanceView {
    pub(super) fn prepare_measurement(&mut self) {
        let now = chrono::Utc::now().timestamp();
        self.painted_fixture_windows = Some(0);
        self.observation = Some(Observation {
            account: Account {
                session: "fixture-session".into(),
                user: "fixture-user".into(),
                workspace: "fixture-workspace".into(),
                label: "fixture@example.invalid · Example workspace".into(),
            },
            main_bucket: Some("codex".into()),
            observed_at: now,
            buckets: vec![Bucket {
                id: "codex".into(),
                label: "codex".into(),
                primary: Some(AllowanceWindow {
                    used: Some(20.0),
                    minutes: Some(300),
                    resets_at: Some(now + 3600),
                }),
                secondary: Some(AllowanceWindow {
                    used: Some(67.0),
                    minutes: Some(10080),
                    resets_at: Some(now + 7200),
                }),
            }],
        });
    }

    pub(super) fn chip_source(&self, now: i64) -> super::chip::Source {
        use super::chip::Source;
        if !SUPPORTED_PLATFORM {
            return Source::Unsupported;
        }
        if !self.enabled {
            return Source::Off;
        }
        let Some(observation) = &self.observation else {
            // A failed read says so: «waiting» over a failure hid why no figure ever came.
            return match (&self.pending, &self.failure) {
                (_, Some(failure)) => Source::Failed(failure_text(failure)),
                (Some(_), None) => Source::Waiting("Codex reads on · reading now…".into()),
                (None, None) => Source::Waiting(self.next_read_hint()),
            };
        };
        Source::Read(reading_of(observation, self.failure.as_ref(), now))
    }

    fn next_read_hint(&self) -> String {
        match self.last_finished {
            Some(finished) => {
                let left = (finished + CADENCE).saturating_duration_since(Instant::now());
                format!(
                    "Codex reads on · next read in {} min",
                    left.as_secs().div_ceil(60)
                )
            }
            None => "Codex reads on · first read starting".into(),
        }
    }

    /// Reads enabled and the last one failed, with no reading before it.
    #[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
    pub(super) fn fail_for_test(&mut self) {
        self.enabled = true;
        self.failure = Some(Failure::Unsupported);
        self.last_finished = Some(Instant::now());
    }

    /// Reads enabled and a reading just taken whose only window is a week: the owner's plan.
    #[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
    pub(super) fn weekly_for_test(&mut self, used: f64) {
        let now = chrono::Utc::now().timestamp();
        self.enabled = true;
        self.last_finished = Some(Instant::now());
        self.observation = Some(Observation {
            account: Account {
                session: "s".into(),
                user: "u".into(),
                workspace: "w".into(),
                label: "label".into(),
            },
            main_bucket: Some("codex".into()),
            observed_at: now,
            buckets: vec![Bucket {
                id: "codex".into(),
                label: "codex".into(),
                primary: Some(AllowanceWindow {
                    used: Some(used),
                    minutes: Some(10_080),
                    resets_at: Some(now + 5 * 86_400),
                }),
                secondary: None,
            }],
        });
    }

    pub(super) fn measured_windows(&self) -> usize {
        self.painted_fixture_windows.unwrap_or_default()
    }

    /// Revokes the reads: closing AI usage no longer does, since the chip reads with it closed
    /// (D134, amending D129).
    pub(super) fn set_enabled(&mut self, enabled: bool) {
        if enabled {
            self.enabled = true;
        } else if self.enabled {
            self.disable();
        }
    }
    pub(super) fn take_request(&mut self) -> Option<bool> {
        self.requested.take()
    }
    #[cfg(test)]
    pub(super) fn stub_for_test(&mut self) {
        self.stub_reads = true;
    }

    pub(super) fn disable(&mut self) {
        self.enabled = false;
        self.observation = None;
        self.failure = None;
        self.last_finished = None;
        if let Some(pending) = &self.pending {
            pending.cancelled.store(true, Ordering::Relaxed);
        }
    }

    /// Starts the background read when it is due, or wakes the window when it will be: a window
    /// at rest paints nothing, so a deadline nobody arms is never reached.
    pub(super) fn tick(&mut self, ctx: &egui::Context, now: Instant, shown: bool) {
        if !SUPPORTED_PLATFORM {
            return;
        }
        let pending = self.pending.is_some();
        match next_read(self.enabled, shown, pending, self.last_finished, now) {
            Next::Now => self.refresh(ctx),
            Next::After(wait) => ctx.request_repaint_after(wait),
            Next::Never => {}
        }
    }

    fn refresh(&mut self, context: &egui::Context) {
        if !self.enabled || !SUPPORTED_PLATFORM || self.pending.is_some() {
            return;
        }
        let (sender, result) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        #[cfg(test)]
        if self.stub_reads {
            // A test that drives the schedule must not start the installed Codex client.
            drop(sender);
            self.pending = Some(Pending { result, cancelled });
            return;
        }
        let cancel = cancelled.clone();
        let ctx = context.clone();
        if std::thread::Builder::new()
            .name("codex-allowances".into())
            .spawn(move || {
                #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
                let reply = native::read(cancel);
                #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
                let reply = {
                    let _ = cancel;
                    Err(Failure::Unsupported)
                };
                let _ = sender.send(reply);
                ctx.request_repaint();
            })
            .is_ok()
        {
            self.pending = Some(Pending { result, cancelled });
        } else {
            self.install(Err(Failure::Internal(
                "Ivy could not start its allowance reader.",
            )));
            // A thread that cannot start counts as a finished read, or the cadence would retry it
            // on every frame.
            self.last_finished = Some(Instant::now());
        }
    }

    pub(super) fn polling(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn poll(&mut self, now: Instant) {
        let Some(pending) = &self.pending else { return };
        let reply = match pending.result.try_recv() {
            Ok(reply) => reply,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(Failure::Internal(
                "Ivy's allowance reader stopped before publishing a result.",
            )),
        };
        let current = !pending.cancelled.load(Ordering::Relaxed) && self.enabled;
        if current {
            self.install(reply);
        }
        // A revoked read does not count, so enabling again reads at once.
        self.last_finished = current.then_some(now);
        self.pending = None;
    }

    fn install(&mut self, reply: Reply) {
        self.failure = match reply {
            Ok(observation) => {
                self.observation = Some(observation);
                None
            }
            Err(failure) => {
                let other_account = failure.drops_reading(self.observation.as_ref());
                if other_account {
                    self.observation = None;
                }
                Some(failure)
            }
        };
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui) {
        ui.strong("Codex · Official allowances");
        if let Some(maximum) = &mut self.painted_fixture_windows {
            if let Some(observation) = &self.observation {
                *maximum = (*maximum).max(observation.show(ui));
            }
            return;
        }
        if !SUPPORTED_PLATFORM {
            ui.label("Official allowance reads are unsupported on this platform.");
            return;
        }
        if self.enabled {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        self.pending.is_none(),
                        egui::Button::new("Refresh allowances"),
                    )
                    .clicked()
                {
                    self.refresh(ui.ctx());
                }
                if ui.button("Disable allowance reads").clicked() {
                    self.requested = Some(false);
                }
            });
        } else {
            ui.label("Allow Ivy to ask the installed Codex client for the account’s allowance.");
            if ui.button("Enable allowance reads").clicked() {
                self.requested = Some(true);
            }
        }
        if !self.enabled {
            return;
        }
        if self.pending.is_some() {
            // A background read every five minutes must not hide the reading it will replace.
            ui.small("Checking Codex account and allowances…");
            if self.observation.is_none() && self.failure.is_none() {
                return;
            }
        }
        if let Some(failure) = &self.failure {
            ui.label(match failure {
                Failure::Unsupported => failure_text(failure),
                _ if self.observation.is_some() => {
                    "Stale · Could not refresh the last successful reading.".to_owned()
                }
                _ => failure_text(failure),
            });
        }
        if let Some(observation) = &self.observation {
            observation.show(ui);
        }
    }
}

fn reading_of(
    observation: &Observation,
    failure: Option<&Failure>,
    now: i64,
) -> super::chip::Reading {
    use super::chip::{Allowance, Named, Reading};
    let main = observation
        .main_bucket
        .as_deref()
        .and_then(|id| {
            observation
                .buckets
                .iter()
                .position(|bucket| bucket.id == id)
        })
        .or_else(|| (observation.buckets.len() == 1).then_some(0));
    let ordered = main
        .and_then(|index| observation.buckets.get(index))
        .into_iter()
        .map(|bucket| (bucket, false))
        .chain(
            observation
                .buckets
                .iter()
                .enumerate()
                .filter(move |(index, _)| Some(*index) != main)
                .map(|(_, bucket)| (bucket, true)),
        );
    let windows = ordered.flat_map(|(bucket, extra)| {
        [&bucket.primary, &bucket.secondary]
            .into_iter()
            .flatten()
            .map(move |window| {
                let name = match window.minutes {
                    Some(300) => "5-hour session".to_owned(),
                    Some(10_080) => "Weekly".to_owned(),
                    Some(minutes) => format!("{minutes}-minute window"),
                    None => "Window".to_owned(),
                };
                Named {
                    name: if extra {
                        format!("{} · {name}", bucket.label)
                    } else {
                        name
                    },
                    // Server data: an absurd length is no length, never an overflow.
                    length: window
                        .minutes
                        .and_then(|minutes| minutes.checked_mul(60))
                        .filter(|seconds| *seconds <= MAX_WINDOW)
                        .unwrap_or_default(),
                    extra,
                    window: Allowance {
                        used: window.used,
                        resets_at: window.resets_at,
                        expired: window.resets_at.is_some_and(|reset| reset <= now),
                    },
                }
            })
    });
    Reading {
        observed_at: observation.observed_at,
        windows: windows.collect(),
        last_failure: failure.map(|failure| format!("Last read failed: {}", failure_text(failure))),
        ..Reading::default()
    }
}

impl Observation {
    fn show(&self, ui: &mut egui::Ui) -> usize {
        let now = chrono::Utc::now().timestamp();
        let mut painted = 0;
        ui.label(&self.account.label);
        if let Some(observed) = chrono::DateTime::from_timestamp(self.observed_at, 0) {
            ui.small(format!(
                "Last successful reading: {}",
                observed
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M:%S %Z")
            ));
        }
        if self.buckets.is_empty() {
            ui.label("No allowance buckets reported.");
        }
        for bucket in &self.buckets {
            ui.strong(&bucket.label);
            if bucket.primary.is_none() && bucket.secondary.is_none() {
                ui.label("No windows reported.");
            }
            for (label, window) in [
                ("Primary", &bucket.primary),
                ("Secondary", &bucket.secondary),
            ] {
                if let Some(window) = window {
                    window.show(ui, label, now);
                    painted += 1;
                }
            }
        }
        painted
    }
}

impl AllowanceWindow {
    fn show(&self, ui: &mut egui::Ui, label: &str, now: i64) {
        let used = self
            .used
            .map_or_else(|| "usage unreported".into(), |used| format!("{used}% used"));
        let duration = self.minutes.map_or_else(
            || "duration unreported".into(),
            |minutes| format!("{minutes} min"),
        );
        let reset = match self
            .resets_at
            .and_then(|reset| chrono::DateTime::from_timestamp(reset, 0))
        {
            Some(reset) if reset.timestamp() <= now => "expired".into(),
            Some(reset) => {
                ui.ctx()
                    .request_repaint_after(Duration::from_secs(reset.timestamp().abs_diff(now)));
                format!(
                    "resets {}",
                    reset
                        .with_timezone(&chrono::Local)
                        .format("%Y-%m-%d %H:%M:%S %Z")
                )
            }
            None => "reset unreported".into(),
        };
        ui.label(format!("{label} · {used} · {duration} · {reset}"));
    }
}

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod tests {
    use super::*;

    fn account(user: &str) -> Account {
        Account {
            session: user.to_owned(),
            user: user.to_owned(),
            workspace: "shared".into(),
            label: "Same workspace".into(),
        }
    }

    fn observation(user: &str) -> Observation {
        Observation {
            account: account(user),
            main_bucket: Some("codex".into()),
            observed_at: 42,
            buckets: Vec::new(),
        }
    }

    #[test]
    fn same_account_failure_retains_the_original_timestamp() {
        let mut view = AllowanceView::default();
        view.install(Ok(observation("a")));
        view.install(Err(Failure::SameAccount(account("a"))));
        assert_eq!(view.observation.as_ref().unwrap().observed_at, 42);
        assert!(view.failure.is_some());
        view.install(Err(Failure::SameAccount(account("b"))));
        assert!(view.observation.is_none());
    }

    #[test]
    fn disabling_rejects_a_reply_queued_before_enabling_again() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let mut view = AllowanceView {
            enabled: true,
            pending: Some(Pending {
                result: receiver,
                cancelled: cancelled.clone(),
            }),
            ..AllowanceView::default()
        };
        sender.send(Ok(observation("a"))).unwrap();
        view.disable();
        assert!(cancelled.load(Ordering::Relaxed));
        view.enabled = true;
        view.poll(Instant::now());
        assert!(view.observation.is_none());
        assert!(!view.polling());
        assert_eq!(
            view.last_finished, None,
            "a revoked read is not a finished one"
        );
    }

    /// Takes `reply` the way a finished read is taken: through `poll`.
    fn finish_with(view: &mut AllowanceView, reply: Reply) {
        let (sender, result) = mpsc::sync_channel(1);
        sender.send(reply).unwrap();
        view.pending = Some(Pending {
            result,
            cancelled: Arc::new(AtomicBool::new(false)),
        });
        view.poll(Instant::now());
    }

    #[test]
    fn failures_are_visible_and_another_account_drops_the_figure() {
        let mut view = AllowanceView {
            enabled: true,
            ..AllowanceView::default()
        };
        finish_with(&mut view, Ok(observation("a")));
        for transient in [
            Failure::Unavailable,
            Failure::Exited,
            Failure::Rpc {
                method: "account/rateLimits/read",
                code: -32603,
            },
            Failure::Refused("Codex rejected excludeResetCreditDetails."),
        ] {
            finish_with(
                &mut view,
                Err(Failure::WithAccount {
                    account: Some(account("a")),
                    failure: Box::new(transient),
                }),
            );
            let super::super::chip::Source::Read(reading) = view.chip_source(100) else {
                panic!("the last reading is kept");
            };
            assert!(
                reading
                    .last_failure
                    .is_some_and(|note| note.starts_with("Last read failed"))
            );
        }
        finish_with(
            &mut view,
            Err(Failure::Identity("Codex answered for another workspace.")),
        );
        assert!(view.observation.is_none());
        assert_eq!(
            view.chip_source(100),
            super::super::chip::Source::Failed("Codex answered for another workspace.".into())
        );
        finish_with(&mut view, Ok(observation("a")));
        finish_with(&mut view, Err(Failure::SameAccount(account("b"))));
        assert!(
            view.observation.is_none(),
            "another account's reading is not kept"
        );
    }

    #[test]
    fn a_worker_failure_without_account_evidence_drops_the_old_figure() {
        let mut view = AllowanceView {
            enabled: true,
            ..Default::default()
        };
        view.install(Ok(observation("a")));
        finish_with(
            &mut view,
            Err(Failure::Internal(
                "Ivy's allowance reader stopped before publishing a result.",
            )),
        );
        assert_eq!(
            view.chip_source(100),
            super::super::chip::Source::Failed(
                "Ivy's allowance reader stopped before publishing a result.".into(),
            )
        );
    }

    #[test]
    fn starting_a_refresh_keeps_the_previous_failure_until_a_reply_replaces_it() {
        use super::super::chip::Source;
        let mut view = AllowanceView {
            enabled: true,
            stub_reads: true,
            failure: Some(Failure::Internal(
                "Ivy could not start its allowance reader.",
            )),
            ..Default::default()
        };
        let source = view.chip_source(100);
        view.refresh(&egui::Context::default());
        assert!(view.polling());
        assert_eq!(view.chip_source(100), source);
        let mut output = egui::Context::default().run_ui(Default::default(), |ui| view.show(ui));
        output.textures_delta.clear();
        assert!(output.shapes.iter().any(|shape| matches!(&shape.shape,
            egui::Shape::Text(text) if text.galley.text() == "Ivy could not start its allowance reader.")));
        finish_with(&mut view, Ok(observation("a")));
        assert!(
            matches!(view.chip_source(100), Source::Read(reading) if reading.last_failure.is_none())
        );
    }

    /// A read in flight — every five minutes in the background — keeps the reading on screen in
    /// AI usage, with a small note, instead of replacing it with «Checking…».
    #[test]
    fn a_background_read_keeps_the_reading_in_view() {
        let (_sender, result) = mpsc::sync_channel(1);
        let mut view = AllowanceView {
            enabled: true,
            ..AllowanceView::default()
        };
        view.install(Ok(observation("a")));
        view.pending = Some(Pending {
            result,
            cancelled: Arc::new(AtomicBool::new(false)),
        });
        let mut output = egui::Context::default().run_ui(Default::default(), |ui| view.show(ui));
        output.textures_delta.clear();
        let labels: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        assert!(
            labels.iter().any(|text| text == "Same workspace"),
            "{labels:?}"
        );
        assert!(
            labels
                .iter()
                .any(|text| text == "Checking Codex account and allowances…")
        );
    }

    #[test]
    fn paint_identifies_stale_and_expired_results_separately() {
        let mut view = AllowanceView {
            enabled: true,
            ..AllowanceView::default()
        };
        let mut snapshot = observation("a");
        snapshot.buckets.push(Bucket {
            id: "fixture".into(),
            label: "Fixture quota".into(),
            primary: Some(AllowanceWindow {
                used: Some(0.0),
                minutes: Some(300),
                resets_at: Some(1),
            }),
            secondary: None,
        });
        view.install(Ok(snapshot));
        view.install(Err(Failure::SameAccount(account("a"))));
        let mut output = egui::Context::default().run_ui(Default::default(), |ui| view.show(ui));
        output.textures_delta.clear();
        let labels: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.text()),
                _ => None,
            })
            .collect();
        assert!(labels.contains(&"Same workspace"));
        assert!(labels.contains(&"Stale · Could not refresh the last successful reading."));
        assert!(labels.contains(&"Primary · 0% used · 300 min · expired"));
    }
}

#[cfg(all(test, windows))]
mod tests {
    crate::windows_unix_omission!(
        starting_a_refresh_keeps_the_previous_failure_until_a_reply_replaces_it,
        "unix-only: Codex allowance reads are supported on Linux x86_64 only"
    );
    crate::windows_unix_omission!(
        a_worker_failure_without_account_evidence_drops_the_old_figure,
        "unix-only: Codex allowance reads are supported on Linux x86_64 only"
    );
}

/// What the chip is handed, on every platform: where reads exist, the windows found by length;
/// where they do not, «unsupported», which is what the popover turns into its sentence.
#[cfg(test)]
mod chip_tests {
    use super::super::chip::{Allowance, Source};
    use super::*;

    fn window(used: f64, minutes: i64, resets_at: i64) -> Option<AllowanceWindow> {
        Some(AllowanceWindow {
            used: Some(used),
            minutes: Some(minutes),
            resets_at: Some(resets_at),
        })
    }

    /// AC6: the next read is five minutes after the last one finished — not after it started —
    /// never while one is in flight, and only while enabled and on the chip.
    #[test]
    fn codex_is_read_five_minutes_after_the_last_read_finished_and_never_twice_at_once() {
        let start = Instant::now();
        let finished = Some(start);
        let at = |seconds| start + Duration::from_secs(seconds);
        assert_eq!(next_read(true, true, false, None, start), Next::Now);
        assert_eq!(
            next_read(true, true, false, finished, at(299)),
            Next::After(Duration::from_secs(1))
        );
        assert_eq!(next_read(true, true, false, finished, at(300)), Next::Now);
        assert_eq!(next_read(true, true, true, finished, at(900)), Next::Never);
        assert_eq!(next_read(true, true, true, None, start), Next::Never);
        assert_eq!(
            next_read(false, true, false, finished, at(900)),
            Next::Never
        );
        assert_eq!(
            next_read(true, false, false, finished, at(900)),
            Next::Never
        );
    }

    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn a_scheduled_read_wakes_the_context_at_its_deadline() {
        let start = Instant::now();
        let mut view = AllowanceView {
            enabled: true,
            stub_reads: true,
            last_finished: Some(start),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        for _ in 0..4 {
            let mut output = ctx.run_ui(Default::default(), |_| {});
            output.textures_delta.clear();
        }
        let mut output = ctx.run_ui(Default::default(), |ui| {
            view.tick(ui.ctx(), start + Duration::from_secs(299), true);
        });
        output.textures_delta.clear();
        let wait = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        assert!(
            wait > Duration::ZERO && wait <= Duration::from_secs(1),
            "{wait:?}"
        );
        assert!(!view.polling());
    }

    crate::windows_unix_omission!(
        a_scheduled_read_wakes_the_context_at_its_deadline,
        "unix-only: Codex allowance reads are supported on Linux x86_64 only"
    );

    /// The window's own pass starts the read when it is due, with AI usage closed, and a measured
    /// run never does (D13). Where reads are unsupported nothing starts at all.
    #[test]
    fn the_window_pass_starts_a_due_read_except_in_a_measured_run() {
        let ctx = egui::Context::default();
        for measuring in [false, true] {
            let mut window = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]]);
            window.usage.measuring = measuring;
            window.usage.allowances.enabled = true;
            window.usage.allowances.stub_reads = true;
            let mut output = ctx.run_ui(Default::default(), |ui| {
                crate::usage::begin_pass(&mut window, ui)
            });
            output.textures_delta.clear();
            assert!(!window.usage.open);
            assert_eq!(
                window.usage.allowances.polling(),
                SUPPORTED_PLATFORM && !measuring,
                "measuring: {measuring}"
            );
        }
    }

    /// The clock starts when a read ends: the instant `poll` takes the reply.
    #[test]
    fn a_read_counts_as_finished_when_its_reply_is_taken() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let mut view = AllowanceView {
            enabled: true,
            pending: Some(Pending {
                result: receiver,
                cancelled: Arc::new(AtomicBool::new(false)),
            }),
            ..AllowanceView::default()
        };
        let later = Instant::now() + Duration::from_secs(7);
        view.poll(later);
        assert_eq!(view.last_finished, None, "no reply yet");
        sender.send(Err(Failure::Unavailable)).unwrap();
        view.poll(later);
        assert_eq!(view.last_finished, Some(later));
        assert!(!view.polling());
    }

    /// AC6: closing AI usage leaves the reads enabled and what they read in place; disabling them
    /// revokes both at once.
    #[test]
    fn closing_ai_usage_keeps_codex_reads_and_disabling_revokes_them() {
        let ctx = egui::Context::default();
        let mut view = super::super::View::default();
        view.allowances.enabled = true;
        view.allowances.observation = Some(Observation {
            account: Account {
                session: "s".into(),
                user: "u".into(),
                workspace: "w".into(),
                label: "label".into(),
            },
            main_bucket: Some("codex".into()),
            observed_at: 1,
            buckets: Vec::new(),
        });
        view.open = true;
        view.close(&ctx);
        assert!(view.allowances.enabled);
        assert!(view.allowances.observation.is_some());
        view.allowances.disable();
        assert!(!view.allowances.enabled);
        assert!(view.allowances.observation.is_none());
    }

    fn observation(buckets: Vec<Bucket>) -> Option<Observation> {
        Some(Observation {
            account: Account {
                session: "s".into(),
                user: "u".into(),
                workspace: "w".into(),
                label: "label".into(),
            },
            main_bucket: Some("codex".into()),
            observed_at: 90,
            buckets,
        })
    }

    /// Every reported window reaches the summary, named by its length and, with several buckets,
    /// by its bucket; the chip finds its 5-hour window by the 300 minutes.
    #[test]
    fn the_chip_takes_the_three_hundred_minute_window_as_five_hours() {
        let mut view = AllowanceView {
            enabled: true,
            ..AllowanceView::default()
        };
        // Buckets arrive in their ids' alphabetical order: «code_review» before «codex», with a
        // shorter and fuller window that must not stand in for the main allowance.
        view.observation = observation(vec![
            Bucket {
                id: "code_review".into(),
                label: "code_review".into(),
                primary: window(99.0, 300, 450),
                secondary: window(1.0, 60, 500),
            },
            Bucket {
                id: "codex".into(),
                label: "codex".into(),
                primary: window(7.0, 10_080, 50),
                secondary: window(42.0, 300, 400),
            },
        ]);
        let read = view.chip_source(100);
        view.enabled = false;
        let off = view.chip_source(100);
        if !SUPPORTED_PLATFORM {
            assert_eq!(read, Source::Unsupported);
            assert_eq!(off, Source::Unsupported);
            return;
        }
        assert_eq!(off, Source::Off);
        let Source::Read(reading) = read else {
            panic!("a reading was expected: {read:?}");
        };
        let names: Vec<_> = reading
            .windows
            .iter()
            .map(|named| named.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "Weekly",
                "5-hour session",
                "code_review · 5-hour session",
                "code_review · 60-minute window"
            ]
        );
        assert_eq!(
            reading.window(super::super::chip::FIVE_HOURS),
            Some(Allowance {
                used: Some(42.0),
                resets_at: Some(400),
                expired: false,
            })
        );
        assert!(reading.window(super::super::chip::WEEK).unwrap().expired);
        assert_eq!(reading.last_failure, None);
    }

    /// The states before a figure arrives are told apart: a read in flight, a read that failed —
    /// which once read «waiting» and hid why nothing came — and the next scheduled read; and a
    /// failure after a good reading keeps it with a note. Linux x86_64 only: elsewhere every
    /// source is «unsupported» and there is no read to wait for.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    #[test]
    fn a_failed_read_is_said_and_never_shown_as_waiting() {
        let mut view = AllowanceView {
            enabled: true,
            ..AllowanceView::default()
        };
        assert_eq!(
            view.chip_source(100),
            Source::Waiting("Codex reads on · first read starting".into())
        );
        view.stub_reads = true;
        view.refresh(&egui::Context::default());
        assert_eq!(
            view.chip_source(100),
            Source::Waiting("Codex reads on · reading now…".into())
        );
        view.poll(Instant::now());
        assert_eq!(
            view.chip_source(100),
            Source::Failed("Ivy's allowance reader stopped before publishing a result.".into())
        );
        view.failure = None;
        assert_eq!(
            view.chip_source(100),
            Source::Waiting("Codex reads on · next read in 5 min".into())
        );
        view.observation = observation(Vec::new());
        view.failure = Some(Failure::Unavailable);
        let Source::Read(reading) = view.chip_source(100) else {
            panic!("the earlier reading is kept");
        };
        assert_eq!(
            reading.last_failure.as_deref(),
            Some("Last read failed: Ivy could not complete the allowance read.")
        );
    }
}

/// Server lengths are bounded: an absurd one is no length, never an overflow or a window that
/// would stand for the chip.
#[cfg(test)]
mod length_tests {
    use super::*;

    #[test]
    fn an_absurd_window_length_is_no_length() {
        let observation = Observation {
            account: Account {
                session: "s".into(),
                user: "u".into(),
                workspace: "w".into(),
                label: "label".into(),
            },
            main_bucket: Some("codex".into()),
            observed_at: 1,
            buckets: vec![Bucket {
                id: "codex".into(),
                label: "codex".into(),
                primary: Some(AllowanceWindow {
                    used: Some(5.0),
                    minutes: Some(i64::MAX),
                    resets_at: None,
                }),
                secondary: Some(AllowanceWindow {
                    used: Some(5.0),
                    minutes: Some(300),
                    resets_at: None,
                }),
            }],
        };
        let reading = reading_of(&observation, None, 0);
        assert_eq!(reading.windows[0].length, 0);
        assert_eq!(reading.windows[1].length, 5 * 60 * 60);
    }
}
