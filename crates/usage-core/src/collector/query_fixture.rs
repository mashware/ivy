use crate::ledger::Ledger;
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::fs::{self, OpenOptions};
use std::path::PathBuf;

pub(super) const EVENTS: i64 = 1_000_000;
pub(super) const DAY: i64 = 86_400_000;
pub(super) const END: i64 = 1_798_761_600_000;
const MARKER: &str = "synthetic usage query fixture v1\n";

pub(super) fn directory() -> PathBuf {
    let path = PathBuf::from(std::env::var_os("IVY_USAGE_QUERY_FIXTURE").expect(
        "set IVY_USAGE_QUERY_FIXTURE to an absolute, exclusively owned synthetic fixture directory",
    ));
    assert!(path.is_absolute(), "fixture directory must be absolute");
    path
}

#[cfg(target_os = "linux")]
pub(super) fn checked_path() -> PathBuf {
    let directory = directory();
    assert_eq!(
        fs::read_to_string(directory.join(".usage-query-fixture")).unwrap(),
        MARKER,
        "fixture marker does not match"
    );
    let path = directory.join("ledger/usage.sqlite3");
    assert!(
        !fs::symlink_metadata(&path)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    path
}

fn private_directory(path: &std::path::Path) {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(path).unwrap();
}

fn private_file(path: &std::path::Path) -> fs::File {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path).unwrap()
}

fn key(kind: &str, n: i64) -> [u8; 32] {
    Sha256::digest(format!("usage-query-fixture/{kind}/{n}").as_bytes()).into()
}

#[test]
#[ignore = "creates a large synthetic store at the explicitly selected new directory"]
fn seed_fixture() {
    let directory = directory();
    assert!(!directory.exists(), "seed refuses an existing directory");
    for parent in directory.ancestors().skip(1) {
        if let Ok(metadata) = fs::symlink_metadata(parent) {
            assert!(!metadata.file_type().is_symlink(), "symlink ancestor");
        }
    }
    fs::create_dir_all(directory.parent().unwrap()).unwrap();
    private_directory(&directory);
    private_directory(&directory.join("ledger"));
    fs::write(directory.join(".usage-query-fixture"), MARKER).unwrap();
    drop(private_file(&directory.join("lifecycle.lock")));
    let path = directory.join("ledger/usage.sqlite3");
    drop(private_file(&path));
    let mut ledger = Ledger::open_writer(&path).unwrap();
    ledger.upgrade_for_codex().unwrap();
    drop(ledger);
    let mut connection = Connection::open(&path).unwrap();
    connection
        .execute_batch(
            "PRAGMA synchronous=FULL; PRAGMA cache_spill=OFF; PRAGMA cache_size=-4096;
         PRAGMA mmap_size=0; PRAGMA temp_store=MEMORY; PRAGMA max_page_count=327680;",
        )
        .unwrap();
    for n in 0..1000 {
        connection
            .execute(
                "INSERT INTO usage_sources(source_key,root_key,published_fingerprint,
             published_prefix_bytes,coverage,provider) VALUES(?1,?2,?3,1000000,0,0)",
                params![key("source", n), key("root", 0), key("fingerprint", n)],
            )
            .unwrap();
    }
    let models = [
        "claude-sonnet-4-6",
        "claude-opus-4-6",
        "claude-haiku-4-5-20251001",
    ];
    for first in (0..EVENTS).step_by(4096) {
        let transaction = connection.transaction().unwrap();
        {
            let mut keys = transaction
                .prepare("INSERT INTO usage_keys(event_key,first_epoch) VALUES(?1,1)")
                .unwrap();
            let mut observations = transaction
                .prepare(
                    "INSERT INTO usage_observations(event_key,source_key,evidence_key,first_epoch,
                 event_at_ms,model,model_key,uncached_input,cache_read,cache_write,
                 cache_write_1h,output,category_flags,provider)
                 VALUES(?1,?2,?3,1,?4,?5,?6,?7,?8,?9,0,?10,0,0)",
                )
                .unwrap();
            let mut canonical = transaction
                .prepare(
                    "INSERT INTO usage_canonical(event_key,from_epoch,event_at_ms,model,
                 uncached_input,cache_read,cache_write,cache_write_1h,output,category_flags,
                 resolution,provider) VALUES(?1,1,?2,?3,?4,?5,?6,0,?7,0,0,0)",
                )
                .unwrap();
            for n in first..(first + 4096).min(EVENTS) {
                let event = key("event", n);
                let slot = (n * 104729) % EVENTS;
                let at = END - 365 * DAY + slot * (365 * DAY) / EVENTS;
                let model = (n % 10).min(2) as usize;
                let input = 1000 + n % 8000;
                let read = 12000 + n % 60000;
                let write = 2000 + n % 10000;
                let output = 200 + n % 4000;
                keys.execute(params![event]).unwrap();
                for revision in 0..2 {
                    observations
                        .execute(params![
                            event,
                            key("source", n % 1000),
                            key("evidence", n * 2 + revision),
                            at,
                            models[model],
                            key("model", model as i64),
                            input,
                            read,
                            write,
                            output * (revision + 1) / 2
                        ])
                        .unwrap();
                }
                canonical
                    .execute(params![
                        event,
                        at,
                        models[model],
                        input,
                        read,
                        write,
                        output
                    ])
                    .unwrap();
            }
        }
        transaction.commit().unwrap();
    }
    connection
        .execute(
            "UPDATE usage_meta SET published_epoch=1,stable_event_count=?1,last_success_at_ms=?2",
            params![EVENTS, END],
        )
        .unwrap();
    let bytes = fs::metadata(&path).unwrap().len();
    println!(
        "{}",
        serde_json::json!({"fixture":path,"events":EVENTS,
        "observations":2*EVENTS,"bytes":bytes,"bytes_per_event":bytes as f64/EVENTS as f64})
    );
}
