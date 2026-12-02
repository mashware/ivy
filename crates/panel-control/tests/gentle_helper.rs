//! Unix process/endpoint journey; Windows needs its native HWND-backed Channel fixture.
#[cfg(unix)]
use panel_contract::PanelDir;
#[cfg(unix)]
use panel_control::{Channel, gentle::Reason};
#[cfg(unix)]
use serde_json::{Value, json};
#[cfg(unix)]
use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

#[cfg(unix)]
#[test]
fn gentle_helper_streams_distinct_revocation_and_exits_after_its_input_closes() {
    let dir = PanelDir::create().unwrap();
    let (sender, inbox) = mpsc::sync_channel(8);
    let channel = Channel::open(dir.path(), dir.id(), sender, Arc::new(|| {})).unwrap();
    let lease = channel.gentle_lease();
    let token = lease.begin_launch().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ivy-session"))
        .arg("gentle")
        .env("PANEL_ID", dir.id())
        .env("PANEL_DIR", dir.path())
        .env_remove("IVY_GENTLE_ATTACH_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let (sent, received) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(output).lines() {
            sent.send(line.unwrap()).unwrap();
        }
    });
    let attach = json!({"tool":"gentle_attach","v":1,"token":token,"session":"owner"});
    writeln!(input, "{attach}").unwrap();
    let reply: Value =
        serde_json::from_str(&received.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    assert_eq!(reply["ok"], true);
    assert!(reply["generation"].is_string());
    lease.revoke(Reason::Disabled);
    let event: Value =
        serde_json::from_str(&received.recv_timeout(Duration::from_secs(3)).unwrap()).unwrap();
    assert_eq!(
        event,
        json!({"ok":true,"event":"revoked","reason":"disabled"})
    );
    drop(input);
    let deadline = Instant::now() + Duration::from_secs(2);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("owned helper did not exit after pipe close");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(child.wait().unwrap().success());
    reader.join().unwrap();
    drop(inbox);
}

#[cfg(windows)]
#[test]
#[ignore = "unix-only: actual helper process uses a Unix socket Channel fixture; Windows requires native HWND services"]
fn gentle_helper_streams_distinct_revocation_and_exits_after_its_input_closes() {}
