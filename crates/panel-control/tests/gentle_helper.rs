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

#[cfg(windows)]
mod native_windows {
    use panel_contract::PanelDir;
    use panel_control::{Channel, WindowsServices, gentle::Reason};
    use serde_json::{Value, json};
    use std::{
        io::{BufRead, BufReader, Write},
        process::{Child, ChildStdin, Command, Stdio},
        sync::mpsc::{self, Receiver},
        time::{Duration, Instant},
    };

    struct Window(windows_sys::Win32::Foundation::HWND);
    impl Window {
        fn new() -> Self {
            use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, HWND_MESSAGE};
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            // SAFETY: STATIC is a system class; this message-only window stays on its owner thread.
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    class.as_ptr(),
                    class.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                )
            };
            assert!(!hwnd.is_null());
            Self(hwnd)
        }
    }
    impl Drop for Window {
        fn drop(&mut self) {
            // SAFETY: all channel workers have joined before their owning window is destroyed.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.0);
            }
        }
    }
    struct Helper {
        child: Child,
        input: Option<ChildStdin>,
        replies: Receiver<Value>,
        reader: Option<std::thread::JoinHandle<()>>,
    }
    impl Helper {
        fn spawn(dir: &PanelDir) -> Self {
            let mut child = Command::new(env!("CARGO_BIN_EXE_ivy-session"))
                .arg("gentle")
                .env("PANEL_ID", dir.id())
                .env("PANEL_DIR", dir.path())
                .env("PANEL_SERVER_PID", std::process::id().to_string())
                .env_remove("IVY_GENTLE_ATTACH_TOKEN")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let input = child.stdin.take();
            let output = child.stdout.take().unwrap();
            let (sent, replies) = mpsc::channel();
            let reader = std::thread::spawn(move || {
                for line in BufReader::new(output).lines() {
                    let reply = serde_json::from_str(&line.unwrap()).unwrap();
                    if sent.send(reply).is_err() {
                        break;
                    }
                }
            });
            Self {
                child,
                input,
                replies,
                reader: Some(reader),
            }
        }
        fn send(&mut self, value: Value) {
            writeln!(self.input.as_mut().unwrap(), "{value}").unwrap();
        }
        fn receive(&self) -> Value {
            self.replies
                .recv_timeout(Duration::from_secs(3))
                .expect("native helper response exceeded watchdog")
        }
        fn finish(&mut self) -> (usize, usize) {
            self.input.take();
            let deadline = Instant::now() + Duration::from_millis(250);
            let mut forced_terminations = 0;
            while self.child.try_wait().unwrap().is_none() {
                if Instant::now() >= deadline {
                    self.child.kill().unwrap();
                    forced_terminations += 1;
                    break;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            let status = self.child.wait().unwrap();
            if forced_terminations == 0 {
                assert!(status.success());
            }
            self.reader.take().unwrap().join().unwrap();
            let extra_revocations = self
                .replies
                .try_iter()
                .filter(|reply| reply["event"] == "revoked")
                .count();
            (forced_terminations, extra_revocations)
        }
    }
    impl Drop for Helper {
        fn drop(&mut self) {
            self.input.take();
            if self.child.try_wait().ok().flatten().is_none() {
                let _ = self.child.kill();
            }
            let _ = self.child.wait();
            if let Some(reader) = self.reader.take() {
                let _ = reader.join();
            }
        }
    }
    fn journey(close: bool) {
        let window = Window::new();
        let dir = PanelDir::create().unwrap();
        let (sender, inbox) = mpsc::sync_channel(8);
        let (services, _, _) = WindowsServices::new(window.0 as isize).unwrap();
        let mut channel =
            Some(Channel::open_windows(dir.path(), dir.id(), sender, services).unwrap());
        let lease = channel.as_ref().unwrap().gentle_lease();
        let token = lease.begin_launch().unwrap();
        let mut helper = Helper::spawn(&dir);
        helper.send(
            json!({"tool":"gentle_attach","v":1,"token":token,"session":"windows-helper-owner"}),
        );
        let attached = helper.receive();
        assert_eq!(attached["ok"], true);
        assert!(attached["generation"].is_string());
        let mut shutdown = None;
        if close {
            drop(dir);
            let (sent, received) = mpsc::sync_channel(1);
            let mut closing = channel.take().unwrap();
            let thread = std::thread::spawn(move || {
                closing.shutdown();
                sent.send(()).unwrap();
            });
            shutdown = Some((received, thread));
        } else {
            lease.revoke(Reason::Disabled);
        }
        let event = helper.receive();
        assert_eq!(event["ok"], true);
        assert_eq!(event["event"], "revoked");
        if close {
            assert!(matches!(
                event["reason"].as_str(),
                Some("closed" | "failed")
            ));
        } else {
            assert_eq!(event["reason"], "disabled");
        }
        let first_event_count = usize::from(event["event"] == "revoked");
        let (finished, done) = mpsc::sync_channel(1);
        let child_worker = std::thread::spawn(move || {
            finished.send(helper.finish()).unwrap();
        });
        let (forced_terminations, extra_events) = done
            .recv_timeout(Duration::from_secs(2))
            .expect("owned helper failed to terminate within watchdog");
        child_worker.join().unwrap();
        assert_eq!(
            first_event_count + extra_events,
            1,
            "one distinct terminal event per helper"
        );
        eprintln!(
            "Gentle Windows helper witness: revoked_events={} helpers_ended=1 forced_terminations={forced_terminations}",
            first_event_count + extra_events
        );
        if let Some((received, thread)) = shutdown {
            received
                .recv_timeout(Duration::from_secs(3))
                .expect("Windows channel shutdown exceeded watchdog");
            thread.join().unwrap();
        } else {
            channel.as_mut().unwrap().shutdown();
        }
        drop(inbox);
    }
    #[test]
    fn windows_gentle_helper_disable_delivers_revocation_and_closes_owned_child() {
        journey(false);
    }
    #[test]
    fn windows_gentle_helper_pane_close_delivers_terminal_event_and_closes_owned_child() {
        journey(true);
    }
}
