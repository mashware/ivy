//! Opt-in Linux cost guard. Run through scripts/measure-usage-queries.py after compilation.
//! Each sample gets a fresh test process and pager; only the owned fixture's OS pages are reset.
//! Device caches are outside the cold claim. Seed support inserts normalized data, not source logs.

use super::{DateRange, Granularity, Request, SummaryRange, query_fixture, summary};
use crate::ledger::Ledger;
use rusqlite::{Connection, OpenFlags};
use serde_json::json;
use std::fs::{self, File};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

const FILTER: &str = "collector::query_ceiling::measure_existing_fixture";
const CASES: [(&str, i64, u128); 7] = [
    ("day", 7, 1_070_499_444),
    ("day", 30, 4_585_931_264),
    ("day", 90, 13_758_436_400),
    ("day", 365, 55_798_000_000),
    ("hour", 365, 55_798_000_000),
    ("titlebar", 30, 4_585_931_264),
    ("combined", 365, 55_798_000_000),
];

fn no_builds() {
    for entry in fs::read_dir("/proc").unwrap().flatten() {
        if let Ok(name) = fs::read_to_string(entry.path().join("comm")) {
            assert!(
                !matches!(
                    name.trim(),
                    "cargo" | "rustc" | "clippy-driver" | "rust-lld"
                ),
                "measurement needs a quiet build environment; use the script, not cargo test directly"
            );
        }
    }
}

fn inventory(path: &Path) {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    for (table, expected) in [
        ("usage_keys", 1_000_000),
        ("usage_canonical", 1_000_000),
        ("usage_observations", 2_000_000),
        ("usage_sources", 1000),
    ] {
        let count: i64 = connection
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, expected, "fixture cardinality: {table}");
    }
    let bytes = fs::metadata(path).unwrap().len();
    let bytes_per_event = bytes as f64 / query_fixture::EVENTS as f64;
    assert!(
        (1071.0..=1309.0).contains(&bytes_per_event),
        "fixture differs from real1190bytes/event calibration"
    );
    let shape:(i64,i64,i64)=connection.query_row(
        "SELECT SUM(event_at_ms IS NULL),SUM(provider!=0),SUM(from_epoch!=1 OR until_epoch IS NOT NULL)
         FROM usage_canonical",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)),
    ).unwrap();
    assert_eq!(shape, (0, 0, 0));
    println!(
        "USAGE_QUERY_INVENTORY {}",
        json!({"bytes":bytes,"bytes_per_event":bytes_per_event,
        "events":1_000_000,"observations":2_000_000,"sources":1000})
    );
}

fn residency(file: &File) -> (usize, usize) {
    let length = file.metadata().unwrap().len() as usize;
    // This read-only mapping is never touched; mincore reports residency without filling it.
    let mapping = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            length,
            libc::PROT_READ,
            libc::MAP_PRIVATE,
            file.as_raw_fd(),
            0,
        )
    };
    assert_ne!(
        mapping,
        libc::MAP_FAILED,
        "mmap: {}",
        std::io::Error::last_os_error()
    );
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    assert!(page_size > 0);
    let pages = length.div_ceil(page_size as usize);
    let mut vector = vec![0u8; pages];
    let result = unsafe { libc::mincore(mapping, length, vector.as_mut_ptr()) };
    let error = std::io::Error::last_os_error();
    let unmapped = unsafe { libc::munmap(mapping, length) };
    assert_eq!(result, 0, "mincore: {error}");
    assert_eq!(unmapped, 0);
    (
        vector.iter().filter(|value| **value & 1 != 0).count(),
        pages,
    )
}

fn prepare_cache(path: &Path, cold: bool) -> (usize, usize) {
    let mut file = File::open(path).unwrap();
    if cold {
        file.sync_all().unwrap();
        let result =
            unsafe { libc::posix_fadvise(file.as_raw_fd(), 0, 0, libc::POSIX_FADV_DONTNEED) };
        assert_eq!(
            result,
            0,
            "fadvise: {}",
            std::io::Error::from_raw_os_error(result)
        );
    } else {
        let mut buffer = vec![0u8; 1024 * 1024];
        while file.read(&mut buffer).unwrap() != 0 {}
    }
    let state = residency(&file);
    assert_eq!(
        state.0,
        if cold { 0 } else { state.1 },
        "cache preparation failed"
    );
    state
}

fn peak_rss_kib() -> u64 {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|line| {
            line.strip_prefix("VmHWM:")
                .and_then(|v| v.split_whitespace().next()?.parse().ok())
        })
        .expect("Linux VmHWM")
}

struct Resources {
    cpu_us: u64,
    read_bytes: Option<u64>,
    read_calls: Option<u64>,
}

impl Resources {
    fn now() -> Self {
        let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
        // A successful getrusage initializes the supplied object before it is read.
        let result = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) };
        assert_eq!(result, 0);
        let usage = unsafe { usage.assume_init() };
        let micros = |time: libc::timeval| time.tv_sec as u64 * 1_000_000 + time.tv_usec as u64;
        let io = fs::read_to_string("/proc/self/io").ok();
        let counter = |prefix: &str| {
            io.as_ref().and_then(|text| {
                text.lines()
                    .find_map(|line| line.strip_prefix(prefix)?.trim().parse().ok())
            })
        };
        Self {
            cpu_us: micros(usage.ru_utime) + micros(usage.ru_stime),
            read_bytes: counter("read_bytes:"),
            read_calls: counter("syscr:"),
        }
    }
}

fn comparison(
    ledger: &mut Ledger,
    operation: &str,
    days: i64,
) -> crate::ledger::Result<super::Snapshot> {
    let request = Request {
        range: DateRange {
            start_ms: query_fixture::END - days * query_fixture::DAY,
            end_ms: query_fixture::END,
        },
        provider: None,
        model: None,
        granularity: if operation == "hour" {
            Granularity::Hour
        } else {
            Granularity::Day
        },
    };
    summary::read(ledger, &request, Arc::default()).map(|read| read.snapshot)
}

fn titlebar(ledger: &mut Ledger) -> crate::ledger::Result<super::Snapshot> {
    let range = SummaryRange {
        today: DateRange {
            start_ms: query_fixture::END - query_fixture::DAY,
            end_ms: query_fixture::END,
        },
        last_30_days: DateRange {
            start_ms: query_fixture::END - 30 * query_fixture::DAY,
            end_ms: query_fixture::END,
        },
    };
    summary::read_totals(ledger, range, Arc::default()).map(|read| read.snapshot)
}

fn sample(path: &Path, case: &str) {
    let parts: Vec<_> = case.split(':').collect();
    assert_eq!(parts.len(), 4);
    let cold = match parts[0] {
        "cold" => true,
        "warm" => false,
        _ => panic!("cache label"),
    };
    let operation = parts[1];
    let days: i64 = parts[2].parse().unwrap();
    let repeat: u8 = parts[3].parse().unwrap();
    let expected = CASES
        .iter()
        .find(|(op, n, _)| *op == operation && *n == days)
        .unwrap()
        .2;
    let cache = prepare_cache(path, cold);
    let mut ledger = Ledger::open_reader(path).unwrap();
    let before = Resources::now();
    let load = fs::read_to_string("/proc/loadavg").ok();
    let begun = Instant::now();
    let result = if operation == "titlebar" {
        titlebar(&mut ledger)
    } else {
        comparison(&mut ledger, operation, days)
    };
    let extra = if operation == "combined" && result.is_ok() {
        Some(titlebar(&mut ledger))
    } else {
        None
    };
    let elapsed = begun.elapsed();
    let after = Resources::now();
    let rss = peak_rss_kib();
    println!(
        "\nUSAGE_QUERY_SAMPLE {}",
        json!({"operation":operation,"days":days,"cache":parts[0],
        "repeat":repeat,"elapsed_ms":elapsed.as_secs_f64()*1000.,"peak_rss_kib":rss,
        "cpu_us":after.cpu_us-before.cpu_us,"load_before":load,
        "read_bytes":after.read_bytes.zip(before.read_bytes).map(|(end,start)|end-start),
        "read_calls":after.read_calls.zip(before.read_calls).map(|(end,start)|end-start),
        "resident_pages":cache.0,"total_pages":cache.1,"completed":result.is_ok()&&extra.as_ref().is_none_or(Result::is_ok),
        "error":result.as_ref().err().map(|e|format!("{e:?}")),
        "tokens":result.as_ref().ok().map(|s|s.totals.tokens.to_string()),"expected_tokens":expected.to_string()})
    );
    let snapshot = result.expect("complete production calculation");
    assert_eq!(snapshot.totals.tokens, expected);
    if operation == "titlebar" {
        let summary = snapshot.summary.unwrap();
        assert_eq!(summary.today.tokens, 153_158_120);
        assert_eq!(summary.last_30_days.tokens, 4_585_931_264);
        assert!(snapshot.models.is_empty());
    } else {
        assert_eq!(snapshot.models.len(), 3);
        assert_eq!(
            snapshot
                .models
                .iter()
                .map(|m| m.totals.tokens)
                .sum::<u128>(),
            expected
        );
        let buckets = if operation == "hour" {
            snapshot
                .buckets
                .iter()
                .map(|b| b.totals.tokens)
                .sum::<u128>()
        } else {
            snapshot.daily.iter().map(|d| d.totals.tokens).sum::<u128>()
        };
        assert_eq!(buckets, expected);
    }
    if let Some(extra) = extra {
        let summary = extra
            .expect("combined title-bar calculation")
            .summary
            .unwrap();
        assert_eq!(summary.today.tokens, 153_158_120);
        assert_eq!(summary.last_30_days.tokens, 4_585_931_264);
    }
    assert!(
        elapsed <= Duration::from_millis(15000),
        "less than25percent deadline headroom: {elapsed:?}"
    );
    assert!(
        rss <= 64 * 1024,
        "calculation exceeded64MiB peak process RSS: {rss}KiB"
    );
}

#[test]
#[ignore = "reads a 1M-event synthetic store; requires quiet Linux persistent storage"]
fn measure_existing_fixture() {
    no_builds();
    let path = query_fixture::checked_path();
    if let Ok(case) = std::env::var("IVY_USAGE_QUERY_SAMPLE") {
        sample(&path, &case);
        return;
    }
    inventory(&path);
    let mut failed = Vec::new();
    for cache in ["cold", "warm"] {
        for (operation, days, _) in CASES {
            for repeat in 1..=3 {
                let case = format!("{cache}:{operation}:{days}:{repeat}");
                let output = Command::new(std::env::current_exe().unwrap())
                    .args([FILTER, "--exact", "--ignored", "--nocapture"])
                    .env("IVY_USAGE_QUERY_SAMPLE", &case)
                    .output()
                    .unwrap();
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout
                    .lines()
                    .filter(|line| line.starts_with("USAGE_QUERY_SAMPLE "))
                {
                    println!("{line}");
                }
                if !output.status.success() {
                    eprintln!(
                        "sample {case} failed:\n{stdout}\n{}",
                        String::from_utf8_lossy(&output.stderr)
                    );
                    failed.push(case);
                }
            }
        }
    }
    assert!(failed.is_empty(), "failed samples: {failed:?}");
}
