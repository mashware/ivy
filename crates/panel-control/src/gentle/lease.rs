//! Admission alone cannot authorize an interface mutation queued across a later disable.
use super::{Outcome, Reason};
use crate::Connection;
use std::sync::{Arc, Mutex, mpsc};

#[derive(Clone, Default)]
pub struct Lease(Arc<Mutex<State>>);
#[derive(Default)]
struct State {
    live: Option<Arc<dyn Fn() -> bool + Send + Sync>>,
    phase: Phase,
    observer: Option<mpsc::SyncSender<Reason>>,
    revoked_watch: Option<(String, Reason)>,
}
#[derive(Default)]
enum Phase {
    #[default]
    Revoked,
    Pending(String),
    Attached(Attached),
    Parked {
        token: String,
    },
}
struct Attached {
    connection: Connection,
    _session: String,
    generation: String,
    successor: String,
    watch: Option<String>,
    watch_connection: Option<Connection>,
    admitted: u64,
    committed: u64,
}

pub struct AttachedReply {
    pub generation: String,
    pub next_token: String,
    pub watch_token: String,
}
#[derive(Clone)]
pub struct Permit {
    lease: Lease,
    connection: Connection,
    generation: String,
    sequence: u64,
    outcome: Outcome,
}
impl std::fmt::Debug for Permit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GentlePermit")
    }
}
impl Permit {
    pub fn generation(&self) -> &str {
        &self.generation
    }
    pub fn outcome(&self) -> Outcome {
        self.outcome
    }
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
    pub fn commit<T>(&self, effect: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let mut state = self.lease.0.lock().unwrap_or_else(|e| e.into_inner());
        state.require_live()?;
        let Phase::Attached(current) = &mut state.phase else {
            return Err("Gentle authority revoked".into());
        };
        if current.connection != self.connection
            || current.generation != self.generation
            || self.sequence <= current.committed
        {
            return Err("stale Gentle authority".into());
        }
        let result = effect()?;
        current.committed = self.sequence;
        match self.outcome {
            Outcome::Detach => {
                let token = current.successor.clone();
                state.notify(Reason::Replaced);
                state.phase = Phase::Parked { token };
            }
            Outcome::Snapshot => {}
            _ => {
                state.notify(Reason::Failed);
                state.phase = Phase::Revoked;
            }
        }
        Ok(result)
    }
}

impl Lease {
    pub fn set_lifetime(&self, live: Arc<dyn Fn() -> bool + Send + Sync>) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).live = Some(live);
    }

    #[cfg(test)]
    pub(crate) fn watching(&self) -> bool {
        self.0.lock().unwrap().observer.is_some()
    }
    pub(crate) fn needs_peer(&self) -> bool {
        let state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        !matches!(state.phase, Phase::Revoked) || state.revoked_watch.is_some()
    }
    #[cfg(all(test, unix))]
    pub(crate) fn registered(&self) -> bool {
        !matches!(
            self.0.lock().unwrap_or_else(|e| e.into_inner()).phase,
            Phase::Revoked
        )
    }
    pub fn begin_launch(&self) -> Result<String, String> {
        let token = random()?;
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.notify(Reason::Replaced);
        state.phase = Phase::Pending(token.clone());
        Ok(token)
    }
    pub fn attach(
        &self,
        connection: Connection,
        token: &str,
        session: &str,
    ) -> Result<AttachedReply, String> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.require_live()?;
        if !matches!(&state.phase, Phase::Pending(t) | Phase::Parked { token: t, .. } if t == token)
        {
            return Err("Gentle launch grant refused".into());
        }
        let reply = AttachedReply {
            generation: random()?,
            next_token: random()?,
            watch_token: random()?,
        };
        state.phase = Phase::Attached(Attached {
            connection,
            _session: session.into(),
            generation: reply.generation.clone(),
            successor: reply.next_token.clone(),
            watch: Some(reply.watch_token.clone()),
            watch_connection: None,
            admitted: 0,
            committed: 0,
        });
        Ok(reply)
    }
    pub fn admit(
        &self,
        connection: Connection,
        generation: &str,
        sequence: u64,
        outcome: Outcome,
    ) -> Result<Permit, String> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.require_live()?;
        let Phase::Attached(current) = &mut state.phase else {
            return Err("Gentle authority revoked".into());
        };
        if current.connection != connection
            || current.generation != generation
            || sequence <= current.admitted
            || sequence == 0
            || sequence > super::MAX_SEQUENCE
        {
            return Err("stale Gentle publication".into());
        }
        current.admitted = sequence;
        Ok(Permit {
            lease: self.clone(),
            connection,
            generation: generation.into(),
            sequence,
            outcome,
        })
    }
    pub fn watch(
        &self,
        connection: Connection,
        token: &str,
    ) -> Result<mpsc::Receiver<Reason>, String> {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if state
            .revoked_watch
            .as_ref()
            .is_some_and(|(t, _)| t == token)
        {
            let (_, reason) = state.revoked_watch.take().expect("matched revoked watch");
            let (send, receive) = mpsc::sync_channel(1);
            let _ = send.try_send(reason);
            return Ok(receive);
        }
        state.require_live()?;
        let Phase::Attached(current) = &mut state.phase else {
            return Err("Gentle watch refused".into());
        };
        if current.watch.as_deref() != Some(token) {
            return Err("Gentle watch refused".into());
        }
        current.watch.take();
        current.watch_connection = Some(connection);
        let (send, receive) = mpsc::sync_channel(1);
        state.observer = Some(send);
        Ok(receive)
    }
    pub fn revoke(&self, reason: Reason) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        state.notify(reason);
        state.phase = Phase::Revoked;
    }
    pub fn disconnected(&self, connection: Connection) -> bool {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(&state.phase, Phase::Attached(a) if a.connection == connection || a.watch_connection == Some(connection))
        {
            state.notify(Reason::Failed);
            state.phase = Phase::Revoked;
            true
        } else {
            false
        }
    }
}
impl State {
    fn require_live(&mut self) -> Result<(), String> {
        if self.live.as_ref().is_some_and(|live| !live()) {
            self.notify(Reason::Closed);
            self.phase = Phase::Revoked;
            Err("Gentle console has ended".into())
        } else {
            Ok(())
        }
    }

    fn notify(&mut self, reason: Reason) {
        if let Phase::Attached(current) = &mut self.phase
            && let Some(token) = current.watch.take()
        {
            self.revoked_watch = Some((token, reason));
        }
        if let Some(observer) = self.observer.take() {
            let _ = observer.try_send(reason);
        }
    }
}
fn random() -> Result<String, String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| "could not generate Gentle grant")?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
