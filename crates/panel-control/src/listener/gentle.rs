//! Private lease requests reuse the authenticated endpoint and bounded UI inbox.
use super::*;
use crate::gentle::{Reason, Request as GentleRequest, lease::Lease};
use serde_json::{Value, json};
use std::sync::atomic::AtomicBool;

pub(super) fn serve(
    stream: &mut Stream,
    bytes: Result<Vec<u8>, String>,
    connection: Connection,
    authenticated: bool,
    lease: &Lease,
    sender: &SyncSender<Delivery>,
    wake: &Arc<dyn Fn() + Send + Sync>,
) -> io::Result<bool> {
    let result = if !authenticated {
        Err("Gentle peer is unavailable".into())
    } else {
        bytes.and_then(|b| GentleRequest::parse(&b))
    };
    let reply = match result {
        Ok(GentleRequest::Attach { token, session, .. }) => lease.attach(connection, &token, &session).map(|a| json!({"ok":true,"generation":a.generation,"next_token":a.next_token,"watch_token":a.watch_token})),
        Ok(GentleRequest::Update { generation, sequence, outcome, document, .. }) => {
            let result = lease.admit(connection, &generation, sequence, outcome).and_then(|permit| {
                let panel = document.map(|d| panel_contract::parse_document(d.get()).map_err(|_| "invalid Gentle document".to_owned())).transpose()?;
                let _lifetime = Lifetime::start(stream, lease, connection).map_err(|_| "Gentle publisher lifetime unavailable".to_owned())?;
                let (answer, receive) = sync_channel(1);
                let delivery = Delivery { connection, what: What::GentleUpdate { permit, panel }, origin: PublicationOrigin::Inside, answer,
                    #[cfg(windows)]
                    release: WINDOWS_RELEASES.with(|current| current.borrow().as_ref().and_then(|registry| registry.admit(connection))),
                };
                sender.try_send(delivery).map_err(|_| "Gentle receiver is unavailable".to_owned())?;
                wake();
                match receive.recv_timeout(Duration::from_millis(1750)) {
                    Ok(Answer::Taken) => Ok(json!({"ok":true,"sequence":sequence})),
                    Ok(Answer::Refused(why)) => Err(why),
                    _ => Err("Gentle update was not acknowledged".into()),
                }
            });
            if result.is_err() { lease.disconnected(connection); }
            result
        }
        Ok(GentleRequest::Watch { watch_token, .. }) => {
            match lease.watch(connection, &watch_token) {
                Ok(receive) => { watch(stream, receive, lease, connection)?; return Ok(true); }
                Err(why) => Err(why),
            }
        }
        Err(why) => Err(why),
    };
    let terminal = reply.is_err();
    write(stream, &reply.unwrap_or_else(failure))?;
    Ok(terminal)
}

fn failure(why: String) -> Value {
    json!({"ok":false,"error":why.chars().take(256).collect::<String>(),"terminal":true})
}
fn write(stream: &mut Stream, reply: &Value) -> io::Result<()> {
    stream.write_all(&crate::session::reply_line(reply.clone()))?;
    stream.flush()
}

fn watch(
    stream: &mut Stream,
    receive: std::sync::mpsc::Receiver<Reason>,
    lease: &Lease,
    connection: Connection,
) -> io::Result<()> {
    // The writer sleeps on revocation; a separate reader observes a dropped helper. Its existing
    // receive deadline bounds teardown after the notification, without a UI timer or repaint.
    let _lifetime = Lifetime::start(stream, lease, connection)?;
    receive
        // Bounded: lease revocation, publisher/watch EOF or pane closure ends this wait.
        .recv()
        .map_err(|_| io::Error::other("Gentle watch ended"))
        .and_then(|reason| {
            write(
                stream,
                &json!({"ok":true,"event":"revoked","reason":reason}),
            )
        })
}

struct Lifetime {
    done: Arc<AtomicBool>,
    observer: Option<std::thread::JoinHandle<()>>,
}
impl Lifetime {
    fn start(stream: &Stream, lease: &Lease, connection: Connection) -> io::Result<Self> {
        let mut reader = stream.try_clone()?;
        let done = Arc::new(AtomicBool::new(false));
        let observer = std::thread::Builder::new()
            .name("Gentle connection lifetime".into())
            .spawn({
                let done = done.clone();
                let lease = lease.clone();
                move || {
                    let mut byte = [0];
                    while !done.load(Ordering::Acquire) {
                        match reader.read(&mut byte) {
                            Err(e)
                                if matches!(
                                    e.kind(),
                                    io::ErrorKind::WouldBlock
                                        | io::ErrorKind::TimedOut
                                        | io::ErrorKind::Interrupted
                                ) =>
                            {
                                continue;
                            }
                            _ => {
                                lease.disconnected(connection);
                                break;
                            }
                        }
                    }
                }
            })?;
        Ok(Self {
            done,
            observer: Some(observer),
        })
    }
}
impl Drop for Lifetime {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        if let Some(observer) = self.observer.take() {
            // Bounded: the stream's 200 ms receive timeout returns to the stop flag set above.
            let _ = observer.join();
        }
    }
}

#[cfg(all(test, unix))]
mod tests;

#[cfg(all(test, windows))]
mod tests {
    crate::windows_unix_omission!(
        native_queued_write_is_refused_after_disable_without_a_document_effect,
        "unix-only: uses Unix socket Channel construction and native peer authentication"
    );
    crate::windows_unix_omission!(
        native_watch_revokes_and_threads_end_after_public_directory_removal,
        "unix-only: exercises Unix socket removal and control-thread teardown"
    );
    crate::windows_unix_omission!(
        native_watch_eof_revokes_its_publisher_successor,
        "unix-only: uses Unix socket Channel construction and native peer authentication"
    );
    crate::windows_unix_omission!(
        publisher_eof_while_update_is_queued_revokes_before_ui_cleanup,
        "unix-only: exercises Unix socket publisher EOF during queued delivery"
    );
}

#[cfg(all(test, windows))]
#[path = "gentle/windows_tests.rs"]
mod windows_tests;
