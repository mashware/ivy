#![cfg(test)]
//! Native Windows watch waits and joined control-worker teardown; no window dispatch is required.
use super::*;
use crate::Producer;
use std::time::Instant;

fn await_condition(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !ready() {
        assert!(
            Instant::now() < deadline,
            "native Windows watch checkpoint timed out"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn native_watch_journey(close: bool) {
    let window = crate::windows_services::tests::test_message_window();
    let dir = panel_contract::PanelDir::create().unwrap();
    let (sender, inbox) = sync_channel(8);
    let (services, _, _) = crate::WindowsServices::new(window.hwnd()).unwrap();
    let mut channel = Channel::open_windows(dir.path(), dir.id(), sender, services).unwrap();
    let alive = channel.alive.clone();
    let lease = channel.gentle_lease();
    let token = lease.begin_launch().unwrap();
    let mut publisher = Producer::of_server(dir.path(), dir.id(), std::process::id()).unwrap();
    let attach = serde_json::to_vec(
        &json!({"tool":"gentle_attach","v":1,"token":token,"session":"windows-owner"}),
    )
    .unwrap();
    let attached = publisher.gentle_exchange(&attach, false).unwrap();
    assert_eq!(attached["ok"], true);
    let mut observer = Producer::of_server(dir.path(), dir.id(), std::process::id()).unwrap();
    let (sent, received) = sync_channel(1);
    let watch = std::thread::spawn(move || {
        let request = serde_json::to_vec(
            &json!({"tool":"gentle_watch","v":1,"watch_token":attached["watch_token"]}),
        )
        .unwrap();
        sent.send(observer.gentle_exchange(&request, true)).unwrap();
    });
    // Readiness is the receiver's actual one-use subscription, not a sleep after attach.
    await_condition(|| lease.watching());
    assert!(matches!(
        received.try_recv(),
        Err(std::sync::mpsc::TryRecvError::Empty)
    ));
    assert_eq!(
        alive.load(Ordering::Acquire),
        3,
        "one acceptor and two native connection workers"
    );
    let mut disabled_events = 0;
    if close {
        // Production pane ordering: directory removal precedes Channel::shutdown.
        drop(dir);
    } else {
        lease.revoke(Reason::Disabled);
        let event = received
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap();
        assert_eq!(
            event,
            json!({"ok":true,"event":"revoked","reason":"disabled"})
        );
        disabled_events += 1;
    }
    let (stopped, shutdown) = sync_channel(1);
    let stop = std::thread::spawn(move || {
        channel.shutdown();
        stopped.send(()).unwrap();
    });
    if close {
        // Windows cancellation can beat the final notification write; both paths terminate watch.
        if let Ok(event) = received.recv_timeout(Duration::from_secs(2)).unwrap() {
            assert_eq!(event["event"], "revoked");
            assert_eq!(event["reason"], "closed");
        }
    }
    shutdown
        .recv_timeout(Duration::from_secs(3))
        .expect("native shutdown must join every owned worker");
    stop.join().unwrap();
    watch.join().unwrap();
    drop(publisher);
    drop(inbox);
    assert_eq!(
        alive.load(Ordering::Acquire),
        0,
        "no acceptor/connection worker survives shutdown"
    );
    assert_eq!(disabled_events, usize::from(!close));
}

#[test]
fn windows_gentle_disable_answers_an_already_waiting_watch_and_joins_workers() {
    native_watch_journey(false);
}
#[test]
fn windows_gentle_removed_pane_cancels_an_already_waiting_watch_and_joins_workers() {
    native_watch_journey(true);
}
