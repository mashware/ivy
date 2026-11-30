#![cfg(test)]

use super::*;
use crate::control::Control;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const CHILD_ENV: &str = "IVY_USAGE_QUERY_CLEAR_CHILD";
const RECORD: &str = r#"{"type":"assistant","timestamp":"2025-12-01T00:00:00Z","requestId":"req_test","message":{"id":"msg_test","model":"claude-sonnet-4-20250514","usage":{"input_tokens":100,"cache_read_input_tokens":30,"cache_creation_input_tokens":10,"cache_creation":{"ephemeral_5m_input_tokens":10,"ephemeral_1h_input_tokens":0},"output_tokens":20}}}"#;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let mut suffix = [0_u8; 8];
        getrandom::fill(&mut suffix).unwrap();
        let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "ivy-query-clear-{:016x}",
            u64::from_le_bytes(suffix)
        ));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        }
        #[cfg(windows)]
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn range() -> DateRange {
    DateRange {
        start_ms: 1_764_460_800_000,
        end_ms: 1_764_806_400_000,
    }
}

fn await_snapshot(service: &Service, predicate: impl Fn(&Snapshot) -> bool) -> Snapshot {
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut last = None;
    while Instant::now() < deadline {
        if let Some(snapshot) = service.poll() {
            if predicate(&snapshot) {
                return snapshot;
            }
            last = Some(snapshot);
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("snapshot deadline; last: {last:?}");
}

fn await_marker(path: &Path) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !path.exists() {
        assert!(
            Instant::now() < deadline,
            "marker deadline: {}",
            path.display()
        );
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn other_process_clear_waits_for_reader_and_fences_old_history() {
    let fixture = Fixture::new();
    let source = fixture.0.join("source");
    let cache = fixture.0.join("cache");
    fs::create_dir(&source).unwrap();
    fs::write(source.join("conversation.jsonl"), format!("{RECORD}\n")).unwrap();

    let service = Service::new(cache.clone(), || {});
    service.request(range());
    assert!(service.enable(vec![source.clone()]));
    await_snapshot(&service, |s| s.totals.tokens == 160 && s.has_history);
    drop(service);

    let control = Control::new(cache.clone());
    // Wait for the previous writer before inspecting its SQLite files.
    let deadline = Instant::now() + Duration::from_secs(15);
    let owner = loop {
        match control.owner() {
            Ok(owner) => break owner,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "previous collector did not stop");
                thread::sleep(Duration::from_millis(10));
            }
            Err(error) => panic!("previous collector owner: {error:?}"),
        }
    };
    let reader = control.reader(false).unwrap();
    crate::confined::private_directory(&cache.join("ledger"), false)
        .expect("closed collector leaves a private ledger directory");
    let database = control
        .database(false)
        .expect("closed collector leaves admitted database files");
    drop(owner);
    let mut child = ChildGuard(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "collector::query_lifecycle_tests::clear_child_helper",
                "--ignored",
                "--nocapture",
            ])
            .env(CHILD_ENV, &fixture.0)
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    await_marker(&fixture.0.join("waiting"));
    assert!(control.pending_clear().unwrap());
    assert!(database.exists());
    assert!(child.0.try_wait().unwrap().is_none());
    drop(reader);
    fs::write(fixture.0.join("released"), b"released").unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    let status = loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "clear child did not finish");
        thread::sleep(Duration::from_millis(10));
    };
    assert!(status.success(), "clear child failed: {status}");
    assert!(!database.exists());
    assert!(!control.pending_clear().unwrap());
    let consent = control.read().unwrap();
    assert!(consent.clear_generation.is_some());
    assert!(!consent.enabled);
    assert!(!control.set_enabled(vec![source], None).unwrap());
}

#[test]
#[ignore = "spawned explicitly by other_process_clear_waits_for_reader_and_fences_old_history"]
fn clear_child_helper() {
    let fixture = PathBuf::from(std::env::var_os(CHILD_ENV).expect("child fixture path"));
    let service = Service::new(fixture.join("cache"), || {});
    service.request(range());
    await_snapshot(&service, |s| s.totals.tokens == 160 && s.has_history);
    assert!(service.clear());
    let waiting = await_snapshot(&service, |s| s.status == Status::WaitingToClear);
    assert!(!waiting.has_history);
    assert_eq!(waiting.totals.tokens, 0);
    fs::write(fixture.join("waiting"), b"waiting").unwrap();
    await_marker(&fixture.join("released"));
    let cleared = await_snapshot(&service, |s| s.status == Status::Disabled && !s.has_history);
    assert_eq!(cleared.totals.tokens, 0);
    drop(service);
    let restarted = Service::new(fixture.join("cache"), || {});
    let mut next = range();
    next.end_ms += 86_400_000;
    restarted.request(next);
    let refreshed = await_snapshot(&restarted, |s| s.status == Status::Disabled);
    assert!(!refreshed.has_history);
    assert_eq!(refreshed.totals.tokens, 0);
}
