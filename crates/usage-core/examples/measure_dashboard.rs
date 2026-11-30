//! Public-worker report latency at the maximum date/model detail, separate from frame cost.
//! Run the release binary directly; no provider client, credentials or network are used.

use chrono::{Local, TimeZone};
use serde_json::json;
use std::{
    fs::{self, File},
    hint::black_box,
    io::{self, BufWriter, Write},
    path::Path,
    thread,
    time::{Duration, Instant},
};
use usage_core::{DateRange, Granularity, Service, Snapshot};

fn wait(
    service: &Service,
    range: DateRange,
    deadline: Instant,
    groups: usize,
) -> io::Result<Snapshot> {
    loop {
        if let Some(s) = service.poll()
            && s.range == Some(range)
            && s.last_success_at_ms.is_some()
            && s.codex_last_success_at_ms.is_some()
            && s.models.len() == groups
            && s.daily.len() == 366
        {
            return Ok(black_box(s));
        }
        if Instant::now() >= deadline {
            return Err(io::Error::other(
                "maximum-detail report not observed before deadline",
            ));
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn rss() -> Option<u64> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))?
        .split_whitespace()
        .next()?
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

fn generate(root: &Path, first: chrono::NaiveDate) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let mut claude = BufWriter::new(File::create(root.join("claude.jsonl"))?);
    for model in 0..51 {
        let mut codex = BufWriter::new(File::create(root.join(format!("rollout-{model}.jsonl")))?);
        writeln!(
            codex,
            "{}",
            json!({"type":"session_meta","payload":{"id":format!("fixture-{model}")}})
        )?;
        writeln!(
            codex,
            "{}",
            json!({"type":"turn_context","payload":{"model":format!("fixture-codex-{model:02}")}})
        )?;
        for day in 0..366 {
            let date = first + chrono::TimeDelta::days(day);
            let stamp = Local
                .from_local_datetime(&date.and_hms_opt(12, 0, 0).unwrap())
                .earliest()
                .unwrap()
                .to_rfc3339();
            writeln!(
                claude,
                "{}",
                json!({"type":"assistant","requestId":format!("request-{model}-{day}"),"timestamp":stamp,"message":{"id":format!("message-{model}-{day}"),"model":format!("fixture-claude-{model:02}"),"usage":{"input_tokens":100,"cache_read_input_tokens":30,"cache_creation_input_tokens":10,"output_tokens":20,"cache_creation":{"ephemeral_5m_input_tokens":10,"ephemeral_1h_input_tokens":0}}}})
            )?;
            let n = day + 1;
            writeln!(
                codex,
                "{}",
                json!({"type":"event_msg","timestamp":stamp,"payload":{"type":"token_count","info":{"last_token_usage":{"input_tokens":100,"cached_input_tokens":30,"output_tokens":20,"reasoning_output_tokens":5},"total_token_usage":{"input_tokens":100*n,"cached_input_tokens":30*n,"output_tokens":20*n,"reasoning_output_tokens":5*n}}}})
            )?;
        }
        codex.flush()?;
    }
    claude.flush()
}

struct Scratch(std::path::PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn seed_reader_labels(path: &Path) -> io::Result<()> {
    let convert = |error| io::Error::other(format!("seed normalized reader fixture: {error}"));
    let mut db = rusqlite::Connection::open(path).map_err(convert)?;
    db.busy_timeout(Duration::from_secs(10)).map_err(convert)?;
    let keys: Vec<(i64,Vec<u8>)> = db.prepare("SELECT DISTINCT provider,model_key FROM usage_observations ORDER BY provider,model_key").map_err(convert)?
        .query_map([],|row|Ok((row.get(0)?,row.get(1)?))).map_err(convert)?.collect::<Result<_,_>>().map_err(convert)?;
    assert_eq!(
        keys.len(),
        102,
        "51 distinct raw model identities per provider"
    );
    let transaction = db.transaction().map_err(convert)?;
    let mut updated = 0;
    for (index, (provider, key)) in keys.iter().enumerate() {
        updated+=transaction.execute("UPDATE usage_canonical SET model=?1 WHERE provider=?2 AND event_key IN (SELECT event_key FROM usage_observations WHERE provider=?2 AND model_key=?3)",rusqlite::params![format!("synthetic-model-{index:03}"),provider,key]).map_err(convert)?;
    }
    assert_eq!(
        updated, 37332,
        "only isolated fixture canonical rows relabelled"
    );
    transaction.commit().map_err(convert)?;
    Ok(())
}

fn main() -> io::Result<()> {
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce)
        .map_err(|_| io::Error::other("could not name scratch directory"))?;
    let scratch = Scratch(std::env::temp_dir().join(format!(
        "ivy282-dashboard-worker-{:032x}",
        u128::from_ne_bytes(nonce)
    )));
    fs::create_dir(&scratch.0)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&scratch.0, fs::Permissions::from_mode(0o700))?;
    }
    let root = scratch.0.join("sources");
    let first = chrono::NaiveDate::from_ymd_opt(2025, 1, 1).unwrap();
    generate(&root, first)?;
    let boundary = |date: chrono::NaiveDate| {
        Local
            .from_local_datetime(&date.and_hms_opt(0, 0, 0).unwrap())
            .earliest()
            .unwrap()
            .timestamp_millis()
    };
    let original = DateRange {
        start_ms: boundary(first),
        end_ms: boundary(first + chrono::TimeDelta::days(366)),
    };
    let before = rss();
    let service = Service::new(scratch.0.join("cache"), || {});
    let admission = Instant::now();
    while service.poll().is_none() {
        if admission.elapsed() > Duration::from_secs(5) {
            return Err(io::Error::other("initial worker state unavailable"));
        }
        thread::sleep(Duration::from_millis(1));
    }
    service.request_comparison(original, None, None, Granularity::Day);
    assert!(service.enable(vec![root.clone()]));
    assert!(service.enable_codex(vec![root]));
    let import = Instant::now();
    let warm = wait(&service, original, import + Duration::from_secs(180), 2)?;
    let import_ms = import.elapsed().as_secs_f64() * 1000.0;
    black_box(warm);
    assert!(service.stop());
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if service
            .poll()
            .is_some_and(|s| !s.enabled && !s.codex_enabled)
        {
            break;
        }
        if Instant::now() >= deadline {
            return Err(io::Error::other("stop was not observed"));
        }
        thread::sleep(Duration::from_millis(1));
    }
    drop(service);
    // Reader ceiling fixture: production parsers intentionally retain only bounded public names.
    // The isolated normalized ledger is relabelled only after stopping both imports.
    seed_reader_labels(&scratch.0.join("cache/ledger/usage.sqlite3"))?;
    let service = Service::new(scratch.0.join("cache"), || {});
    let after_import = rss();
    let mut times = Vec::new();
    for sample in 1..=5 {
        // QUERY_INTERVAL is part of the service's scheduling; wait outside each wall sample.
        thread::sleep(Duration::from_millis(1100));
        let range = DateRange {
            start_ms: original.start_ms + sample,
            end_ms: original.end_ms,
        };
        let started = Instant::now();
        service.request_comparison(range, None, None, Granularity::Day);
        let snapshot = wait(&service, range, started + Duration::from_secs(30), 102)?;
        times.push(started.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(snapshot.day_models.len(), 37332);
        assert_eq!(snapshot.models.len(), 102);
        assert_eq!(snapshot.daily.len(), 366);
        black_box(snapshot);
    }
    println!("{}",serde_json::to_string_pretty(&json!({
        "fixture":"Synthetic normalized-reader ceiling:37332 canonical events;366 local dates;51 seeded labels per provider;production importer retains fewer public labels",
        "query":"Service::request_comparison;All providers;no model filter;Day;366 dates",
        "actual_dates":366,"actual_groups":102,"actual_cross_rows":37332,
        "samples_ms":times,"min_ms":times.iter().copied().reduce(f64::min),"max_ms":times.iter().copied().reduce(f64::max),
        "mean_ms":times.iter().sum::<f64>()/times.len() as f64,"import_and_first_report_ms":import_ms,
        "process_peak_rss_before_worker_bytes":before,"process_peak_rss_after_import_bytes":after_import,"process_peak_rss_after_queries_bytes":rss(),
        "basis":"Warm-store wall latency includes worker scheduling and1ms observer polling;1100ms interval waits excluded. RSS is process-wide Linux VmHWM, including fixture generator and worker, not per-query allocation;null means unavailable. Full immutable Snapshot consumed by black_box."
    })).unwrap());
    drop(service);
    Ok(())
}
