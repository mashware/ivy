#![cfg(test)]

crate::windows_unix_omission!(
    enabled_gentle_launch_preserves_literal_arguments_and_prebound_snapshot,
    "unix-only: requires Linux launch workers, executable shebang fixtures and Unix pane sockets"
);
crate::windows_unix_omission!(
    async_gentle_completion_keeps_endpoint_read_service_and_pty_lifetime,
    "unix-only: requires Linux launch workers, Unix pane sockets and actual PTY lifetime"
);
crate::windows_unix_omission!(
    disabled_gentle_launch_does_not_install_or_start_any_client,
    "unix-only: uses Linux executable discovery fixtures and POSIX console processes"
);

#[cfg(target_os = "linux")]
#[test]
fn enabled_gentle_launch_preserves_literal_arguments_and_prebound_snapshot() {
    linux::isolated(
        "chrome::gentle::launch_tests::enabled_gentle_launch_preserves_literal_arguments_and_prebound_snapshot",
        &["direct", "node", "volta"],
        linux::Kind::Publish,
    );
}

#[cfg(target_os = "linux")]
#[test]
fn async_gentle_completion_keeps_endpoint_read_service_and_pty_lifetime() {
    linux::isolated(
        "chrome::gentle::launch_tests::async_gentle_completion_keeps_endpoint_read_service_and_pty_lifetime",
        &["direct"],
        linux::Kind::Lifetime,
    );
}

#[cfg(target_os = "linux")]
#[test]
fn disabled_gentle_launch_does_not_install_or_start_any_client() {
    linux::isolated(
        "chrome::gentle::launch_tests::disabled_gentle_launch_does_not_install_or_start_any_client",
        &["direct"],
        linux::Kind::Disabled,
    );
}

#[cfg(target_os = "linux")]
mod linux {
    use super::super::*;
    use serde_json::{Value, json};
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::process::{Child, Output, Stdio};
    use std::sync::Arc;
    use std::time::{Duration, Instant, SystemTime};

    const ROOT: &str = "IVY_GENTLE_LAUNCH_TEST_ROOT";
    const CASE: &str = "IVY_GENTLE_LAUNCH_TEST_CASE";
    const ROLE: &str = "IVY_GENTLE_LAUNCH_TEST_ROLE";
    const TEXT: &str = "fresh native snapshot";

    #[derive(Clone, Copy)]
    pub(super) enum Kind {
        Publish,
        Lifetime,
        Disabled,
    }

    struct OwnedRoot(PathBuf);
    impl Drop for OwnedRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    struct WatchedChild {
        child: Child,
        descendants: BTreeMap<u32, OwnedFd>,
        marker: Vec<u8>,
    }
    impl WatchedChild {
        fn exited(fd: &OwnedFd) -> bool {
            let mut ready = libc::pollfd {
                fd: fd.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            // SAFETY: this poll reads the lifetime of one owned pidfd without waiting.
            unsafe { libc::poll(&mut ready, 1, 0) != 0 }
        }
        fn discover(&mut self) {
            self.descendants.retain(|_, fd| !Self::exited(fd));
            for entry in std::fs::read_dir("/proc").unwrap().flatten() {
                let Some(pid) = entry
                    .file_name()
                    .to_str()
                    .and_then(|name| name.parse::<u32>().ok())
                else {
                    continue;
                };
                if self.descendants.contains_key(&pid) {
                    continue;
                }
                // SAFETY: pidfd_open returns a fresh descriptor or -1; no raw PID is signalled.
                let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) as i32 };
                if fd < 0 {
                    continue;
                }
                // SAFETY: a successful pidfd_open transfers a new descriptor into this owner.
                let fd = unsafe { OwnedFd::from_raw_fd(fd) };
                let owned = std::fs::read(entry.path().join("environ")).is_ok_and(|environment| {
                    environment
                        .split(|byte| *byte == 0)
                        .any(|field| field == self.marker)
                });
                // Recheck the pinned lifetime after reading /proc, so PID reuse cannot redirect cleanup.
                if owned && !Self::exited(&fd) {
                    self.descendants.insert(pid, fd);
                }
            }
        }
        fn stop(&mut self) -> bool {
            let deadline = Instant::now() + Duration::from_secs(1);
            while Instant::now() < deadline {
                self.discover();
                for fd in self.descendants.values() {
                    // SAFETY: unique inherited fixture identity and a live pidfd establish exact ownership.
                    unsafe {
                        libc::syscall(
                            libc::SYS_pidfd_send_signal,
                            fd.as_raw_fd(),
                            libc::SIGKILL,
                            std::ptr::null::<libc::siginfo_t>(),
                            0,
                        );
                    }
                }
                let _ = self.child.kill();
                let reaped = self.child.try_wait().ok().flatten().is_some();
                if reaped && self.descendants.values().all(Self::exited) {
                    self.discover();
                    if self.descendants.is_empty() {
                        return true;
                    }
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            false
        }
    }
    impl Drop for WatchedChild {
        fn drop(&mut self) {
            let _ = self.stop();
        }
    }
    fn captured(path: &Path) -> Vec<u8> {
        let file = std::fs::File::open(path).unwrap();
        let length = file.metadata().unwrap().len();
        let mut bytes = Vec::new();
        file.take(length).read_to_end(&mut bytes).unwrap();
        bytes
    }
    fn bounded_output(command: &mut Command, root: &Path) -> Output {
        let started = Instant::now();
        let stdout = root.join("isolated.stdout");
        let stderr = root.join("isolated.stderr");
        // Regular files cannot keep the parent waiting for EOF on a descriptor a survivor inherited.
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::from(std::fs::File::create(&stdout).unwrap()))
            .stderr(Stdio::from(std::fs::File::create(&stderr).unwrap()))
            .spawn()
            .unwrap();
        let mut watched = WatchedChild {
            child,
            descendants: BTreeMap::new(),
            marker: [ROOT.as_bytes(), b"=", root.as_os_str().as_encoded_bytes()].concat(),
        };
        let status = loop {
            if let Some(status) = watched.child.try_wait().unwrap() {
                break status;
            }
            if started.elapsed() >= Duration::from_secs(30) {
                let cleaned = watched.stop();
                panic!(
                    "isolated launch fixture exceeded30s; owned cleanup complete={cleaned}; stdout={} stderr={}",
                    String::from_utf8_lossy(&captured(&stdout)),
                    String::from_utf8_lossy(&captured(&stderr))
                );
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(
            watched.stop(),
            "owned fixture child/descendants did not exit within1s cleanup grace"
        );
        Output {
            status,
            stdout: captured(&stdout),
            stderr: captured(&stderr),
        }
    }

    pub(super) fn isolated(test: &str, cases: &[&str], kind: Kind) {
        if let Some(role) = std::env::var_os(ROLE) {
            child(
                Path::new(&std::env::var_os(ROOT).unwrap()),
                role == "courier",
            );
            return;
        }
        if let Some(root) = std::env::var_os(ROOT) {
            let root = Path::new(&root);
            // A missing gate intentionally takes term-core's existing direct-placement fallback,
            // while Process still uses its real asynchronous launcher worker and completion path.
            crate::launch::enable(root.join("absent-placement-gate"));
            match kind {
                Kind::Publish => publish_case(root),
                Kind::Lifetime => lifetime_case(root),
                Kind::Disabled => disabled_case(root),
            }
            return;
        }
        for case in cases {
            let mut random = [0; 8];
            getrandom::fill(&mut random).unwrap();
            let root = std::env::temp_dir().join(format!(
                "ivy-gentle-launch-{:x}",
                u64::from_ne_bytes(random)
            ));
            std::fs::DirBuilder::new()
                .mode(0o700)
                .create(&root)
                .unwrap();
            let _owned_root = OwnedRoot(root.clone());
            prepare(&root, test, case, matches!(kind, Kind::Lifetime));
            let output = bounded_output(
                Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", test, "--nocapture"])
                    .env(ROOT, &root)
                    .env(CASE, case)
                    .env_remove(ROLE)
                    .env("HOME", root.join("home"))
                    .env("XDG_CONFIG_HOME", root.join("config"))
                    .env("PATH", root.join("bin"))
                    .env("VOLTA_HOME", root.join("home/.volta"))
                    .env_remove("IVY_GENTLE_ATTACH_TOKEN")
                    .env_remove("GENTLE_PI_AGENTS_CHILD")
                    .current_dir(root.join("home")),
                &root,
            );
            assert!(
                output.status.success(),
                "{case}: {}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        }
    }

    fn quote(path: &Path) -> String {
        format!("'{}'", path.to_str().unwrap().replace('\'', "'\\''"))
    }
    fn executable(path: &Path, text: &str) {
        std::fs::write(path, text).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    fn prepare(root: &Path, test: &str, case: &str, courier: bool) {
        for path in [
            "bin",
            "home/.volta/bin",
            "project with spaces;literal",
            "adapter with spaces;literal",
        ] {
            std::fs::create_dir_all(root.join(path)).unwrap();
        }
        symlink("/bin/sh", root.join("bin/sh")).unwrap();
        let header = if case == "direct" {
            "#!/bin/sh"
        } else {
            "#!/usr/bin/env node"
        };
        let role = if courier { "courier" } else { "publisher" };
        executable(
            &root.join("bin/gentle-shell"),
            &format!(
                "{header}\nprintf '%s\\0' \"$PWD\" \"$#\" \"$@\" > {}\nexport {ROLE}={role}\nexec {} --exact '{test}' --nocapture\n",
                quote(&root.join("argv")),
                quote(&std::env::current_exe().unwrap())
            ),
        );
        executable(
            &root.join("dispatcher"),
            &format!(
                "#!/bin/sh\nprintf '%s\\0' \"$0\" \"$#\" \"$@\" > {}\nexec /bin/sh \"$@\"\n",
                quote(&root.join("node-argv"))
            ),
        );
        if case == "node" {
            symlink(root.join("dispatcher"), root.join("bin/node")).unwrap();
        }
        if case == "volta" {
            symlink(root.join("dispatcher"), root.join("home/.volta/bin/node")).unwrap();
        }
        std::fs::write(
            root.join("adapter with spaces;literal/ivy-gentle.ts"),
            "fixture entry",
        )
        .unwrap();
    }

    fn write_request(stream: &mut impl Write, value: &Value) {
        let mut bytes = serde_json::to_vec(value).unwrap();
        bytes.push(b'\n');
        stream.write_all(&bytes).unwrap();
        stream.flush().unwrap();
    }
    fn connect(panel: &Path) -> UnixStream {
        let stream = UnixStream::connect(panel.join(panel_contract::CONTROL_SOCKET)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream
            .set_write_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        stream
    }
    fn read_reply(stream: &mut impl Read) -> Value {
        let mut bytes = Vec::new();
        for _ in 0..65536 {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            if byte == *b"\n" {
                return serde_json::from_slice(&bytes).unwrap();
            }
            bytes.push(byte[0]);
        }
        panic!("bounded native reply did not end");
    }
    fn exchange(stream: &mut (impl Read + Write), request: Value) -> Value {
        write_request(stream, &request);
        read_reply(stream)
    }
    fn reply_while_applying(stream: &mut UnixStream, pane: &mut crate::Pane) -> Value {
        stream.set_nonblocking(true).unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut bytes = Vec::new();
        let mut retirement = Default::default();
        let result = loop {
            assert!(Instant::now() < deadline, "native reply did not complete");
            assert!(bytes.len() < 65536);
            pane.control.as_mut().unwrap().apply(
                &mut pane.panel_state,
                &mut retirement,
                SystemTime::now(),
            );
            let mut byte = [0];
            match stream.read(&mut byte) {
                Ok(1) if byte == *b"\n" => break serde_json::from_slice(&bytes).unwrap(),
                Ok(1) => bytes.push(byte[0]),
                Ok(_) => panic!("native receiver ended without its bounded reply"),
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(1))
                }
                Err(error) => panic!("native reply read failed: {error}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        result
    }
    fn until(mut condition: impl FnMut() -> bool, message: &str) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !condition() {
            assert!(Instant::now() < deadline, "{message}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    fn marker(root: &Path, name: &str) {
        std::fs::write(root.join(name), "ready").unwrap();
    }
    fn snapshot(generation: &Value, sequence: u64) -> Value {
        json!({"tool":"gentle_update","v":1,"generation":generation,"sequence":sequence,"outcome":"snapshot","document":{"v":1,"phase":"Gentle","header":true,"stale_after_minutes":1,"lines":[{"text":TEXT}]}})
    }

    fn child(root: &Path, courier: bool) {
        let panel = PathBuf::from(std::env::var_os("PANEL_DIR").unwrap());
        let id = std::env::var("PANEL_ID").unwrap();
        let grant = std::env::var("IVY_GENTLE_ATTACH_TOKEN").unwrap();
        assert_eq!(grant.len(), 64);
        let helper = PathBuf::from(std::env::var_os("IVY_SESSION_HELPER").unwrap());
        assert!(helper.is_absolute() && helper.is_file());
        let mut stream = connect(&panel);
        if courier {
            let response = exchange(&mut stream, json!({"tool":"panel_get"}));
            assert!(response.get("ok").is_some());
            let mut handoff = UnixStream::connect(root.join("handoff")).unwrap();
            // Only private IPC carries the launch grant; no receipt or assertion prints it.
            write_request(&mut handoff, &json!({"panel":panel,"id":id,"grant":grant}));
        } else {
            let attached = exchange(
                &mut stream,
                json!({"tool":"gentle_attach","v":1,"token":grant,"session":"native-fixture"}),
            );
            assert_eq!(attached["ok"], true);
            write_request(&mut stream, &snapshot(&attached["generation"], 1));
            marker(root, "snapshot-sent");
            let committed = read_reply(&mut stream);
            assert_eq!(committed["ok"], true);
            assert_eq!(committed["sequence"], 1);
            let document = exchange(&mut stream, json!({"tool":"panel_get"}));
            assert_eq!(document["ok"], true);
            assert!(document["document"].to_string().contains(TEXT));
            marker(root, "snapshot-read-back");
        }
        until(
            || root.join("exit").exists(),
            "parent did not release its local client fixture",
        );
    }

    fn open(root: &Path) -> crate::Pane {
        let pane = launch_client(
            &egui::Context::default(),
            &resolve().unwrap(),
            Some(&root.join("project with spaces;literal")),
            0,
            Default::default(),
            Some(&root.join("adapter with spaces;literal/ivy-gentle.ts")),
        )
        .unwrap();
        assert!(
            pane.pty.pending(),
            "fixture bypassed the asynchronous Process path"
        );
        pane
    }
    fn finish(pane: &mut crate::Pane) {
        until(
            || {
                crate::launch::complete(pane);
                !pane.pty.pending()
            },
            "PTY did not become ready",
        );
        assert!(pane.pty.failure.is_none());
    }
    fn verify_argv(root: &Path) {
        let bytes = std::fs::read(root.join("argv")).unwrap();
        let fields: Vec<_> = bytes.split(|byte| *byte == 0).collect();
        let cwd = root.join("project with spaces;literal");
        let entry = root.join("adapter with spaces;literal/ivy-gentle.ts");
        assert_eq!(
            fields,
            [
                cwd.as_os_str().as_encoded_bytes(),
                b"2",
                b"-e",
                entry.as_os_str().as_encoded_bytes(),
                b""
            ]
        );
        let case = std::env::var(CASE).unwrap();
        if case == "direct" {
            assert!(!root.join("node-argv").exists());
            return;
        }
        let bytes = std::fs::read(root.join("node-argv")).unwrap();
        let fields: Vec<_> = bytes.split(|byte| *byte == 0).collect();
        let node = root.join(if case == "node" {
            "bin/node"
        } else {
            "home/.volta/bin/node"
        });
        let script = root.join("bin/gentle-shell");
        assert_eq!(
            fields,
            [
                node.as_os_str().as_encoded_bytes(),
                b"3",
                script.as_os_str().as_encoded_bytes(),
                b"-e",
                entry.as_os_str().as_encoded_bytes(),
                b""
            ]
        );
    }
    fn publish_case(root: &Path) {
        let mut pane = open(root);
        until(
            || root.join("snapshot-sent").exists(),
            "client could not attach to its prebound endpoint",
        );
        verify_argv(root);
        let mut retirement = Default::default();
        until(
            || {
                pane.control.as_mut().unwrap().apply(
                    &mut pane.panel_state,
                    &mut retirement,
                    SystemTime::now(),
                );
                root.join("snapshot-read-back").exists()
            },
            "original receiver did not commit and read back the child's snapshot",
        );
        assert!(pane.panel_state.document().unwrap().contains(TEXT));
        finish(&mut pane);
        assert!(
            pane.panel_state.document().unwrap().contains(TEXT),
            "completion lost the prebound document"
        );
        marker(root, "exit");
    }

    fn lifetime_case(root: &Path) {
        let handoff = UnixListener::bind(root.join("handoff")).unwrap();
        handoff.set_nonblocking(true).unwrap();
        let mut pane = open(root);
        let mut courier = None;
        until(
            || match handoff.accept() {
                Ok((stream, _)) => {
                    courier = Some(stream);
                    true
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => false,
                Err(error) => panic!("private handoff failed: {error}"),
            },
            "client could not reach its prebound endpoint and private grant handoff",
        );
        let mut courier = courier.unwrap();
        courier
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let identity = read_reply(&mut courier);
        let panel = pane.panel.as_ref().unwrap();
        assert_eq!(identity["id"], panel.id());
        assert_eq!(identity["panel"], panel.path().to_str().unwrap());
        let mut owner = connect(panel.path());
        // The private Gentle publisher connection permits only its own protocol and panel_get.
        let mut sessions = connect(panel.path());
        let attached = exchange(
            &mut owner,
            json!({"tool":"gentle_attach","v":1,"token":identity["grant"],"session":"native-lifetime"}),
        );
        assert_eq!(attached["ok"], true);
        write_request(&mut owner, &snapshot(&attached["generation"], 1));
        let mut retirement = Default::default();
        until(
            || {
                pane.control.as_mut().unwrap().apply(
                    &mut pane.panel_state,
                    &mut retirement,
                    SystemTime::now(),
                );
                pane.panel_state
                    .document()
                    .is_ok_and(|document| document.contains(TEXT))
            },
            "prebound publication did not commit on the original state",
        );
        assert_eq!(read_reply(&mut owner)["sequence"], 1);
        let before = exchange(
            &mut sessions,
            json!({"tool":"session_attach","client":"claude"}),
        );
        assert_eq!(
            before["ok"], false,
            "session service was already armed before actual PTY completion"
        );
        pane.restoration.route.set(Some(Arc::new(
            |_, _| json!({"ok":true,"fixture":"late restoration service"}),
        )));
        finish(&mut pane);
        // The frame is idle here; this request must use the original connection's late service.
        let after = exchange(
            &mut sessions,
            json!({"tool":"session_attach","client":"claude"}),
        );
        assert_eq!(
            after,
            json!({"ok":true,"fixture":"late restoration service"})
        );
        let read = exchange(&mut owner, json!({"tool":"panel_get"}));
        assert_eq!(read["ok"], true);
        assert!(
            read["document"].to_string().contains(TEXT),
            "late arming lost the original off-frame reader or document"
        );
        let (failed, _) = crate::launch::Process::failed(crate::launch::StartupFailure::new(
            "fixture",
            "local PTY closed".into(),
        ));
        pane.pty = failed;
        // Applying queued work must not invoke launch refresh, which would mask a missing lifetime gate.
        let mut late = snapshot(&attached["generation"], 2);
        late["document"]["lines"][0]["text"] = json!("MUST NOT COMMIT AFTER PTY ENDED");
        write_request(&mut owner, &late);
        let refused = reply_while_applying(&mut owner, &mut pane);
        assert_eq!(refused["ok"], false);
        assert_eq!(refused["terminal"], true);
        assert!(pane.panel_state.document().unwrap().contains(TEXT));
        assert!(
            !pane
                .panel_state
                .document()
                .unwrap()
                .contains("MUST NOT COMMIT AFTER PTY ENDED")
        );
        marker(root, "exit");
    }

    fn disabled_case(root: &Path) {
        let mut window = crate::tests::window_of_tabs([["exec /bin/cat", "exec /bin/cat"]]);
        window.gentle_enabled = false;
        let names = (window.next_name, window.next_pane_name);
        assert!(!root.join("config/ivy").exists());
        open_disabled(&mut window);
        assert!(
            !root.join("config/ivy").exists(),
            "disabled open installed executable adapter assets"
        );
        assert_eq!((window.next_name, window.next_pane_name), names);
        assert!(!root.join("argv").exists());
        assert!(!root.join("node-argv").exists());
        assert!(!root.join("snapshot-sent").exists());
    }
    fn open_disabled(window: &mut Window) {
        super::super::open(window, &egui::Context::default());
    }
}
