//! A pane's side of the channel: who is listening, and what reaches the window.
//!
//! **One acceptor thread per pane, one thread per live connection, and not a runtime anywhere.** The
//! whole concurrency of this server is «wait for somebody, read a line, hand it over, answer», which
//! is what an async runtime would be brought in for and then have nothing to do.
//!
//! **Nothing here knows what a panel looks like on screen, and nothing here decides who may
//! publish.** The hold belongs to the window — it is the only party that can see two connections at
//! once — so a request travels there and comes back as an answer. What this module owns is the
//! bytes and the threads.

mod gentle;

use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::endpoint::Stream;
#[cfg(unix)]
use interprocess::TryClone;
#[cfg(unix)]
use interprocess::local_socket::traits::Stream as _;
use panel_contract::{Dropped, Panel, Patch};

use crate::diagnostic_peer::DiagnosticPeer;
use crate::endpoint;
use crate::session::{Peer, SessionHandler};
use crate::wire::{AgentSnapshot, Framing, Incoming, Reply, Request, Side, write_reply};

#[derive(Clone, Default)]
struct Services {
    #[cfg(unix)]
    late: Arc<std::sync::Mutex<Option<LateServices>>>,
    gentle: crate::gentle::lease::Lease,
    reader: Option<ReadDocument>,
    session: Option<SessionHandler>,
    publisher: Option<PublicationServices>,
    #[cfg(unix)]
    plan_reader: Arc<std::sync::Mutex<Option<ReadPlan>>>,
    inspector: Option<PublicationInspector>,
    #[cfg(windows)]
    publication_scope: Arc<std::sync::Mutex<Option<Arc<term_core::ForegroundScope>>>>,
    #[cfg(windows)]
    connection_workers: Option<Arc<std::sync::Mutex<Vec<JoinHandle<()>>>>>,
    #[cfg(windows)]
    releases: Option<crate::windows_services::ReleaseRegistry>,
    #[cfg(windows)]
    document_snapshot: Option<crate::windows_services::DocumentReader>,
    #[cfg(windows)]
    plan_snapshot: Option<crate::windows_services::PlanReader>,
    #[cfg(windows)]
    test_hooks: Option<Arc<TestHooks>>,
}

#[cfg(unix)]
#[derive(Clone)]
struct LateServices {
    session: Option<SessionHandler>,
    publisher: Option<PublicationServices>,
    inspector: Option<PublicationInspector>,
}
#[cfg(unix)]
impl Services {
    fn current(&self) -> Self {
        let mut current = self.clone();
        if let Some(late) = &*self.late.lock().unwrap_or_else(|e| e.into_inner()) {
            current.session = late.session.clone();
            current.publisher = late.publisher.clone();
            current.inspector = late.inspector.clone();
        }
        current
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PublicationOrigin {
    Inside,
    Outside,
    #[default]
    Unknown,
}
pub type PublicationInspector = Arc<dyn Fn(&DiagnosticPeer) -> PublicationOrigin + Send + Sync>;

/// How long a publication waits for the window to take it.
///
/// **Generous on purpose, and it is not a timeout on the work**: applying a document is a handful of
/// microseconds. What this waits for is the window's *next pass*, which is a different thing — a
/// window that is minimised or occluded does not run one at all, exactly as it does not re-read
/// anybody's `panel.json` either. Five seconds is long enough that no ordinary frame misses it and
/// short enough that an agent parked against a minimised window finds out rather than hanging.
const ANSWER_DEADLINE: Duration = Duration::from_secs(5);

/// How long a connection blocks in `read` before it looks at its stop flag.
///
/// **A receive timeout is what lets the thread end without polling.** The socket is blocking, so an
/// idle connection sleeps in the kernel and is woken the instant a byte arrives — an ordinary
/// publication costs no wake-up of its own beyond the one the data causes — and the timeout only
/// bounds how long a thread with nothing to read takes to notice its pane has closed. Two hundred
/// milliseconds is the ceiling the old poll reached at rest, without the five-millisecond eager pass
/// this replaced, which one publication per second used to buy two hundred wake-ups a second for.
const RECV_TIMEOUT: Duration = Duration::from_millis(200);

/// How long the acceptor waits before retrying a transient failure.
///
/// The accept is blocking, so this is only reached after an error; it keeps a run of errors from
/// spinning a core while [`STUMBLES_ALLOWED`] is counted down.
const ACCEPT_RETRY: Duration = Duration::from_millis(50);

/// How many failures in a row an acceptor puts up with before giving its pane's channel up.
///
/// **They are counted in a row and reset by any connection**, because what separates a machine that
/// briefly ran out of descriptors from an endpoint that is gone is exactly whether anything succeeds
/// in between. At the resting pace this is a little over two seconds of trying.
const STUMBLES_ALLOWED: u32 = 10;

/// How many connections one pane serves at a time.
///
/// **A bound on threads, not on trust.** Reaching this endpoint already requires being this user, so
/// this is not a defence: it is what stops a client looping on `connect` — an ordinary bug in an
/// agent — from making unbounded threads inside the window's process. Eight is past anything the
/// design imagines (one agent, occasionally a second taking over) and far below where threads
/// matter.
const MAX_CONNECTIONS: usize = 8;

#[cfg(windows)]
thread_local! {
    static WINDOWS_RELEASES: std::cell::RefCell<Option<crate::windows_services::ReleaseRegistry>> = const { std::cell::RefCell::new(None) };
}
#[cfg(windows)]
#[derive(Default)]
#[allow(dead_code)] // Test-only fault injection is absent from production call sites.
struct TestHooks {
    #[cfg(test)]
    inspector: Option<PublicationInspector>,
    panic_acceptor: AtomicBool,
    panic_worker: AtomicBool,
    fail_worker_spawn: AtomicBool,
    acceptor_entered: AtomicBool,
    worker_entered: AtomicBool,
    acceptor_panicked: AtomicBool,
    worker_panicked: AtomicBool,
    registration_entered: AtomicBool,
    registration_gate: std::sync::Mutex<Option<Arc<std::sync::Barrier>>>,
}

/// A connection, as the window knows it. Opaque, per pane, never reused.
pub type Connection = u64;

/// Reads the last document committed by this pane without asking the window to run a pass.
/// Reads a committed project plan on the connection thread.
pub type ReadPlan = Arc<dyn Fn() -> Reply + Send + Sync>;

pub type ReadDocument = Arc<dyn Fn() -> Result<String, String> + Send + Sync>;

/// Handles an attested publication on its connection thread and returns an admission result.
/// Implementations should use a bounded nonblocking queue and must not wait for a UI pass.
pub type PublishHandler = Arc<dyn Fn(Peer, Connection, String) -> Reply + Send + Sync>;

/// Native discovery runs on the connection thread before an ordinary holder set is queued.
#[derive(Clone)]
pub struct PublicationServices {
    pub publish: PublishHandler,
    pub prepare_holder: Arc<dyn Fn() + Send + Sync>,
}

impl PublicationServices {
    pub fn new(publish: PublishHandler) -> Self {
        Self {
            publish,
            prepare_holder: Arc::new(|| {}),
        }
    }
}

/// Authority that must still be current when an admitted overlay reaches the window.
pub trait OverlayAuthority: std::fmt::Debug + Send + Sync {
    fn current(&self) -> bool;
}

/// What a connection asks of the window.
#[derive(Debug)]
pub struct Delivery {
    pub connection: Connection,
    pub what: What,
    pub origin: PublicationOrigin,
    /// Where the answer goes.
    ///
    /// **Capacity one, so the window never blocks on it**: it answers once per request and returns,
    /// whether or not anybody is still there. A caller that gave up waiting still gets its document
    /// applied, and the reply it read says so honestly — that the window did not answer in time,
    /// never that nothing was published.
    pub answer: SyncSender<Answer>,
    /// Keeps the connection release slot pending through this delivery and any deferred UI work.
    #[cfg(windows)]
    pub release: Option<crate::windows_services::ReleaseToken>,
}

impl Delivery {
    /// Marks the admitted UI work complete after it was applied or discarded.
    #[cfg(windows)]
    pub fn complete(&mut self) {
        drop(self.release.take());
    }
}

/// The things a connection ever says.
#[derive(Debug)]
pub enum What {
    GentleUpdate {
        permit: crate::gentle::lease::Permit,
        panel: Option<Panel>,
    },
    /// Complete independent signal or explicit withdrawal from this connection.
    AgentSignal(Option<AgentSnapshot>),
    /// Publish this, under this source.
    Publish { source: String, panel: Panel },
    /// Ordinary holder publication with the optional native peer witness for hook authorization.
    PublishAttested {
        source: String,
        panel: Panel,
        peer: Arc<Peer>,
    },
    /// An authenticated hook overlay admitted off-frame for apply beside ordinary panel writes.
    Overlay {
        panel: Panel,
        holder: Connection,
        incarnation: u64,
        authority: Arc<dyn OverlayAuthority>,
    },
    /// Publish the parsed plan document for the project of this caller's pane.
    PlanSet {
        document: String,
        plan: panel_contract::plan::Plan,
        dropped: Dropped,
    },
    /// Read the last published plan for the project of this caller's pane.
    PlanGet,
    /// Remove the published plan for the project of this caller's pane.
    PlanRetire,
    /// Compatibility path for callers that still let the pane answer `panel_get` in its pass.
    Get,
    /// Change part of this pane's published document, leaving the rest of it alone.
    ///
    /// **The ops arrive already read**, refused on the connection's own thread for everything a
    /// document is not needed to refuse. What is left for the pane is the one question the document
    /// answers — does this key name a line here — plus what applying the answer costs, which scales
    /// with the document and not with the patch (see `panel_contract::patch`).
    Patch { ops: Patch },
    /// Intentionally retire the session this connection currently holds.
    Retire,
    /// Open a pane beside the caller's own, optionally running a program of the caller's choosing.
    ///
    /// **The pane is the caller's, not a name's**: the connection's own endpoint decided it, which is
    /// why no pane identifier travels beside this. `program` and `args` are the only thing the caller
    /// chooses, and there is no environment — see [`crate::wire`].
    Open {
        side: Side,
        program: Option<String>,
        args: Vec<String>,
    },
    /// Read a pane this connection opened.
    Read { pane: String, scrollback: bool },
    /// Close a pane this connection opened.
    Close { pane: String },
    /// Show an image in the drawer of the caller's own console (D121); the endpoint decided which.
    ImageOpen { path: std::path::PathBuf },
    /// The connection is over. Whatever it held is no longer held.
    ///
    /// **It carries no answer anybody waits for**: the thread that sends it is on its way out, and a
    /// release that could be refused would be a hold nothing releases.
    Closed,
}

/// What the window answers a request with.
#[derive(Debug)]
pub enum Answer {
    /// A publication was applied.
    Taken,
    /// Retirement committed, with the auxiliary consoles detached and preserved.
    Retired { closed: usize, preserved: usize },
    /// A pane was opened; the handle is `None` where the pane has no addressable identity.
    Opened(Option<String>),
    /// What a pane showed.
    Text(String),
    /// Compatibility answer for a [`What::Get`] handled by an older channel owner.
    Document(String),
    /// Refused, with the reason as the caller is to read it.
    Refused(String),
}

/// A pane's listening channel. Ends when it is dropped.
pub struct Channel {
    #[cfg(windows)]
    publication_scope: Arc<std::sync::Mutex<Option<Arc<term_core::ForegroundScope>>>>,
    #[cfg(unix)]
    late: Arc<std::sync::Mutex<Option<LateServices>>>,
    gentle: crate::gentle::lease::Lease,
    #[cfg(unix)]
    plan_reader: Arc<std::sync::Mutex<Option<ReadPlan>>>,
    stop: Arc<AtomicBool>,
    /// How many threads this channel still has alive, acceptor included.
    ///
    /// **The count is production's — the acceptor reads its own handle to cap connections — and the
    /// field is the tests'**, which otherwise could only assert that a thread was asked to end and
    /// never that it did. That is the whole of why it is allowed to look unused from here.
    #[cfg_attr(any(not(test), windows), allow(dead_code))]
    alive: Arc<AtomicUsize>,
    acceptor: Option<JoinHandle<()>>,
    /// Interrupts this pane's listener to wake the acceptor out of `accept`.
    ///
    /// It owns one end of a private descriptor pair rather than the endpoint's pathname: deleting a
    /// pane's directory cannot make the wake unreachable, and a full backlog cannot delay it.
    stopper: Option<endpoint::AcceptorStopper>,
    #[cfg(windows)]
    windows_services: Option<crate::windows_services::WindowsServices>,
}

impl Channel {
    pub fn gentle_lease(&self) -> crate::gentle::lease::Lease {
        self.gentle.clone()
    }

    /// Binds this pane's endpoint and starts listening.
    ///
    /// `wake` is what tells the window there is something to pick up. It is a closure and not the
    /// interface framework's context for the reason this crate exists at all: the framework is going
    /// to be replaced (D3) and nothing about accepting a connection depends on it.
    #[cfg(unix)]
    pub fn open(
        dir: &Path,
        id: &str,
        to_the_window: SyncSender<Delivery>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> io::Result<Self> {
        Self::open_with_services(dir, id, to_the_window, None, None, wake)
    }

    /// Binds a pane whose document reads are answered without a window pass.
    #[cfg(unix)]
    pub fn open_with_reader(
        dir: &Path,
        id: &str,
        to_the_window: SyncSender<Delivery>,
        read_document: ReadDocument,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> io::Result<Self> {
        Self::open_with_services(dir, id, to_the_window, Some(read_document), None, wake)
    }

    /// Adds optional off-frame services while retaining the existing panel ownership protocol.
    #[cfg(unix)]
    pub fn open_with_services(
        dir: &Path,
        id: &str,
        to_the_window: SyncSender<Delivery>,
        read_document: Option<ReadDocument>,
        session_handler: Option<SessionHandler>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> io::Result<Self> {
        Self::open_with_authorization_services(
            dir,
            id,
            to_the_window,
            read_document,
            session_handler,
            None,
            wake,
        )
    }

    /// Adds an independent panel authorization service, available regardless of session recovery.
    #[cfg(unix)]
    pub fn open_with_authorization_services(
        dir: &Path,
        id: &str,
        to_the_window: SyncSender<Delivery>,
        read_document: Option<ReadDocument>,
        session_handler: Option<SessionHandler>,
        publisher: Option<PublicationServices>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> io::Result<Self> {
        Self::open_with_publication_inspector(
            dir,
            id,
            to_the_window,
            read_document,
            session_handler,
            publisher,
            None,
            wake,
        )
    }

    /// Installs a diagnostic-only peer classifier before the endpoint begins accepting connections.
    // Keep the established service entry points compatible while adding one independent callback.
    #[allow(clippy::too_many_arguments)]
    #[cfg(unix)]
    pub fn open_with_publication_inspector(
        dir: &Path,
        id: &str,
        to_the_window: SyncSender<Delivery>,
        read_document: Option<ReadDocument>,
        session_handler: Option<SessionHandler>,
        publisher: Option<PublicationServices>,
        inspector: Option<PublicationInspector>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> io::Result<Self> {
        let gentle = crate::gentle::lease::Lease::default();
        let services = Services {
            #[cfg(unix)]
            late: Arc::default(),
            gentle: gentle.clone(),
            reader: read_document,
            session: session_handler,
            publisher,
            #[cfg(unix)]
            plan_reader: Arc::default(),
            inspector,
            #[cfg(windows)]
            publication_scope: Arc::default(),
            #[cfg(windows)]
            connection_workers: None,
            #[cfg(windows)]
            releases: None,
            #[cfg(windows)]
            document_snapshot: None,
            #[cfg(windows)]
            plan_snapshot: None,
            #[cfg(windows)]
            test_hooks: None,
        };
        let plan_reader = services.plan_reader.clone();
        let late = services.late.clone();
        let listener = endpoint::bind(dir, id)?;
        let (stopper, acceptor) = endpoint::acceptor(listener)?;
        let stop = Arc::new(AtomicBool::new(false));
        let alive = Arc::new(AtomicUsize::new(1));

        let acceptor = std::thread::Builder::new()
            .name(format!("panel-control {id}"))
            .spawn({
                let stop = Arc::clone(&stop);
                let alive = Arc::clone(&alive);
                // **The pane's name travels with the thread so what it prints can be acted on.**
                // Standard error is shared by every console, so a line naming none of them tells a
                // person that *a* channel is gone and leaves them to guess which — the same gap
                // **D41** records for the console notices, met here where it is cheap to close.
                let id = id.to_owned();
                move || {
                    accept_until_stopped(
                        &id,
                        &acceptor,
                        &stop,
                        &alive,
                        &to_the_window,
                        &services,
                        &wake,
                    )
                }
            })?;

        Ok(Self {
            late,
            gentle,
            #[cfg(unix)]
            plan_reader,
            stop,
            alive,
            acceptor: Some(acceptor),
            stopper: Some(stopper),
            #[cfg(windows)]
            windows_services: None,
        })
    }

    /// Starts a callback-free Windows channel backed by bounded snapshots and a native UI wake.
    #[cfg(windows)]
    pub fn open_windows(
        dir: &Path,
        id: &str,
        to_the_window: SyncSender<Delivery>,
        windows: crate::windows_services::WindowsServices,
    ) -> io::Result<Self> {
        Self::open_windows_inner(dir, id, to_the_window, windows, None)
    }

    /// Stops accepting and joins this channel's owned workers before callers bank final metrics.
    /// Safe to call more than once; `Drop` performs the same shutdown if omitted.
    #[cfg(windows)]
    pub fn shutdown(&mut self) {
        self.gentle.revoke(crate::gentle::Reason::Closed);
        self.stop.store(true, Ordering::Relaxed);
        if let Some(services) = self.windows_services.take() {
            services.revoke();
        }
        drop(self.stopper.take());
        if let Some(acceptor) = self.acceptor.take() {
            // Bounded: stop was signalled above; I/O drains cancellation and window answers have
            // ANSWER_DEADLINE. The acceptor joins those bounded workers before it returns.
            let _ = acceptor.join();
        }
    }

    #[cfg(test)]
    #[cfg(windows)]
    fn open_windows_with_test_hooks(
        dir: &Path,
        id: &str,
        to_the_window: SyncSender<Delivery>,
        windows: crate::windows_services::WindowsServices,
        hooks: Arc<TestHooks>,
    ) -> io::Result<Self> {
        Self::open_windows_inner(dir, id, to_the_window, windows, Some(hooks))
    }

    #[cfg(windows)]
    fn open_windows_inner(
        dir: &Path,
        id: &str,
        to_the_window: SyncSender<Delivery>,
        windows: crate::windows_services::WindowsServices,
        test_hooks: Option<Arc<TestHooks>>,
    ) -> io::Result<Self> {
        let listener = endpoint::bind(dir, id)?;
        let (stopper, acceptor) = endpoint::acceptor(listener)?;
        let stop = Arc::new(AtomicBool::new(false));
        let alive = Arc::new(AtomicUsize::new(1));
        let workers = Arc::new(std::sync::Mutex::new(Vec::new()));
        let document = windows.document.clone();
        let plan = windows.plan.clone();
        let wake_capability = windows.wake.clone();
        let gentle = crate::gentle::lease::Lease::default();
        let services = Services {
            #[cfg(unix)]
            late: Arc::default(),
            gentle: gentle.clone(),
            reader: None,
            session: None,
            publisher: None,
            inspector: {
                #[cfg(test)]
                {
                    test_hooks
                        .as_ref()
                        .and_then(|hooks| hooks.inspector.clone())
                }
                #[cfg(not(test))]
                {
                    None
                }
            },
            publication_scope: Arc::new(std::sync::Mutex::new(windows.publication_scope.clone())),
            connection_workers: Some(Arc::clone(&workers)),
            releases: Some(windows.release_registry()),
            document_snapshot: Some(document),
            plan_snapshot: Some(plan),
            test_hooks,
        };
        let publication_scope = services.publication_scope.clone();
        let acceptor_thread = std::thread::Builder::new()
            .name(format!("panel-control {id}"))
            .spawn({
                let stop = Arc::clone(&stop);
                let alive = Arc::clone(&alive);
                let id = id.to_owned();
                let wake_id = id.clone();
                let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                    if let Err(problem) = wake_capability.post() {
                        eprintln!(
                            "console {wake_id}: could not wake the control window ({problem})"
                        );
                    }
                });
                let worker_registry = Arc::clone(&workers);
                move || {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        accept_until_stopped(
                            &id,
                            &acceptor,
                            &stop,
                            &alive,
                            &to_the_window,
                            &services,
                            &wake,
                        )
                    }));
                    let handles = std::mem::take(
                        &mut *worker_registry.lock().unwrap_or_else(|p| p.into_inner()),
                    );
                    for handle in handles {
                        // Bounded: workers use cancellable I/O and finite window-answer waits;
                        // channel shutdown signals their shared stop event.
                        let _ = handle.join();
                    }
                    if result.is_err() {
                        eprintln!("console {id}: its control acceptor stopped after a panic");
                    }
                }
            })?;
        Ok(Self {
            gentle,
            stop,
            alive,
            acceptor: Some(acceptor_thread),
            stopper: Some(stopper),
            windows_services: Some(windows),
            publication_scope,
        })
    }

    /// Arms PTY-dependent capabilities on an already-bound prelaunch endpoint.
    #[cfg(unix)]
    pub fn install_authorization_services(
        &self,
        session: Option<SessionHandler>,
        publisher: Option<PublicationServices>,
        inspector: Option<PublicationInspector>,
    ) {
        *self.late.lock().unwrap_or_else(|e| e.into_inner()) = Some(LateServices {
            session,
            publisher,
            inspector,
        });
    }

    #[cfg(windows)]
    pub fn install_publication_scope(&self, scope: Option<Arc<term_core::ForegroundScope>>) {
        *self
            .publication_scope
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = scope;
    }

    /// Updates the pane-scoped capability after project discovery changes.
    #[cfg(unix)]
    pub fn set_plan_reader(&self, reader: ReadPlan) {
        *self.plan_reader.lock().unwrap() = Some(reader);
    }

    /// How many of this channel's threads are still running.
    #[cfg(test)]
    #[cfg(unix)]
    pub(crate) fn alive(&self) -> usize {
        self.alive.load(Ordering::Relaxed)
    }
}

impl Drop for Channel {
    /// Asks every thread to end, and **does not wait for any of them**.
    ///
    /// **Not joining is the decision.** An idle connection looks at the flag at least once every
    /// [`RECV_TIMEOUT`]; one parked on the window's answer takes at most [`ANSWER_DEADLINE`] longer,
    /// and one writing a reply to a client that stopped reading a further
    /// [`crate::wire::REPLY_DEADLINE`] on top of that — **the worst case is the sum of the two**, and
    /// saying only the first would be the understatement this file exists to avoid. None of them
    /// outlives its pane beyond that and nothing is leaked; what
    /// joining would buy is a pane close that blocks the window for that long — which, against the
    /// 1.2–1.4 ms **D55** measured for closing a console whose program dies of the hang-up, would
    /// have been nearly all of the close. The threads hold only what they
    /// own — their own channel ends and their own `Arc`s — so there is nothing for a survivor to
    /// touch that the pane has taken away.
    ///
    /// **The release on close is the one delivery that waits past that**, and it is deliberate: the
    /// pane's inbox is bounded, and a connection reporting its close uses a blocking `send` rather
    /// than the `try_send` a publication uses. A full inbox therefore parks that thread until the
    /// window runs a pass or the pane is dropped (which disconnects the receiver and returns the
    /// error). Losing the release instead would freeze the pane's panel for as long as the window
    /// stayed minimised, which is worse than a thread that waits for the pass that ends the hold.
    fn drop(&mut self) {
        self.gentle.revoke(crate::gentle::Reason::Closed);
        #[cfg(windows)]
        self.shutdown();
        #[cfg(unix)]
        {
            self.stop.store(true, Ordering::Relaxed);
            // **Closing the private wake descriptor comes before the handle is dropped**, and it is what
            // ends the acceptor: it cannot fail, resolve a filesystem name another field may already
            // have removed, or wait for room in the endpoint's connection backlog.
            drop(self.stopper.take());
            drop(self.acceptor.take());
        }
    }
}

/// Waits for connections until somebody says to stop.
fn accept_until_stopped(
    id: &str,
    acceptor: &endpoint::Acceptor,
    stop: &Arc<AtomicBool>,
    alive: &Arc<AtomicUsize>,
    to_the_window: &SyncSender<Delivery>,
    services: &Services,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    let _alive_guard = AliveGuard(Arc::clone(alive));
    #[cfg(windows)]
    if let Some(hooks) = &services.test_hooks {
        hooks.acceptor_entered.store(true, Ordering::Release);
        #[cfg(test)]
        if hooks.panic_acceptor.swap(false, Ordering::AcqRel) {
            hooks.acceptor_panicked.store(true, Ordering::Release);
            panic!("injected acceptor panic");
        }
    }
    let next = AtomicU64::new(0);
    let mut stumbles = 0_u32;

    // **The poll blocks, so this thread costs nothing while nothing happens.** Its second
    // descriptor belongs only to `Channel`: dropping that end wakes this one even after the public
    // endpoint has been removed and without opening another connection.
    while !stop.load(Ordering::Relaxed) {
        // Abandoned on purpose: this acceptor waits without a deadline because either a connection
        // or dropping its channel-owned wake descriptor ends the wait immediately and without a
        // periodic wake-up.
        match acceptor.wait() {
            Ok(endpoint::AcceptorReady::Stop) => break,
            Ok(endpoint::AcceptorReady::Connection) => {}
            Err(failure) if failure.kind() == io::ErrorKind::Interrupted => continue,
            Err(failure) => {
                eprintln!(
                    "console {id}: its control channel stopped waiting for connections \
                     ({failure}{}); it publishes by file from now on",
                    failure
                        .raw_os_error()
                        .map_or(String::new(), |number| format!(", errno {number}"))
                );
                break;
            }
        }
        match acceptor.accept() {
            Ok(stream) => {
                stumbles = 0;
                if stop.load(Ordering::Relaxed) {
                    drop(stream);
                    break;
                }
                serve(
                    stream,
                    next.fetch_add(1, Ordering::Relaxed),
                    stop,
                    alive,
                    to_the_window,
                    services,
                    wake,
                );
            }
            Err(failure) if failure.kind() == io::ErrorKind::Interrupted => {}
            Err(_) if stop.load(Ordering::Relaxed) => break,
            Err(failure) => {
                // **Running out of descriptors is not the endpoint being gone**, and the first
                // version of this treated every failure as fatal: a terminal host is exactly who
                // hits `EMFILE`, and one transient stumble would have taken that pane's channel
                // away for the life of the window without a word. So the transients are retried,
                // and only a run of them gives up.
                stumbles += 1;
                if stumbles <= STUMBLES_ALLOWED {
                    #[cfg(windows)]
                    if acceptor.wait_for_stop(ACCEPT_RETRY).unwrap_or(true) {
                        break;
                    }
                    #[cfg(unix)]
                    std::thread::sleep(ACCEPT_RETRY);
                    continue;
                }
                // **And giving up is said.** Failing to bind prints a line; losing the channel
                // afterwards printing nothing was an asymmetry nobody could have diagnosed.
                eprintln!(
                    "console {id}: its control channel stopped accepting connections \
                     ({failure}{}); it publishes by file from now on",
                    failure
                        .raw_os_error()
                        .map_or(String::new(), |number| format!(", errno {number}"))
                );
                break;
            }
        }
    }
}

/// Gives a connection its thread, unless this pane already has as many as it serves.
fn serve(
    stream: Stream,
    connection: Connection,
    stop: &Arc<AtomicBool>,
    alive: &Arc<AtomicUsize>,
    to_the_window: &SyncSender<Delivery>,
    services: &Services,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    // The acceptor itself is one of the living, so the comparison is against the cap plus it.
    if alive.load(Ordering::Relaxed) > MAX_CONNECTIONS {
        let mut stream = stream;
        // **The refusal is written with a send timeout**, so a client that is not draining its end
        // cannot park this thread for ever: the block that used to be a hand-rolled write loop is
        // now the socket's own deadline. See [`crate::wire::REPLY_DEADLINE`].
        let _ = stream.set_send_timeout(Some(crate::wire::REPLY_DEADLINE));
        let _ = write_reply(
            &mut stream,
            &Reply::Failed(
                "this pane is already serving as many connections as it serves".to_owned(),
            ),
        );
        return;
    }

    #[cfg(windows)]
    if let Some(releases) = &services.releases
        && !releases.reserve(connection)
    {
        let mut stream = stream;
        let _ = stream.set_send_timeout(Some(crate::wire::REPLY_DEADLINE));
        let _ = write_reply(
            &mut stream,
            &Reply::Failed("this pane is already serving as many connections as it serves".into()),
        );
        return;
    }

    #[cfg(unix)]
    let services = services.current();
    #[cfg(not(windows))]
    let peer = (services.session.is_some()
        || services.publisher.is_some()
        || services.gentle.needs_peer())
    .then_some(())
    .map(|_| Peer::capture(&stream).map_err(|_| "verified socket peer unavailable".to_owned()));
    alive.fetch_add(1, Ordering::Relaxed);
    let mut refusable = stream.try_clone().ok();
    #[cfg(windows)]
    let fail_spawn = services.test_hooks.as_ref().is_some_and(|hooks| {
        #[cfg(test)]
        {
            hooks.fail_worker_spawn.swap(false, Ordering::AcqRel)
        }
        #[cfg(not(test))]
        {
            let _ = hooks;
            false
        }
    });
    #[cfg(not(windows))]
    let fail_spawn = false;
    let spawned = if fail_spawn {
        Err(io::Error::other("injected worker spawn failure"))
    } else {
        std::thread::Builder::new()
            .name(format!("panel-control connection {connection}"))
            .spawn({
                let stop = Arc::clone(stop);
                let alive = Arc::clone(alive);
                let to_the_window = to_the_window.clone();
                let services = services.clone();
                let wake = Arc::clone(wake);
                move || {
                    let _alive_guard = AliveGuard(Arc::clone(&alive));
                    #[cfg(windows)]
                    let _close_guard = WorkerCloseGuard {
                        connection,
                        releases: services.releases.clone(),
                        wake: Arc::clone(&wake),
                    };
                    #[cfg(windows)]
                    if let Some(hooks) = &services.test_hooks {
                        hooks.worker_entered.store(true, Ordering::Release);
                        #[cfg(test)]
                        if hooks.panic_worker.swap(false, Ordering::AcqRel) {
                            hooks.worker_panicked.store(true, Ordering::Release);
                            panic!("injected worker panic");
                        }
                    }
                    // Upgrade only inside this counted worker; the acceptor stays available.
                    #[cfg(windows)]
                    let stream = match stream.negotiate_peer() {
                        Ok(stream) => stream,
                        Err(_) => return,
                    };
                    #[cfg(windows)]
                    let peer = (services.session.is_some()
                        || services.publisher.is_some()
                        || services.gentle.needs_peer())
                    .then_some(())
                    .map(|_| {
                        Peer::capture(&stream)
                            .map_err(|_| "verified socket peer unavailable".to_owned())
                    });
                    #[cfg(windows)]
                    if stop.load(Ordering::Acquire) {
                        return;
                    }
                    // Capture and classify before interpreting any control operation.
                    let origin = DiagnosticPeer::capture(&stream).map_or(
                        PublicationOrigin::Unknown,
                        |peer| {
                            #[cfg(windows)]
                            if let Some(scope) = services
                                .publication_scope
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .clone()
                            {
                                return crate::windows_services::publication_origin(&scope, &peer);
                            }
                            services
                                .inspector
                                .as_ref()
                                .map_or(PublicationOrigin::Unknown, |inspect| inspect(&peer))
                        },
                    );
                    converse(
                        stream,
                        connection,
                        &stop,
                        &to_the_window,
                        &services,
                        peer,
                        origin,
                        &wake,
                    );
                }
            })
    };

    // **A thread that could not be started is answered, not dropped.** The path above — the
    // connection cap — writes a refusal, and a caller cannot tell «the machine is out of threads»
    // from «my socket was accepted and then ignored» unless this one does too.
    #[cfg(windows)]
    if let Some(hooks) = &services.test_hooks
        && let Some(gate) = hooks
            .registration_gate
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    {
        hooks.registration_entered.store(true, Ordering::Release);
        // Bounded: this channel-local test hook is paired by the registration-race fixture;
        // production construction always supplies None and cannot enter this branch.
        gate.wait();
    }
    match spawned {
        Ok(handle) => {
            #[cfg(windows)]
            if let Some(workers) = &services.connection_workers {
                let mut workers = workers.lock().unwrap_or_else(|p| p.into_inner());
                let mut remaining = Vec::with_capacity(workers.len() + 1);
                for old in workers.drain(..) {
                    if old.is_finished() {
                        // Bounded: is_finished above observes this worker has already returned.
                        let _ = old.join();
                    } else {
                        remaining.push(old);
                    }
                }
                remaining.push(handle);
                *workers = remaining;
            }
            #[cfg(unix)]
            drop(handle);
        }
        Err(failure) => {
            alive.fetch_sub(1, Ordering::Relaxed);
            #[cfg(windows)]
            if let Some(releases) = &services.releases {
                releases.mark_closed(connection);
                wake();
            }
            eprintln!("a pane's control channel could not serve a connection ({failure})");
            if let Some(stream) = refusable.as_mut() {
                let _ = stream.set_send_timeout(Some(crate::wire::REPLY_DEADLINE));
                let _ = write_reply(
                    stream,
                    &Reply::Failed(format!(
                        "this pane could not serve the connection ({failure})"
                    )),
                );
            }
        }
    }
}

struct AliveGuard(Arc<AtomicUsize>);
impl Drop for AliveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

#[cfg(windows)]
struct WorkerCloseGuard {
    connection: Connection,
    releases: Option<crate::windows_services::ReleaseRegistry>,
    wake: Arc<dyn Fn() + Send + Sync>,
}
#[cfg(windows)]
impl Drop for WorkerCloseGuard {
    fn drop(&mut self) {
        if let Some(releases) = &self.releases {
            releases.mark_closed(self.connection);
            (self.wake)();
        }
    }
}

/// Reads one connection until it ends, answering every request.
///
/// **The socket blocks, with a receive timeout**, and that is what makes this thread able to end. An
/// idle agent holding its channel open is the ordinary state of the thing this channel exists for,
/// so a thread parked in `read` with no timeout would be the *common* case of a leak rather than a
/// rare one — and unlike a pseudoterminal's reader (**D32**) there is nothing here that a survivor's
/// next byte would ever wake. A timeout returns control to the loop to look at the stop flag,
/// without the eager five-millisecond polling an earlier version used to catch a request split
/// across reads: a blocking read already returns as soon as the rest of the request arrives.
// Connection evidence stays separate from the shared services and their authorization callbacks.
#[allow(clippy::too_many_arguments)]
fn converse(
    stream: Stream,
    connection: Connection,
    stop: &AtomicBool,
    to_the_window: &SyncSender<Delivery>,
    services: &Services,
    peer: Option<Result<Peer, String>>,
    origin: PublicationOrigin,
    wake: &Arc<dyn Fn() + Send + Sync>,
) {
    #[cfg(windows)]
    let _release_context = {
        WINDOWS_RELEASES.with(|current| *current.borrow_mut() = services.releases.clone());
        struct ClearReleaseContext;
        impl Drop for ClearReleaseContext {
            fn drop(&mut self) {
                WINDOWS_RELEASES.with(|current| *current.borrow_mut() = None);
            }
        }
        ClearReleaseContext
    };
    let mut stream = stream;
    // **A connection whose socket will not take the deadline is refused out loud, not dropped.**
    // Returning here left the producer reading "the pane closed the channel without answering" with
    // nothing said anywhere — the silence this crate's own review calls the one failure a caller
    // cannot act on. The stream is still blocking at this point, which is exactly why the refusal
    // can be written before leaving.
    let armed = stream
        .set_recv_timeout(Some(RECV_TIMEOUT))
        .and(stream.set_send_timeout(Some(crate::wire::REPLY_DEADLINE)));
    if let Err(failure) = armed {
        eprintln!(
            "a pane's control channel could not serve a connection: its socket would not take the \
             deadline ({failure})"
        );
        let _ = write_reply(
            &mut stream,
            &Reply::Failed(format!(
                "this pane could not serve the connection ({failure})"
            )),
        );
        return;
    }
    let mut framing = Framing::default();
    let mut chunk = [0_u8; 4096];
    let mut closing_read_answered = false;
    let mut used_panel_protocol = false;
    let mut saw_session = false;
    let mut saw_publish = false;
    let mut saw_gentle = false;

    'connected: loop {
        let closing = stop.load(Ordering::Relaxed);
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => framing.feed(&chunk[..read]),
            // **The timeout expiring is not a failure**: it is the loop coming back to look at the
            // stop flag, which is the whole reason the timeout is set.
            Err(failure) if failure.kind() == io::ErrorKind::WouldBlock => {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                continue;
            }
            Err(failure) if failure.kind() == io::ErrorKind::Interrupted => {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                continue;
            }
            // The Windows pipe refuses every transfer once its stop event is set; that is the
            // channel closing, not a read failure worth naming.
            Err(_) if stop.load(Ordering::Relaxed) => break,
            // **How a read failed is named, never guessed.** **D38** made the pseudoterminal report
            // its `ErrorKind` *and* the operating system's number for precisely this class, and a
            // channel that ends with the failure thrown away puts the next person back to guessing.
            Err(failure) => {
                eprintln!(
                    "a pane's control channel stopped reading a connection ({}{})",
                    failure.kind(),
                    failure
                        .raw_os_error()
                        .map_or(String::new(), |number| format!(", errno {number}"))
                );
                break;
            }
        }

        // **A read already received when closing wins the pane-lifetime race.** Other requests stop
        // at the flag so a pipelined run cannot hold this thread through all of their deadlines;
        // one `panel_get` read once the flag is up still reaches the weak capability and receives
        // either the admitted document or the exact pane-gone refusal instead of losing its reply
        // at transport shutdown. **Only what this thread still reads is covered**: it leaves after
        // the first read that begins with the flag raised, whether that read returns data or times
        // out. A request that read took and did not answer ends in a clean end of file when nothing
        // else is left unread; on Linux, bytes still unread when the socket closes — a request that
        // arrived after the thread had gone, or the rest of a pipeline longer than one read —
        // answer the client with a reset, and a write after the close gets a broken pipe.
        while let Some(incoming) = framing.take() {
            #[cfg(unix)]
            let services = services.current();
            if stop.load(Ordering::Relaxed) {
                if !is_the_one_closing_read(&incoming, closing_read_answered) {
                    break;
                }
                closing_read_answered = true;
            }
            if let Incoming::Gentle(request) = incoming {
                saw_gentle = true;
                used_panel_protocol = true;
                let authenticated = peer
                    .as_ref()
                    .is_some_and(|p| p.as_ref().is_ok_and(Peer::is_alive));
                match gentle::serve(
                    &mut stream,
                    request,
                    connection,
                    authenticated,
                    &services.gentle,
                    to_the_window,
                    wake,
                ) {
                    Ok(false) => continue,
                    _ => break 'connected,
                }
            }
            if saw_gentle && !matches!(&incoming, Incoming::Request(Request::PanelGet)) {
                break 'connected;
            }
            if let Incoming::Session(request) = incoming {
                saw_session = true;
                let reply = match (request, &services.session, &peer) {
                    (Err(why), _, _) => {
                        serde_json::json!({"ok":false,"error":"invalid_request","message":why})
                    }
                    (Ok(request), Some(handler), Some(Ok(peer))) if peer.is_alive() => {
                        handler(peer.clone(), request)
                    }
                    (Ok(_), Some(_), _) => serde_json::json!({"ok":false,"error":"unauthorized"}),
                    (Ok(_), None, _) => serde_json::json!({"ok":false,"error":"disabled"}),
                };
                if stream
                    .write_all(&crate::session::reply_line(reply))
                    .and_then(|()| stream.flush())
                    .is_err()
                {
                    break 'connected;
                }
                continue;
            }
            if let Incoming::Request(Request::PanelPublish { document }) = &incoming {
                saw_publish = true;
                let reply = match (&services.publisher, &peer) {
                    (Some(handler), Some(Ok(peer))) if peer.is_alive() => {
                        (handler.publish)(peer.clone(), connection, document.clone())
                    }
                    _ => Reply::Failed("publisher identity is unavailable".into()),
                };
                if write_reply(&mut stream, &reply).is_err() {
                    break 'connected;
                }
                continue;
            }
            // Session helpers never acquire panel ownership, enqueue a close, or wake the UI.
            // Malformed session traffic likewise cannot create an owner to release.
            if matches!(&incoming, Incoming::Request(request) if !matches!(request, Request::NotServed(_)))
            {
                used_panel_protocol = true;
            }
            if matches!(&incoming, Incoming::Request(Request::PanelSet { .. }))
                && let Some(service) = &services.publisher
            {
                (service.prepare_holder)();
            }
            #[cfg(windows)]
            let snapshot_reply = match &incoming {
                Incoming::Request(Request::PanelGet) => {
                    Some(match services.document_snapshot.as_ref() {
                        Some(reader) => reader
                            .read()
                            .map(Reply::Document)
                            .unwrap_or_else(Reply::Failed),
                        None => Reply::Failed("this pane is gone".into()),
                    })
                }
                Incoming::Request(Request::PlanGet) => {
                    Some(match services.plan_snapshot.as_ref() {
                        Some(reader) => reader.read().unwrap_or_else(Reply::Failed),
                        None => Reply::Failed("this pane is gone".into()),
                    })
                }
                _ => None,
            };
            #[cfg(unix)]
            let snapshot_reply = None;
            #[cfg(unix)]
            let plan_reader = if matches!(incoming, Incoming::Request(Request::PlanGet)) {
                services.plan_reader.lock().unwrap().clone()
            } else {
                None
            };
            let (reply, last) = if let Some(reply) = snapshot_reply {
                (reply, false)
            } else {
                #[cfg(unix)]
                if let Some(read) = plan_reader {
                    (read(), false)
                } else {
                    answer(
                        incoming,
                        connection,
                        to_the_window,
                        &services.reader,
                        services
                            .publisher
                            .is_some()
                            .then(|| peer.as_ref().and_then(|p| p.as_ref().ok()).cloned())
                            .flatten(),
                        origin,
                        wake,
                    )
                }
                #[cfg(windows)]
                answer(
                    incoming,
                    connection,
                    to_the_window,
                    &services.reader,
                    None,
                    origin,
                    wake,
                )
            };
            if write_reply(&mut stream, &reply).is_err() || last {
                break 'connected;
            }
        }
        if closing {
            break;
        }
    }

    services.gentle.disconnected(connection);

    // **The hold dies with the connection, and this is the only place that says so.** Without it a
    // crashed agent would freeze its pane's panel for ever and the file would never be read again.
    if used_panel_protocol || (!saw_session && !saw_publish) {
        #[cfg(unix)]
        {
            let (answering, _unheard) = sync_channel(1);
            let _ = to_the_window.send(Delivery {
                connection,
                what: What::Closed,
                origin,
                answer: answering,
                #[cfg(windows)]
                release: None,
            });
            wake();
        }
        // Windows closes are recorded in the fixed release registry by the owning worker after
        // this function returns. They never compete for space with publication deliveries.
    }
}

/// Only one read already received is admitted after shutdown starts.
fn is_the_one_closing_read(incoming: &Incoming, already_answered: bool) -> bool {
    !already_answered && matches!(incoming, Incoming::Request(Request::PanelGet))
}

/// Turns one understood line into the reply it deserves, and says whether the connection is over.
fn answer(
    incoming: Incoming,
    connection: Connection,
    to_the_window: &SyncSender<Delivery>,
    read_document: &Option<ReadDocument>,
    holder_peer: Option<Peer>,
    origin: PublicationOrigin,
    wake: &Arc<dyn Fn() + Send + Sync>,
) -> (Reply, bool) {
    match incoming {
        Incoming::Gentle(_) => (Reply::Failed("Gentle service unavailable".into()), true),
        Incoming::Session(_) => (Reply::Failed("session service unavailable".into()), false),
        Incoming::Request(Request::AgentSignal(snapshot)) => (
            ask_the_window(
                Wants::AgentSignal,
                What::AgentSignal(snapshot),
                connection,
                origin,
                to_the_window,
                wake,
            ),
            false,
        ),
        Incoming::Request(Request::PanelSet { source, document }) => {
            match panel_contract::parse_document_noting(&document) {
                Ok((panel, dropped)) => (
                    with_what_fell(
                        publish(
                            panel,
                            source,
                            connection,
                            holder_peer.clone(),
                            origin,
                            to_the_window,
                            wake,
                        ),
                        &dropped,
                    ),
                    false,
                ),
                Err(problem) => (Reply::Failed(problem.to_string()), false),
            }
        }
        Incoming::Request(Request::PanelPublish { .. }) => (
            Reply::Failed("publication service unavailable".into()),
            false,
        ),
        Incoming::Request(Request::PlanSet { document }) => {
            match panel_contract::plan::parse_document_noting(&document) {
                Ok((plan, dropped)) => (
                    ask_the_window(
                        Wants::Text,
                        What::PlanSet {
                            document,
                            plan,
                            dropped,
                        },
                        connection,
                        origin,
                        to_the_window,
                        wake,
                    ),
                    false,
                ),
                Err(panel_contract::Problem::TooBig) => (
                    Reply::Failed(format!(
                        "a plan is over {} KiB",
                        panel_contract::MAX_BYTES / 1024
                    )),
                    false,
                ),
                Err(problem) => (Reply::Failed(problem.to_string()), false),
            }
        }
        Incoming::Request(Request::PlanGet) => (
            ask_the_window(
                Wants::PlanRead,
                What::PlanGet,
                connection,
                origin,
                to_the_window,
                wake,
            ),
            false,
        ),
        Incoming::Request(Request::PlanRetire) => (
            ask_the_window(
                Wants::Text,
                What::PlanRetire,
                connection,
                origin,
                to_the_window,
                wake,
            ),
            false,
        ),
        // **The three `split_*` verbs travel to the window and are scoped there**, which is the only
        // party that can see two connections at once and that owns the tree a pane lives in.
        Incoming::Request(Request::SplitOpen {
            side,
            program,
            args,
        }) => (
            ask_the_window(
                Wants::Opened,
                What::Open {
                    side,
                    program,
                    args,
                },
                connection,
                origin,
                to_the_window,
                wake,
            ),
            false,
        ),
        Incoming::Request(Request::SplitRead { pane, scrollback }) => (
            ask_the_window(
                Wants::Read,
                What::Read { pane, scrollback },
                connection,
                origin,
                to_the_window,
                wake,
            ),
            false,
        ),
        Incoming::Request(Request::SplitClose { pane }) => (
            ask_the_window(
                Wants::Taken,
                What::Close { pane },
                connection,
                origin,
                to_the_window,
                wake,
            ),
            false,
        ),
        Incoming::Request(Request::ImageOpen { path }) => (
            ask_the_window(
                Wants::Text,
                What::ImageOpen { path },
                connection,
                origin,
                to_the_window,
                wake,
            ),
            false,
        ),
        // **The read never enters the window queue.** A minimised or occluded window may run no
        // interface pass, and recovering this document is most useful precisely then. The callback
        // owns the pane-lifetime boundary and returns one complete committed version.
        Incoming::Request(Request::PanelGet) => (
            match read_document {
                Some(read_document) => match read_document() {
                    Ok(document) => Reply::Document(document),
                    Err(why) => Reply::Failed(why),
                },
                None => ask_the_window(
                    Wants::Document,
                    What::Get,
                    connection,
                    origin,
                    to_the_window,
                    wake,
                ),
            },
            false,
        ),
        // **And so is the patch**, for the same reason and one more: it needs the hold, which lives
        // on the panel state this pane holds and nowhere else.
        Incoming::Request(Request::PanelPatch { ops, dropped }) => (
            with_what_fell(
                ask_the_window(
                    Wants::Taken,
                    What::Patch { ops },
                    connection,
                    origin,
                    to_the_window,
                    wake,
                ),
                &dropped,
            ),
            false,
        ),
        Incoming::Request(Request::PanelRetire) => (
            ask_the_window(
                Wants::Retired,
                What::Retire,
                connection,
                origin,
                to_the_window,
                wake,
            ),
            false,
        ),
        Incoming::Request(Request::NotServed(tool)) => (
            Reply::Failed(format!("this build does not serve \"{tool}\"")),
            false,
        ),
        Incoming::Malformed(why) => (Reply::Failed(why), false),
        Incoming::Unrecoverable(why) => (Reply::Failed(why), true),
    }
}

/// A taken publication or patch, **told what fell away on the way in** when something did.
///
/// **Only a success carries it.** A refused request was not applied, so what its document would have
/// lost is not news — the refusal is the whole answer. And the window never sees the note: it was
/// read on this thread, where the parse happened, and it is only ever the producer's to read
/// (**D58**).
fn with_what_fell(reply: Reply, dropped: &Dropped) -> Reply {
    match reply {
        Reply::Ok => dropped.sentence().map_or(Reply::Ok, Reply::Lossy),
        Reply::Text(text) => dropped
            .sentence()
            .map_or(Reply::Text(text.clone()), |sentence| {
                Reply::Text(format!("{text}; {sentence}"))
            }),
        other => other,
    }
}

/// Handles a document to the window and waits for it to say what it did with it.
fn publish(
    panel: Panel,
    source: String,
    connection: Connection,
    peer: Option<Peer>,
    origin: PublicationOrigin,
    to_the_window: &SyncSender<Delivery>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) -> Reply {
    ask_the_window(
        Wants::Taken,
        match peer {
            Some(peer) => What::PublishAttested {
                source,
                panel,
                peer: Arc::new(peer),
            },
            None => What::Publish { source, panel },
        },
        connection,
        origin,
        to_the_window,
        wake,
    )
}

/// Which reply shape the caller on the other side can read.
///
/// **It exists so a mismatched answer cannot be handed over as a success.** The window is one party
/// answering four kinds of request, and a bug there — answering `Taken` to a read — would reach the
/// caller as `{"ok":true}` carrying nothing if this were a plain mapping. With it, that answer is
/// refused and says so (**D30**'s rule applied to a reply).
#[derive(Debug, Clone, Copy)]
enum Wants {
    Taken,
    AgentSignal,
    Retired,
    Opened,
    Read,
    Document,
    Text,
    PlanRead,
}

impl Wants {
    fn name(self) -> &'static str {
        match self {
            Self::Taken => "a publication or a close",
            Self::AgentSignal => "an agent signal",
            Self::Retired => "a retirement",
            Self::Opened => "an open",
            Self::Read => "a read",
            Self::Document => "a document read",
            Self::Text => "a text reply",
            Self::PlanRead => "a plan read",
        }
    }
}

fn temporary_failure(wants: Wants, reason: &str) -> Reply {
    if matches!(wants, Wants::AgentSignal) {
        Reply::Retryable(reason.to_owned())
    } else {
        Reply::Failed(reason.to_owned())
    }
}

/// Hands one request to the window and waits for it to say what it did with it.
fn ask_the_window(
    wants: Wants,
    what: What,
    connection: Connection,
    origin: PublicationOrigin,
    to_the_window: &SyncSender<Delivery>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) -> Reply {
    let (answering, answer) = sync_channel(1);
    // **A full queue is refused, not blocked on**, and that is what keeps memory bounded when the
    // window is not draining — a minimised window runs no pass. The producer is told the window is
    // not taking anything right now; it is not owed an applied document, and saying so beats growing
    // the queue without limit.
    #[cfg(windows)]
    let release = WINDOWS_RELEASES.with(|current| {
        current
            .borrow()
            .as_ref()
            .map(|registry| registry.admit(connection))
    });
    #[cfg(windows)]
    if release.as_ref().is_some_and(Option::is_none) {
        return temporary_failure(wants, "the window is not draining its channel");
    }
    match to_the_window.try_send(Delivery {
        connection,
        what,
        origin,
        answer: answering,
        #[cfg(windows)]
        release: release.flatten(),
    }) {
        Ok(()) => {}
        Err(TrySendError::Full(_)) => {
            return temporary_failure(wants, "the window is not draining its channel");
        }
        Err(TrySendError::Disconnected(_)) => {
            return Reply::Failed("this pane is gone".to_owned());
        }
    }
    wake();

    match answer.recv_timeout(ANSWER_DEADLINE) {
        Ok(Answer::Refused(why)) => Reply::Failed(why),
        Ok(Answer::Taken) if matches!(wants, Wants::Taken | Wants::AgentSignal) => Reply::Ok,
        Ok(Answer::Retired { closed, preserved }) if matches!(wants, Wants::Retired) => {
            Reply::Retired { closed, preserved }
        }
        Ok(Answer::Opened(handle)) if matches!(wants, Wants::Opened) => Reply::Opened(handle),
        Ok(Answer::Text(text)) if matches!(wants, Wants::Read) => Reply::Text(text),
        Ok(Answer::Text(text)) if matches!(wants, Wants::Text | Wants::PlanRead) => {
            Reply::Text(text)
        }
        Ok(Answer::Document(document)) if matches!(wants, Wants::Document) => {
            Reply::Document(document)
        }
        Ok(Answer::Document(document)) if matches!(wants, Wants::PlanRead) => {
            Reply::Document(document)
        }
        // **A mismatched answer is refused rather than reshaped**, and only its *name* travels: a
        // window that answered `Text` to a close would otherwise echo the console's screen back over
        // the wire inside an error line, which is the opposite of what a refusal is for.
        Ok(other) => Reply::Failed(format!(
            "the window answered {} to {}",
            match other {
                Answer::Taken => "a taken",
                Answer::Retired { .. } => "a retirement",
                Answer::Opened(_) => "an open",
                Answer::Text(_) => "a read",
                Answer::Document(_) => "a document read",
                Answer::Refused(_) => "a refusal",
            },
            wants.name()
        )),
        // **The wording is what the window did, not what happened to the panel**, and the
        // difference is not pedantry: the window may still take this document afterwards, because
        // giving up here cannot reach into a pass that has already started. Saying «it was not
        // published» would be the lie; saying it was not answered in time is true either way.
        Err(RecvTimeoutError::Timeout) => {
            temporary_failure(wants, "the window did not answer within five seconds")
        }
        // **And a pane that is gone is not a slow one.** Folding the two together invited an agent
        // to retry against something that no longer exists, for ever.
        Err(RecvTimeoutError::Disconnected) => Reply::Failed("this pane is gone".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(windows))]
    use panel_contract::PanelDir;
    #[cfg(not(windows))]
    use std::io::Write;
    #[cfg(not(windows))]
    use std::sync::mpsc::Receiver;
    #[cfg(not(windows))]
    use std::time::Instant;

    /// A pane with its channel open, plus what the window would hold.
    #[cfg(not(windows))]
    struct Pane {
        dir: PanelDir,
        channel: Option<Channel>,
        inbox: Receiver<Delivery>,
        woken: Arc<AtomicUsize>,
    }

    #[cfg(not(windows))]
    fn a_pane() -> Pane {
        let dir = PanelDir::create().expect("create the panel directory");
        let (sender, inbox) = sync_channel(8);
        let woken = Arc::new(AtomicUsize::new(0));
        let counting = Arc::clone(&woken);
        let channel = Channel::open_with_reader(
            dir.path(),
            dir.id(),
            sender,
            Arc::new(|| Err("nothing has been published on this console yet".to_owned())),
            Arc::new(move || {
                counting.fetch_add(1, Ordering::Relaxed);
            }),
        )
        .expect("open the channel");

        Pane {
            dir,
            channel: Some(channel),
            inbox,
            woken,
        }
    }

    #[cfg(not(windows))]
    impl Pane {
        fn connect(&self) -> Stream {
            // The acceptor may not have reached its first look yet; a connect against a bound
            // endpoint succeeds all the same, because the backlog is the kernel's.
            endpoint::connect(self.dir.path(), self.dir.id()).expect("connect to the pane")
        }

        /// Waits for the window's inbox to carry something, or gives up.
        fn next_delivery(&self) -> Delivery {
            self.inbox
                .recv_timeout(Duration::from_secs(5))
                .expect("the window was handed something")
        }
    }

    #[cfg(not(windows))]
    fn publication(source: &str, document: &str) -> String {
        format!("{{\"tool\":\"panel_set\",\"source\":\"{source}\",\"document\":{document}}}\n")
    }

    #[cfg(not(windows))]
    fn read_reply(stream: &mut Stream) -> String {
        let mut reply = Vec::new();
        let mut byte = [0_u8; 1];
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            match stream.read(&mut byte) {
                Ok(0) => break,
                Ok(_) => {
                    if byte[0] == b'\n' {
                        break;
                    }
                    reply.push(byte[0]);
                }
                Err(failure) if failure.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(failure) => panic!("reading the reply failed: {failure}"),
            }
        }
        String::from_utf8(reply).expect("the reply is text")
    }

    crate::windows_unix_omission!(
        agent_signal_crosses_the_socket_and_disconnect_is_reported,
        "unix-only: requires Unix-domain socket transport for agent-signal delivery and disconnect notification"
    );
    #[cfg(not(windows))]
    #[test]
    fn agent_signal_crosses_the_socket_and_disconnect_is_reported() {
        let pane = a_pane();
        let other = a_pane();
        let mut client = pane.connect();
        client.write_all(b"{\"tool\":\"agent_signal\",\"v\":1,\"client\":\"opencode\",\"snapshot\":{\"session\":\"ses_root\",\"activity\":\"busy\",\"permission\":false,\"question\":true}}\n").unwrap();
        let delivery = pane.next_delivery();
        let connection = delivery.connection;
        assert!(
            matches!(delivery.what, What::AgentSignal(Some(ref snapshot)) if snapshot.session == "ses_root" && snapshot.activity == crate::wire::Activity::Busy && snapshot.question && !snapshot.permission)
        );
        assert!(other.inbox.try_recv().is_err());
        delivery.answer.send(Answer::Taken).unwrap();
        assert!(read_reply(&mut client).contains("true"));
        client
            .write_all(
                b"{\"tool\":\"agent_signal\",\"v\":1,\"client\":\"opencode\",\"snapshot\":null}\n",
            )
            .unwrap();
        let withdrawal = pane.next_delivery();
        assert_eq!(withdrawal.connection, connection);
        assert!(matches!(withdrawal.what, What::AgentSignal(None)));
        withdrawal.answer.send(Answer::Taken).unwrap();
        assert!(read_reply(&mut client).contains("true"));
        drop(client);
        let closed = pane.next_delivery();
        assert_eq!(closed.connection, connection);
        assert!(matches!(closed.what, What::Closed));
    }

    #[cfg(unix)]
    #[test]

    fn diagnostic_peer_is_the_connected_process() {
        let pane = a_pane();
        let stream = pane.connect();
        let peer = DiagnosticPeer::capture(&stream).expect("capture local peer");
        assert_eq!(peer.pid(), std::process::id());
        assert!(peer.is_alive());
    }

    #[cfg(unix)]
    #[test]

    fn inspector_runs_once_and_its_observation_reaches_each_delivery() {
        let dir = PanelDir::create().unwrap();
        let (sender, inbox) = sync_channel(8);
        let calls = Arc::new(AtomicUsize::new(0));
        let seen = Arc::clone(&calls);
        let channel = Channel::open_with_publication_inspector(
            dir.path(),
            dir.id(),
            sender,
            None,
            None,
            None,
            Some(Arc::new(move |peer| {
                assert_eq!(peer.pid(), std::process::id());
                seen.fetch_add(1, Ordering::Relaxed);
                PublicationOrigin::Outside
            })),
            Arc::new(|| {}),
        )
        .unwrap();
        let mut client = endpoint::connect(dir.path(), dir.id()).unwrap();
        let request = publication("test", r#"{"lines":[]}"#);
        client.write_all(request.as_bytes()).unwrap();
        let first = inbox.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(first.origin, PublicationOrigin::Outside);
        first.answer.send(Answer::Taken).unwrap();
        let _ = read_reply(&mut client);
        client.write_all(request.as_bytes()).unwrap();
        let second = inbox.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(second.origin, PublicationOrigin::Outside);
        second.answer.send(Answer::Taken).unwrap();
        let _ = read_reply(&mut client);
        assert_eq!(calls.load(Ordering::Relaxed), 1);
        drop(client);
        drop(channel);
    }

    crate::windows_unix_omission!(
        panel_publish_is_admitted_off_frame_and_publisher_disconnect_is_silent,
        "unix-only: requires Linux pidfd-backed peer lifetime"
    );

    #[cfg(target_os = "linux")]
    #[test]
    fn panel_publish_is_admitted_off_frame_and_publisher_disconnect_is_silent() {
        let dir = PanelDir::create().unwrap();
        let (sender, inbox) = sync_channel(8);
        let (called_tx, called_rx) = sync_channel(1);
        let channel = Channel::open_with_authorization_services(
            dir.path(),
            dir.id(),
            sender,
            None,
            None,
            Some(PublicationServices::new(Arc::new(
                move |_peer, _connection, document| {
                    called_tx.send(document).unwrap();
                    Reply::PublishAccepted
                },
            ))),
            Arc::new(|| {}),
        )
        .unwrap();
        let mut stream = endpoint::connect(dir.path(), dir.id()).unwrap();
        stream
            .write_all(b"{\"tool\":\"panel_publish\",\"document\":{\"lines\":[\"hook\"]}}\n")
            .unwrap();
        assert_eq!(read_reply(&mut stream), r#"{"ok":true}"#);
        assert_eq!(
            called_rx.recv_timeout(Duration::from_secs(1)).unwrap(),
            r#"{"lines":["hook"]}"#
        );
        assert!(
            inbox.try_recv().is_err(),
            "publisher waited on or entered the window inbox"
        );
        drop(stream);
        std::thread::sleep(Duration::from_millis(30));
        assert!(
            inbox.try_recv().is_err(),
            "publisher-only close enqueued Closed"
        );
        drop(channel);
    }

    crate::windows_unix_omission!(
        agent_signal_queue_full_replies_retryable_over_the_socket_but_panel_does_not,
        "unix-only: requires Unix-domain socket transport for retryable and legacy replies"
    );
    #[cfg(not(windows))]
    #[test]
    fn agent_signal_queue_full_replies_retryable_over_the_socket_but_panel_does_not() {
        let dir = PanelDir::create().unwrap();
        let (sender, _inbox) = sync_channel::<Delivery>(1);
        let (answer, _) = sync_channel(1);
        sender
            .try_send(Delivery {
                connection: 99,
                what: What::Closed,
                origin: PublicationOrigin::Unknown,
                answer,
                #[cfg(windows)]
                release: None,
            })
            .unwrap();
        let _channel = Channel::open_with_reader(
            dir.path(),
            dir.id(),
            sender,
            Arc::new(|| Err("no panel".into())),
            Arc::new(|| {}),
        )
        .unwrap();
        let mut stream = endpoint::connect(dir.path(), dir.id()).unwrap();
        stream
            .write_all(
                b"{\"tool\":\"agent_signal\",\"v\":1,\"client\":\"opencode\",\"snapshot\":null}\n",
            )
            .unwrap();
        let retry: serde_json::Value = serde_json::from_str(&read_reply(&mut stream)).unwrap();
        assert_eq!(retry["ok"], false);
        assert_eq!(retry["retryable"], true);
        stream
            .write_all(publication("flow", "{\"lines\":[]}").as_bytes())
            .unwrap();
        let legacy: serde_json::Value = serde_json::from_str(&read_reply(&mut stream)).unwrap();
        assert_eq!(legacy["ok"], false);
        assert!(legacy.get("retryable").is_none());
    }

    #[test]
    fn timeout_classification_is_specific_to_agent_signals() {
        assert!(matches!(
            temporary_failure(Wants::AgentSignal, "timeout"),
            Reply::Retryable(_)
        ));
        assert!(matches!(
            temporary_failure(Wants::Taken, "timeout"),
            Reply::Failed(_)
        ));
    }

    crate::windows_unix_omission!(
        what_is_published_over_the_channel_reaches_the_window_and_no_file_is_written,
        "unix-only: requires Unix-domain socket transport from producer to window inbox"
    );
    /// The whole of what this delivery promises, end to end: a producer publishes over the channel
    /// and the window is handed the document, with **no file written anywhere**.
    #[cfg(not(windows))]
    #[test]
    fn what_is_published_over_the_channel_reaches_the_window_and_no_file_is_written() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(publication("flow", "{\"lines\":[\"building\"]}").as_bytes())
            .expect("publish");

        let delivery = pane.next_delivery();
        let What::Publish { source, panel } = delivery.what else {
            panic!("the window was handed something else");
        };
        assert_eq!(source, "flow");
        assert_eq!(panel.lines[0].text, "building");
        assert!(
            !pane.dir.path().join(panel_contract::PANEL_FILE).exists(),
            "publishing over the channel wrote the file"
        );
    }

    /// **A full queue refuses the publication instead of growing without limit.** The window does
    /// not drain while it is minimised or occluded, so a producer parked against it would otherwise
    /// pile up one document per connection per timeout — this is the ceiling the queue is bounded
    /// for.
    ///
    /// **The refusal is reached through the ordinary door and not with a test-only capacity.** The
    /// queue is filled to its bound with plain `try_send`s — a buffered send does not wait — and
    /// then `publish` is called directly, which is the same function a real connection reaches.
    /// Driving eight connections through the socket would cost eight `ANSWER_DEADLINE`s instead.
    #[test]
    fn a_publication_is_refused_when_the_window_is_not_draining() {
        let (to_the_window, _inbox) = sync_channel::<Delivery>(1);
        let (answering, _unheard) = sync_channel::<Answer>(1);
        to_the_window
            .try_send(Delivery {
                connection: 0,
                what: What::Closed,
                origin: PublicationOrigin::Unknown,
                answer: answering,
                #[cfg(windows)]
                release: None,
            })
            .expect("fill the queue");

        let panel = panel_contract::parse_document("{\"lines\":[]}").expect("a panel");
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        let reply = publish(
            panel,
            "flow".to_owned(),
            1,
            None,
            PublicationOrigin::Unknown,
            &to_the_window,
            &wake,
        );

        assert!(
            matches!(&reply, Reply::Failed(why) if why.contains("not draining")),
            "a full queue did not refuse the publication: {reply:?}"
        );
    }

    crate::windows_unix_omission!(
        a_document_is_read_while_the_window_queue_is_full_and_nobody_is_woken,
        "unix-only: requires Unix-domain socket transport for panel_get while the inbox is full"
    );
    /// A read is available precisely when the bounded write queue cannot make progress.
    #[cfg(not(windows))]
    #[test]
    fn a_document_is_read_while_the_window_queue_is_full_and_nobody_is_woken() {
        let dir = PanelDir::create().expect("create the panel directory");
        let (sender, inbox) = sync_channel::<Delivery>(1);
        let (answering, _unheard) = sync_channel::<Answer>(1);
        sender
            .try_send(Delivery {
                connection: 7,
                what: What::Closed,
                origin: PublicationOrigin::Unknown,
                answer: answering,
                #[cfg(windows)]
                release: None,
            })
            .expect("fill the window queue");
        let woken = Arc::new(AtomicUsize::new(0));
        let counting = Arc::clone(&woken);
        let _channel = Channel::open_with_reader(
            dir.path(),
            dir.id(),
            sender,
            Arc::new(|| Ok(r#"{"lines":[]}"#.to_owned())),
            Arc::new(move || {
                counting.fetch_add(1, Ordering::Relaxed);
            }),
        )
        .expect("open the channel");
        let mut client = endpoint::connect(dir.path(), dir.id()).expect("connect to the pane");

        client
            .write_all(b"{\"tool\":\"panel_get\"}\n")
            .expect("ask for the document");

        assert_eq!(
            read_reply(&mut client),
            r#"{"ok":true,"document":{"lines":[]}}"#
        );
        assert!(
            matches!(
                inbox.try_recv().expect("the queued write remains").what,
                What::Closed
            ),
            "reading drained the window queue"
        );
        assert_eq!(woken.load(Ordering::Relaxed), 0, "reading woke the window");
    }

    crate::windows_unix_omission!(
        one_read_is_answered_after_the_pane_closes_and_no_more,
        "unix-only: requires Unix-domain socket transport and close-time buffered request semantics"
    );
    /// **The closing-read exception, through the connection's own loop and not only its
    /// predicate.** Three reads arrive in one write — on Linux a write this small is taken by one
    /// read, which is what lets the socket close with nothing left unread and the last reply be a
    /// clean end instead of a reset. The pane closes while the first is being answered. The second
    /// is answered once, here with the refusal a closed pane gives; the third, another read, is not,
    /// because the exception admits one and no more.
    #[cfg(not(windows))]
    #[test]
    fn one_read_is_answered_after_the_pane_closes_and_no_more() {
        use std::sync::Mutex;
        use std::sync::atomic::AtomicBool;

        let dir = PanelDir::create().expect("create the panel directory");
        let (sender, _inbox) = sync_channel::<Delivery>(8);
        let (entered, first_read_began) = sync_channel::<()>(1);
        let (go, resume) = sync_channel::<()>(1);
        let resume = Mutex::new(resume);
        let answered_once = AtomicBool::new(false);
        let channel = Channel::open_with_reader(
            dir.path(),
            dir.id(),
            sender,
            Arc::new(move || {
                if answered_once.swap(true, Ordering::Relaxed) {
                    return Err("this pane is gone".to_owned());
                }
                // The first read parks until the test has closed the pane under it.
                let _ = entered.send(());
                let _ = resume
                    .lock()
                    .expect("the gate")
                    .recv_timeout(Duration::from_secs(5));
                Ok(r#"{"lines":[]}"#.to_owned())
            }),
            Arc::new(|| {}),
        )
        .expect("open the channel");
        let mut client = endpoint::connect(dir.path(), dir.id()).expect("connect to the pane");
        // So the last look can tell the connection ending from the connection going silent, within
        // a deadline and without hanging the suite.
        client
            .set_recv_timeout(Some(Duration::from_millis(100)))
            .expect("a deadline on the client");

        client
            .write_all(
                b"{\"tool\":\"panel_get\"}\n{\"tool\":\"panel_get\"}\n{\"tool\":\"panel_get\"}\n",
            )
            .expect("send the three reads");
        first_read_began
            .recv_timeout(Duration::from_secs(5))
            .expect("the first read reached the pane");
        drop(channel);
        go.send(()).expect("let the first read finish");

        assert_eq!(
            read_reply(&mut client),
            r#"{"ok":true,"document":{"lines":[]}}"#
        );
        assert_eq!(
            read_reply(&mut client),
            r#"{"ok":false,"error":"this pane is gone"}"#,
            "the one read admitted after the pane closed lost its reply"
        );
        // **The end of the connection itself, not the absence of a reply**: silence that outlasts
        // the deadline would read as "" through `read_reply`, and a connection left open is exactly
        // the defect this look has to catch.
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut byte = [0_u8; 1];
        let how_it_ended = loop {
            match client.read(&mut byte) {
                Ok(0) => break "ended",
                Ok(_) => break "a second read after the close was served",
                Err(failure) if failure.kind() == io::ErrorKind::WouldBlock => {
                    if Instant::now() >= deadline {
                        break "the connection stayed open after the pane closed";
                    }
                }
                Err(_) => break "the connection was reset instead of ending",
            }
        };
        assert_eq!(how_it_ended, "ended");
    }

    #[test]
    fn shutdown_admits_one_buffered_document_read_and_no_more() {
        let read = Incoming::Request(Request::PanelGet);
        let write = Incoming::Request(Request::PanelSet {
            source: "test".to_owned(),
            document: r#"{"lines":[]}"#.to_owned(),
        });

        assert!(is_the_one_closing_read(&read, false));
        assert!(!is_the_one_closing_read(&read, true));
        assert!(!is_the_one_closing_read(&write, false));
    }

    crate::windows_unix_omission!(
        the_original_channel_api_still_hands_panel_get_to_its_owner,
        "unix-only: requires Unix-domain socket transport for the legacy Channel API"
    );
    /// The original Rust constructor and delivery variants remain a source-compatible fallback.
    #[cfg(not(windows))]
    #[test]
    fn the_original_channel_api_still_hands_panel_get_to_its_owner() {
        let dir = PanelDir::create().expect("create the panel directory");
        let (sender, inbox) = sync_channel(1);
        let _channel = Channel::open(dir.path(), dir.id(), sender, Arc::new(|| {}))
            .expect("open through the original API");
        let mut client = endpoint::connect(dir.path(), dir.id()).expect("connect to the pane");

        client
            .write_all(b"{\"tool\":\"panel_get\"}\n")
            .expect("ask for the document");
        let delivery = inbox
            .recv_timeout(Duration::from_secs(1))
            .expect("the owner receives the old delivery");
        assert!(matches!(delivery.what, What::Get));
        delivery
            .answer
            .send(Answer::Document(r#"{"lines":["compatible"]}"#.to_owned()))
            .expect("answer through the old variant");

        assert_eq!(
            read_reply(&mut client),
            r#"{"ok":true,"document":{"lines":["compatible"]}}"#
        );
    }

    crate::windows_unix_omission!(
        the_window_s_answer_is_what_the_caller_reads,
        "unix-only: requires Unix-domain socket transport for window replies"
    );
    /// The window's answer is what the caller reads, and the two refusals are told apart. Without
    /// this the channel could answer `ok` to everything and every test above would still pass.
    #[cfg(not(windows))]
    #[test]
    fn the_window_s_answer_is_what_the_caller_reads() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(publication("flow", "{\"lines\":[]}").as_bytes())
            .expect("publish");
        pane.next_delivery()
            .answer
            .send(Answer::Taken)
            .expect("answer");
        assert_eq!(read_reply(&mut client), "{\"ok\":true}");

        client
            .write_all(publication("ci", "{\"lines\":[]}").as_bytes())
            .expect("publish again");
        pane.next_delivery()
            .answer
            .send(Answer::Refused("held by \"flow\"".to_owned()))
            .expect("answer");
        assert_eq!(
            read_reply(&mut client),
            "{\"ok\":false,\"error\":\"held by \\\"flow\\\"\"}"
        );
    }

    crate::windows_unix_omission!(
        a_taken_publication_names_what_it_dropped_and_a_refused_one_does_not,
        "unix-only: requires Unix-domain socket transport for publication and refusal replies"
    );
    /// **What fell away reaches the producer on a taken reply and on no other**, and the window is
    /// handed the same panel it always was. Through the socket, because the note is read on the
    /// connection's thread and attached after the window answers — a test of the helper alone would
    /// pass with nothing calling it.
    #[cfg(not(windows))]
    #[test]
    fn a_taken_publication_names_what_it_dropped_and_a_refused_one_does_not() {
        let pane = a_pane();
        let mut client = pane.connect();
        let lossy = r#"{"lines":[{"text":"one","mark":"doing"},"two"]}"#;

        client
            .write_all(publication("flow", lossy).as_bytes())
            .expect("publish");
        let delivery = pane.next_delivery();
        let What::Publish { panel, .. } = &delivery.what else {
            panic!("the window was handed something else");
        };
        assert_eq!(
            panel,
            &panel_contract::parse_document(lossy).expect("a panel")
        );
        delivery.answer.send(Answer::Taken).expect("answer");
        assert_eq!(
            read_reply(&mut client),
            r#"{"ok":true,"dropped":"1 line carries an unknown mark \"doing\""}"#
        );

        client
            .write_all(publication("ci", lossy).as_bytes())
            .expect("publish again");
        pane.next_delivery()
            .answer
            .send(Answer::Refused("held by \"flow\"".to_owned()))
            .expect("answer");
        assert_eq!(
            read_reply(&mut client),
            "{\"ok\":false,\"error\":\"held by \\\"flow\\\"\"}"
        );
    }

    crate::windows_unix_omission!(
        a_taken_patch_names_what_its_lines_dropped_and_a_refused_one_does_not,
        "unix-only: requires Unix-domain socket transport for patch delivery and refusal replies"
    );
    #[cfg(not(windows))]
    #[test]
    fn a_taken_patch_names_what_its_lines_dropped_and_a_refused_one_does_not() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(
                b"{\"tool\":\"panel_patch\",\"ops\":[{\"op\":\"last\",\"line\":{\"text\":\"x\",\"style\":\"bold\"}}]}\n",
            )
            .expect("patch");
        let delivery = pane.next_delivery();
        assert!(matches!(delivery.what, What::Patch { .. }));
        delivery.answer.send(Answer::Taken).expect("answer");

        assert_eq!(
            read_reply(&mut client),
            r#"{"ok":true,"dropped":"1 line carries an unknown style \"bold\""}"#
        );

        client
            .write_all(
                b"{\"tool\":\"panel_patch\",\"ops\":[{\"op\":\"last\",\"line\":{\"text\":\"y\",\"mark\":\"wip\"}}]}\n",
            )
            .expect("patch again");
        pane.next_delivery()
            .answer
            .send(Answer::Refused("held by \"flow\"".to_owned()))
            .expect("answer");
        assert_eq!(
            read_reply(&mut client),
            "{\"ok\":false,\"error\":\"held by \\\"flow\\\"\"}",
            "a refused patch said what its lines would have lost"
        );
    }

    crate::windows_unix_omission!(
        two_connections_are_heard_at_the_same_time,
        "unix-only: requires concurrent Unix-domain socket connections"
    );
    /// Two connections at once, which is what the holder rule needs to exist at all: served
    /// serially, the second caller could never be heard and the refusal could never happen.
    #[cfg(not(windows))]
    #[test]
    fn two_connections_are_heard_at_the_same_time() {
        let pane = a_pane();
        let mut first = pane.connect();
        let mut second = pane.connect();

        first
            .write_all(publication("flow", "{\"lines\":[]}").as_bytes())
            .expect("the first publishes");
        second
            .write_all(publication("ci", "{\"lines\":[]}").as_bytes())
            .expect("the second publishes");

        let one = pane.next_delivery();
        let other = pane.next_delivery();
        assert_ne!(
            one.connection, other.connection,
            "both arrived on one connection"
        );
    }

    crate::windows_unix_omission!(
        a_connection_that_dies_releases_what_it_held,
        "unix-only: requires Unix-domain socket peer-disconnect handling"
    );
    /// **The release is what stops a crashed agent freezing its pane's panel for ever.** It is
    /// asserted on the closing of the socket and not on a tidy goodbye, because a crash does not
    /// send one.
    #[cfg(not(windows))]
    #[test]
    fn a_connection_that_dies_releases_what_it_held() {
        let pane = a_pane();
        let mut client = pane.connect();
        client
            .write_all(publication("flow", "{\"lines\":[]}").as_bytes())
            .expect("publish");
        let published = pane.next_delivery();
        let _ = published.answer.send(Answer::Taken);

        drop(client);

        let closing = pane.next_delivery();
        assert!(matches!(closing.what, What::Closed));
        assert_eq!(closing.connection, published.connection);
    }

    crate::windows_unix_omission!(
        closing_the_pane_ends_every_thread_it_had,
        "unix-only: requires Unix-domain socket acceptor and shutdown lifecycle"
    );
    /// **A pane that closes takes its threads with it.** Asserted by watching them end, because
    /// «the flag was raised» is exactly the claim that was true of the pseudoterminal's reader while
    /// it hung the window for a month (**D32**).
    #[cfg(not(windows))]
    #[test]
    fn closing_the_pane_ends_every_thread_it_had() {
        let mut pane = a_pane();
        let _first = pane.connect();
        let _second = pane.connect();
        let channel = pane.channel.as_ref().expect("the channel is open");
        let deadline = Instant::now() + Duration::from_secs(5);
        while channel.alive() < 3 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(channel.alive(), 3, "acceptor and two connections");
        let watching = Arc::clone(&channel.alive);

        pane.channel = None;

        let deadline = Instant::now() + Duration::from_secs(5);
        while watching.load(Ordering::Relaxed) > 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            watching.load(Ordering::Relaxed),
            0,
            "threads outlived their pane"
        );
    }

    crate::windows_unix_omission!(
        closing_after_the_endpoint_path_is_removed_still_ends_the_acceptor,
        "unix-only: requires Unix socket endpoint removal while the acceptor is active"
    );
    /// The endpoint's path is an address, not the acceptor's lifetime. A pane removes that path as
    /// part of closing, and the channel must still be able to stop the listener it already owns.
    #[cfg(not(windows))]
    #[test]
    fn closing_after_the_endpoint_path_is_removed_still_ends_the_acceptor() {
        let mut pane = a_pane();
        let _client = pane.connect();
        let watching = Arc::clone(&pane.channel.as_ref().expect("the channel is open").alive);
        let deadline = Instant::now() + Duration::from_millis(500);
        while watching.load(Ordering::Relaxed) < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            watching.load(Ordering::Relaxed),
            2,
            "the acceptor and client"
        );

        let (closed, did_close) = sync_channel(1);
        let channel = pane.channel.take();
        std::thread::spawn(move || {
            drop(pane.dir);
            drop(channel);
            let _ = closed.send(());
        });
        did_close
            .recv_timeout(Duration::from_millis(500))
            .expect("closing the channel itself did not return within 500 ms");

        let deadline = Instant::now() + Duration::from_millis(500);
        while watching.load(Ordering::Relaxed) > 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            watching.load(Ordering::Relaxed),
            0,
            "removing the endpoint path before dropping the channel left its acceptor alive"
        );
    }

    crate::windows_unix_omission!(
        a_document_that_is_not_a_panel_never_reaches_the_window,
        "unix-only: requires Unix-domain socket request parsing and refusal delivery"
    );
    /// A document that is not a panel is refused **without reaching the window**: tolerance is per
    /// field inside a document, never per document.
    #[cfg(not(windows))]
    #[test]
    fn a_document_that_is_not_a_panel_never_reaches_the_window() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(publication("flow", "{\"no\":\"lines\"}").as_bytes())
            .expect("publish");
        let reply = read_reply(&mut client);

        assert!(reply.contains("\"ok\":false"), "{reply}");
        assert!(
            pane.inbox.try_recv().is_err(),
            "an invalid document reached the window"
        );
    }

    crate::windows_unix_omission!(
        an_unknown_tool_is_refused_by_name_and_the_connection_lives_on,
        "unix-only: requires Unix-domain socket request routing and replies"
    );
    /// The verbs of the frozen format that nobody serves are refused by name without reaching the
    /// window, and the connection survives to be used for what it does serve.
    #[cfg(not(windows))]
    #[test]
    fn an_unknown_tool_is_refused_by_name_and_the_connection_lives_on() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(b"{\"tool\":\"panel_dance\"}\n")
            .expect("ask for something nobody serves");
        let refusal = read_reply(&mut client);
        assert!(refusal.contains("panel_dance"), "{refusal}");

        client
            .write_all(publication("flow", "{\"lines\":[]}").as_bytes())
            .expect("publish afterwards");
        assert!(matches!(pane.next_delivery().what, What::Publish { .. }));
    }

    crate::windows_unix_omission!(
        the_split_verbs_travel_to_the_window_and_its_answer_returns,
        "unix-only: requires Unix-domain socket split-request delivery and replies"
    );
    /// **The three `split_*` verbs travel to the window and its answer comes back to the caller.**
    /// The window here is the test: it takes each delivery, checks what it was asked, and answers —
    /// which is what pins that these no longer take the refusal path of an unknown tool, and that
    /// each verb's reply shape is the one the wire declared.
    #[cfg(not(windows))]
    #[test]
    fn the_split_verbs_travel_to_the_window_and_its_answer_returns() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(b"{\"tool\":\"split_open\",\"side\":\"right\"}\n")
            .expect("ask for a split");
        let delivery = pane.next_delivery();
        let What::Open {
            side,
            program,
            args,
        } = delivery.what
        else {
            panic!("the window was not asked to open: {:?}", delivery.what);
        };
        assert_eq!(side, Side::Right);
        assert_eq!(program, None, "a program nobody named was invented");
        assert!(args.is_empty());
        delivery
            .answer
            .send(Answer::Opened(Some("h-1".to_owned())))
            .expect("answer the open");
        assert_eq!(read_reply(&mut client), "{\"ok\":true,\"pane\":\"h-1\"}");

        client
            .write_all(b"{\"tool\":\"split_read\",\"pane\":\"h-1\",\"scrollback\":true}\n")
            .expect("read it");
        let delivery = pane.next_delivery();
        let What::Read {
            pane: handle,
            scrollback,
        } = delivery.what
        else {
            panic!("the window was not asked to read: {:?}", delivery.what);
        };
        assert_eq!(handle, "h-1");
        assert!(scrollback, "the scrollback flag did not travel");
        delivery
            .answer
            .send(Answer::Text("hello".to_owned()))
            .expect("answer the read");
        assert_eq!(read_reply(&mut client), "{\"ok\":true,\"text\":\"hello\"}");

        client
            .write_all(b"{\"tool\":\"split_close\",\"pane\":\"h-1\"}\n")
            .expect("close it");
        let delivery = pane.next_delivery();
        assert!(
            matches!(delivery.what, What::Close { .. }),
            "the window was not asked to close: {:?}",
            delivery.what
        );
        delivery
            .answer
            .send(Answer::Taken)
            .expect("answer the close");
        assert_eq!(read_reply(&mut client), "{\"ok\":true}");
    }

    crate::windows_unix_omission!(
        plan_verbs_parse_off_the_frame_and_forward_project_scope_operations,
        "unix-only: requires Unix-domain socket plan-request delivery and replies"
    );
    #[cfg(not(windows))]
    #[test]
    fn plan_verbs_parse_off_the_frame_and_forward_project_scope_operations() {
        let pane = a_pane();
        let mut client = pane.connect();
        client.write_all(b"{\"tool\":\"plan_set\",\"repo\":\"/ignored\",\"document\":{\"title\":\"Roadmap\",\"milestones\":[{\"title\":\"M1\",\"items\":[{\"text\":\"work\",\"mark\":\"info\"}]}]}}\n").unwrap();
        let delivery = pane.next_delivery();
        let What::PlanSet {
            document,
            plan,
            dropped,
        } = delivery.what
        else {
            panic!(
                "the window was not asked to publish a plan: {:?}",
                delivery.what
            );
        };
        assert!(document.contains("\"mark\":\"info\""));
        assert_eq!(plan.title.as_deref(), Some("Roadmap"));
        let dropped_note = dropped.sentence().unwrap();
        assert!(dropped_note.contains("info"));
        delivery
            .answer
            .send(Answer::Text(format!("published for Demo; {dropped_note}")))
            .unwrap();
        let reply = read_reply(&mut client);
        assert!(reply.contains("published for Demo"), "{reply}");
        assert!(
            reply.contains("info"),
            "dropped mark was not reported: {reply}"
        );

        client
            .write_all(b"{\"tool\":\"plan_get\",\"repo\":\"/ignored\"}\n")
            .unwrap();
        let delivery = pane.next_delivery();
        assert!(matches!(delivery.what, What::PlanGet));
        delivery
            .answer
            .send(Answer::Document("{\"title\":\"Roadmap\"}".into()))
            .unwrap();
        assert_eq!(
            read_reply(&mut client),
            "{\"ok\":true,\"document\":{\"title\":\"Roadmap\"}}"
        );

        client.write_all(b"{\"tool\":\"plan_retire\"}\n").unwrap();
        let delivery = pane.next_delivery();
        assert!(matches!(delivery.what, What::PlanRetire));
        delivery
            .answer
            .send(Answer::Text("retired for Demo".into()))
            .unwrap();
        assert!(read_reply(&mut client).contains("retired for Demo"));
    }

    crate::windows_unix_omission!(
        retirement_travels_to_the_window_and_its_counts_return,
        "unix-only: requires Unix-domain socket retirement delivery and replies"
    );
    /// Retirement keeps the connection identity and returns the window's exact outcome counts.
    #[cfg(not(windows))]
    #[test]
    fn retirement_travels_to_the_window_and_its_counts_return() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(b"{\"tool\":\"panel_retire\"}\n")
            .expect("retire");
        let delivery = pane.next_delivery();
        assert!(matches!(delivery.what, What::Retire));
        delivery
            .answer
            .send(Answer::Retired {
                closed: 3,
                preserved: 1,
            })
            .expect("answer retirement");

        assert_eq!(
            read_reply(&mut client),
            "{\"ok\":true,\"closed\":3,\"preserved\":1}"
        );
    }

    crate::windows_unix_omission!(
        a_patch_travels_to_the_pane_with_its_ops_already_read,
        "unix-only: requires Unix-domain socket patch delivery and replies"
    );
    /// **A patch is the pane's, like a publication and unlike the three verbs above**, and its ops
    /// reach it already read.
    ///
    /// The window here is the test: it takes the delivery, checks what it was handed, and answers.
    /// That is what pins that this verb no longer falls to the unknown-tool refusal, that what
    /// travels is the read op list and not the text it arrived as, and that an empty `ok` is the
    /// shape the wire declared for it — a reply wanting any other shape turns the pane's answer into
    /// a refusal the producer cannot act on.
    #[cfg(not(windows))]
    #[test]
    fn a_patch_travels_to_the_pane_with_its_ops_already_read() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(
                b"{\"tool\":\"panel_patch\",\"ops\":[{\"op\":\"delete\",\"key\":\"mr-1\"},\
                  {\"op\":\"set\",\"field\":\"attention\",\"value\":\"done\"}]}\n",
            )
            .expect("ask for a patch");

        let delivery = pane.next_delivery();
        let What::Patch { ops } = delivery.what else {
            panic!("the pane was not asked to patch: {:?}", delivery.what);
        };
        assert_eq!(
            ops.ops(),
            [
                panel_contract::Op::Delete {
                    key: "mr-1".to_owned()
                },
                panel_contract::Op::Set(panel_contract::Scalar::Attention(Some(
                    panel_contract::Attention::Done
                ))),
            ]
        );

        delivery
            .answer
            .send(Answer::Taken)
            .expect("answer the patch");
        assert_eq!(read_reply(&mut client), "{\"ok\":true}");
    }

    crate::windows_unix_omission!(
        a_mismatched_answer_is_refused_rather_than_reshaped,
        "unix-only: requires Unix-domain socket request/reply identity checks"
    );
    /// **A window that answers the wrong shape is refused rather than handed over as a success**, and
    /// only the shape's name travels: a `Taken` reaching a read would otherwise come back as
    /// `{"ok":true}` carrying no text — the silent failure this crate's reply path exists to avoid —
    /// and a read reaching a close would echo a console's screen into an error line.
    #[cfg(not(windows))]
    #[test]
    fn a_mismatched_answer_is_refused_rather_than_reshaped() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(b"{\"tool\":\"split_read\",\"pane\":\"h-1\"}\n")
            .expect("read it");
        let delivery = pane.next_delivery();
        delivery.answer.send(Answer::Taken).expect("answer wrongly");
        let refusal = read_reply(&mut client);

        assert!(
            refusal.contains("answered a taken"),
            "a mismatched answer was not refused: {refusal}"
        );
        assert!(
            !refusal.contains("ok\":true"),
            "the mismatched answer was handed over as a success: {refusal}"
        );
    }

    crate::windows_unix_omission!(
        publishing_wakes_the_window,
        "unix-only: requires Unix-domain socket publication and window wakeup"
    );
    /// The window is told there is something to pick up. Without it a publication would sit in the
    /// inbox until something else happened to wake the window — which, in a window at rest, is
    /// never.
    #[cfg(not(windows))]
    #[test]
    fn publishing_wakes_the_window() {
        let pane = a_pane();
        let mut client = pane.connect();

        client
            .write_all(publication("flow", "{\"lines\":[]}").as_bytes())
            .expect("publish");
        let _ = pane.next_delivery();

        let deadline = Instant::now() + Duration::from_secs(5);
        while pane.woken.load(Ordering::Relaxed) == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(pane.woken.load(Ordering::Relaxed) > 0, "nobody was woken");
    }

    crate::windows_unix_omission!(
        a_pane_serves_as_many_connections_as_it_serves_and_no_more,
        "unix-only: requires Unix-domain socket multi-connection routing"
    );
    /// **A client looping on `connect` does not make unbounded threads inside the window.** The
    /// assertion is on the thread count and not only on the refusal: a cap that answered «no» and
    /// spawned anyway would pass a test that only read the reply.
    #[cfg(not(windows))]
    #[test]
    fn a_pane_serves_as_many_connections_as_it_serves_and_no_more() {
        let pane = a_pane();
        let channel = pane.channel.as_ref().expect("the channel is open");
        let mut held = Vec::new();

        for _ in 0..MAX_CONNECTIONS {
            held.push(pane.connect());
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        while channel.alive() < MAX_CONNECTIONS + 1 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            channel.alive(),
            MAX_CONNECTIONS + 1,
            "acceptor and its eight"
        );

        let mut over = pane.connect();
        let refusal = read_reply(&mut over);

        assert!(refusal.contains("\"ok\":false"), "{refusal}");
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(
            channel.alive(),
            MAX_CONNECTIONS + 1,
            "the refused connection got a thread anyway"
        );
    }
}

#[cfg(test)]
#[cfg(windows)]
#[path = "listener/windows_peer_tests.rs"]
mod windows_peer_tests;

#[cfg(test)]
#[cfg(windows)]
mod windows_lifecycle_tests {
    use super::*;
    use panel_contract::PanelDir;
    use std::sync::mpsc::Receiver;
    use std::time::Instant;

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn connect(dir: &Path, id: &str) -> io::Result<Stream> {
        endpoint::connect_authenticated(dir, id, std::process::id())
    }

    struct Pane {
        dir: PanelDir,
        channel: Option<Channel>,
        inbox: Receiver<Delivery>,
        sender: SyncSender<Delivery>,
        releases: crate::windows_services::ReleaseRegistry,
        document: crate::windows_services::DocumentReader,
        _window: crate::windows_services::tests::TestWindow,
    }

    fn pane(capacity: usize) -> Pane {
        pane_with_hooks(capacity, None)
    }

    fn pane_with_hooks(capacity: usize, hooks: Option<Arc<TestHooks>>) -> Pane {
        let dir = PanelDir::create().unwrap();
        let (sender, inbox) = sync_channel(capacity);
        let window = crate::windows_services::tests::test_message_window();
        let (services, _document, _plan) =
            crate::windows_services::WindowsServices::new(window.hwnd()).unwrap();
        let releases = services.release_registry();
        let document = services.document.clone();
        let sender_copy = sender.clone();
        let channel = match hooks {
            Some(hooks) => {
                Channel::open_windows_with_test_hooks(dir.path(), dir.id(), sender, services, hooks)
                    .unwrap()
            }
            None => Channel::open_windows(dir.path(), dir.id(), sender, services).unwrap(),
        };
        Pane {
            dir,
            channel: Some(channel),
            inbox,
            sender: sender_copy,
            releases,
            document,
            _window: window,
        }
    }

    fn request(stream: &mut Stream, request: &str) {
        stream.write_all(request.as_bytes()).unwrap();
    }

    fn line(stream: &mut Stream) -> String {
        let mut bytes = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            match stream.read(&mut byte) {
                Ok(0) => break,
                Ok(_) if byte[0] == b'\n' => break,
                Ok(_) => bytes.push(byte[0]),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => std::thread::yield_now(),
                Err(error) => panic!("read response failed: {error}"),
            }
        }
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn held_snapshot_returns_busy_and_drop_joins_idle_worker() {
        let _serial = TEST_LOCK.lock().unwrap();
        let mut pane = pane(4);
        let _held = pane.document.lock_for_test();
        let mut client = connect(pane.dir.path(), pane.dir.id()).unwrap();
        request(&mut client, "{\"tool\":\"panel_get\"}\n");
        let reply = line(&mut client);
        assert!(reply.contains("snapshot is busy"), "{reply}");
        let alive = Arc::clone(&pane.channel.as_ref().unwrap().alive);
        let started = Instant::now();
        drop(pane.channel.take());
        assert!(started.elapsed() < ANSWER_DEADLINE + crate::wire::REPLY_DEADLINE + RECV_TIMEOUT);
        assert_eq!(
            alive.load(Ordering::Acquire),
            0,
            "drop returned with a worker alive"
        );
    }

    #[test]
    fn full_inbox_keeps_close_pending_until_delivery_completes() {
        let _serial = TEST_LOCK.lock().unwrap();
        let mut pane = pane(1);
        let mut client = connect(pane.dir.path(), pane.dir.id()).unwrap();
        request(
            &mut client,
            "{\"tool\":\"panel_set\",\"source\":\"test\",\"document\":{\"lines\":[]}}\n",
        );
        let mut delivery = pane.inbox.recv_timeout(Duration::from_secs(2)).unwrap();
        let id = delivery.connection;
        delivery.answer.send(Answer::Taken).unwrap();
        let _ = line(&mut client);
        let (answer, _) = sync_channel(1);
        pane.sender
            .try_send(Delivery {
                connection: u64::MAX,
                what: What::Closed,
                origin: PublicationOrigin::Unknown,
                answer,
                release: None,
            })
            .expect("keep the app inbox full during disconnect");
        drop(client);
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if pane.releases.is_closed_pending(id) {
                break;
            }
            std::thread::yield_now();
        }
        assert!(
            pane.releases.is_closed_pending(id),
            "worker did not record close"
        );
        assert!(
            pane.releases.take_closed_ready().is_empty(),
            "close overtook admitted work"
        );
        delivery.complete();
        assert_eq!(pane.releases.take_closed_ready(), vec![id]);
        drop(pane.channel.take());
    }

    #[test]
    fn drop_joins_worker_while_ui_queue_is_not_dispatched() {
        let _serial = TEST_LOCK.lock().unwrap();
        let mut pane = pane(1);
        let alive = Arc::clone(&pane.channel.as_ref().unwrap().alive);
        let mut client = connect(pane.dir.path(), pane.dir.id()).unwrap();
        request(
            &mut client,
            "{\"tool\":\"panel_set\",\"source\":\"test\",\"document\":{\"lines\":[]}}\n",
        );
        let delivery = pane.inbox.recv_timeout(Duration::from_secs(2)).unwrap();
        // Leave the delivery unanswered, matching a UI thread stopped in native dispatch. The
        // finite answer deadline is part of the specified drop envelope.
        let started = Instant::now();
        drop(pane.channel.take());
        assert!(started.elapsed() <= ANSWER_DEADLINE + crate::wire::REPLY_DEADLINE + RECV_TIMEOUT);
        assert_eq!(alive.load(Ordering::Acquire), 0);
        drop(delivery);
        drop(client);
    }

    #[test]
    fn committed_document_and_plan_read_without_ui_dispatch() {
        let _serial = TEST_LOCK.lock().unwrap();
        let dir = PanelDir::create().unwrap();
        let (sender, inbox) = sync_channel(1);
        let window = crate::windows_services::tests::test_message_window();
        let (services, document, plan) =
            crate::windows_services::WindowsServices::new(window.hwnd()).unwrap();
        document
            .publish(r#"{"lines":["committed"]}"#.into())
            .unwrap();
        plan.publish_document(r#"{"plans":[]}"#.into()).unwrap();
        let channel = Channel::open_windows(dir.path(), dir.id(), sender, services).unwrap();
        let mut client = connect(dir.path(), dir.id()).unwrap();
        request(&mut client, "{\"tool\":\"panel_get\"}\n");
        assert!(line(&mut client).contains("committed"));
        request(&mut client, "{\"tool\":\"plan_get\"}\n");
        assert!(line(&mut client).contains("plans"));
        assert!(
            inbox.try_recv().is_err(),
            "snapshot reads entered the UI inbox"
        );
        drop(channel);
    }

    #[test]
    fn timed_out_split_delivery_stays_pending_until_late_ui_completion() {
        let _serial = TEST_LOCK.lock().unwrap();
        let mut pane = pane(4);
        let mut client = connect(pane.dir.path(), pane.dir.id()).unwrap();
        request(
            &mut client,
            "{\"tool\":\"split_open\",\"side\":\"right\"}\n",
        );
        let delivery = pane.inbox.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(matches!(delivery.what, What::Open { .. }));
        let id = delivery.connection;
        let mut deferred = vec![delivery];
        let timeout_reply = line(&mut client);
        assert!(timeout_reply.contains("five seconds"), "{timeout_reply}");
        request(&mut client, "{\"tool\":\"split_read\",\"pane\":\"p\"}\n");
        assert!(line(&mut client).contains("not draining"));
        drop(client);
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline && !pane.releases.is_closed_pending(id) {
            std::thread::yield_now();
        }
        assert!(pane.releases.take_closed_ready().is_empty());
        deferred.pop().unwrap().complete();
        assert_eq!(pane.releases.take_closed_ready(), vec![id]);
        drop(pane.channel.take());
    }

    #[test]
    fn stop_racing_connections_returns_with_no_registered_workers() {
        let _serial = TEST_LOCK.lock().unwrap();
        let mut pane = pane(8);
        let alive = Arc::clone(&pane.channel.as_ref().unwrap().alive);
        let start = Arc::new(std::sync::Barrier::new(5));
        let mut connectors = Vec::new();
        for _ in 0..4 {
            let dir = pane.dir.path().to_owned();
            let id = pane.dir.id().to_owned();
            let start = Arc::clone(&start);
            connectors.push(std::thread::spawn(move || {
                let mut stream = connect(&dir, &id).ok();
                start.wait();
                if let Some(stream) = stream.as_mut() {
                    let _ = stream.write_all(b"{\"tool\":\"panel_get\"}");
                }
            }));
        }
        start.wait();
        drop(pane.channel.take());
        for connector in connectors {
            connector.join().unwrap();
        }
        assert_eq!(alive.load(Ordering::Acquire), 0);
    }

    #[test]
    fn stop_waits_for_worker_registration_in_progress() {
        let _serial = TEST_LOCK.lock().unwrap();
        let hooks = Arc::new(TestHooks::default());
        let gate = Arc::new(std::sync::Barrier::new(2));
        *hooks.registration_gate.lock().unwrap() = Some(Arc::clone(&gate));
        let mut pane = pane_with_hooks(2, Some(hooks.clone()));
        let alive = Arc::clone(&pane.channel.as_ref().unwrap().alive);
        let mut client = connect(pane.dir.path(), pane.dir.id()).unwrap();
        request(&mut client, "{\"tool\":\"panel_get\"}\n");
        let deadline = Instant::now() + Duration::from_secs(2);
        while !hooks.registration_entered.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(hooks.registration_entered.load(Ordering::Acquire));
        let channel = pane.channel.take().unwrap();
        let dropping = std::thread::spawn(move || drop(channel));
        // The acceptor is held before its worker handle enters the owned registry. Release it only
        // after Drop has started, proving shutdown joins the in-flight registration path.
        gate.wait();
        dropping.join().unwrap();
        assert_eq!(alive.load(Ordering::Acquire), 0);
    }

    #[test]
    fn panic_and_spawn_failure_paths_still_join_and_close_slots() {
        let _serial = TEST_LOCK.lock().unwrap();
        let acceptor_hooks = Arc::new(TestHooks::default());
        acceptor_hooks.panic_acceptor.store(true, Ordering::Release);
        let mut panicked_acceptor = pane_with_hooks(1, Some(Arc::clone(&acceptor_hooks)));
        let deadline = Instant::now() + Duration::from_secs(2);
        while !acceptor_hooks.acceptor_panicked.load(Ordering::Acquire) && Instant::now() < deadline
        {
            std::thread::yield_now();
        }
        assert!(acceptor_hooks.acceptor_panicked.load(Ordering::Acquire));
        let acceptor_alive = Arc::clone(&panicked_acceptor.channel.as_ref().unwrap().alive);
        drop(panicked_acceptor.channel.take());
        assert_eq!(acceptor_alive.load(Ordering::Acquire), 0);

        let spawn_hooks = Arc::new(TestHooks::default());
        spawn_hooks.fail_worker_spawn.store(true, Ordering::Release);
        let mut spawn_failed = pane_with_hooks(1, Some(spawn_hooks));
        let mut client = connect(spawn_failed.dir.path(), spawn_failed.dir.id()).unwrap();
        request(&mut client, "{\"tool\":\"panel_get\"}\n");
        assert!(line(&mut client).contains("could not serve the connection"));
        let spawned_alive = Arc::clone(&spawn_failed.channel.as_ref().unwrap().alive);
        drop(spawn_failed.channel.take());
        assert_eq!(spawned_alive.load(Ordering::Acquire), 0);

        let worker_hooks = Arc::new(TestHooks::default());
        worker_hooks.panic_worker.store(true, Ordering::Release);
        let mut panicked_worker = pane_with_hooks(1, Some(Arc::clone(&worker_hooks)));
        let worker_alive = Arc::clone(&panicked_worker.channel.as_ref().unwrap().alive);
        let mut client = connect(panicked_worker.dir.path(), panicked_worker.dir.id()).unwrap();
        request(&mut client, "{\"tool\":\"panel_get\"}\n");
        let deadline = Instant::now() + Duration::from_secs(2);
        while !worker_hooks.worker_panicked.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::yield_now();
        }
        assert!(worker_hooks.worker_panicked.load(Ordering::Acquire));
        drop(panicked_worker.channel.take());
        assert_eq!(worker_alive.load(Ordering::Acquire), 0);
    }
}
