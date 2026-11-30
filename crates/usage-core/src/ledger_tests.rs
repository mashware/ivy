use super::*;

use std::path::PathBuf;

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let mut nonce = [0u8; 8];
        getrandom::fill(&mut nonce).unwrap();
        let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "ivy-usage-ledger-{:016x}",
            u64::from_le_bytes(nonce)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> PathBuf {
        self.0.join("usage.sqlite")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn observation(
    key: u32,
    source: Key,
    evidence: u32,
    input: Option<i64>,
    output: i64,
) -> Observation {
    fn key_bytes(counter: u32) -> Key {
        let mut bytes = [0; 32];
        bytes[..4].copy_from_slice(&counter.to_be_bytes());
        bytes
    }

    Observation {
        provider: Provider::Claude,
        event_key: key_bytes(key),
        source_key: source,
        evidence_key: key_bytes(evidence),
        at_ms: Some(1000),
        model: Some("claude-sonnet-4-6".to_owned()),
        model_key: Some([4; 32]),
        counts: Counts {
            uncached_input: input,
            cache_read: Some(30),
            cache_write: Some(10),
            cache_write_1h: Some(0),
            output: Some(output),
            ..Counts::default()
        },
    }
}

fn publish(ledger: &mut Ledger, fingerprint: Key) {
    while !ledger.reconcile_slice().unwrap() {}
    ledger
        .publish(Checkpoint {
            provider: Provider::Claude,
            root_key: [8; 32],
            fingerprint: Some(fingerprint),
            prefix_bytes: 1000,
            coverage: 0,
        })
        .unwrap();
    ledger
        .mark_provider_refresh_success(Provider::Claude, 42)
        .unwrap();
}

fn read(ledger: &mut Ledger) -> Vec<(Resolution, Option<i128>)> {
    let mut daily = Vec::new();
    ledger
        .visit(0, 10000, Arc::default(), |item| {
            assert_eq!(item.at_ms, 1000);
            assert_eq!(
                item.model.as_deref(),
                (item.resolution == Resolution::Resolved).then_some("claude-sonnet-4-6")
            );
            daily.push((item.resolution, item.counts.known_tokens()));
            Ok(())
        })
        .unwrap();
    daily
}

#[test]
fn pending_epoch_is_invisible_and_recovery_reopens_old_versions() {
    let fixture = Fixture::new();
    let path = fixture.path();
    assert!(matches!(Ledger::open_reader(&path), Err(Error::Missing)));
    fs::File::create(&path).unwrap();
    let source = [7; 32];
    let mut writer = Ledger::open_writer(&path).unwrap();
    writer.begin(source).unwrap();
    let base = observation(1, source, 1, Some(100), 20);
    writer.stage(&[base.clone(), base.clone()]).unwrap();
    publish(&mut writer, [1; 32]);

    let mut reader = Ledger::open_reader(&path).unwrap();
    assert_eq!(read(&mut reader), [(Resolution::Resolved, Some(160))]);
    assert!(reader.begin([9; 32]).is_err());
    let store_id = writer.info().unwrap().store_id;

    writer.begin(source).unwrap();
    writer
        .stage(&[
            observation(1, source, 2, Some(100), 40),
            observation(2, source, 1, Some(100), 40),
        ])
        .unwrap();
    while !writer.reconcile_slice().unwrap() {}
    assert_eq!(read(&mut reader), [(Resolution::Resolved, Some(160))]);
    drop(writer);

    let mut writer = Ledger::open_writer(&path).unwrap();
    while !writer.recover_slice().unwrap() {}
    assert_eq!(writer.info().unwrap().store_id, store_id);
    assert_eq!(writer.info().unwrap().published_epoch, 1);
    assert_eq!(
        writer.checkpoint(source).unwrap().unwrap().fingerprint,
        Some([1; 32])
    );
    writer.begin(source).unwrap();
    writer.stage(&[base]).unwrap();
    publish(&mut writer, [2; 32]);
    assert_eq!(read(&mut reader), [(Resolution::Resolved, Some(160))]);
}

#[test]
fn revision_cursor_preserves_conflict_across_null_and_slice_boundaries() {
    let fixture = Fixture::new();
    let path = fixture.path();
    let a = [7; 32];
    let b = [8; 32];
    for (first, second) in [(a, b), (b, a)] {
        let path = path.with_extension(format!("{}.sqlite", first[0]));
        let mut ledger = Ledger::open_writer(&path).unwrap();
        for source in [first, second] {
            ledger.begin(source).unwrap();
            if source == a {
                let mut evidence: Vec<_> = (0..u32::try_from(WRITE_BATCH).unwrap())
                    .map(|id| observation(1, source, id, None, 10))
                    .collect();
                evidence.push(observation(1, source, 700, Some(100), 20));
                evidence.push(observation(1, source, 701, Some(110), 20));
                ledger.stage(&evidence).unwrap();
            } else {
                ledger
                    .stage(&[observation(1, source, 0, Some(110), 10)])
                    .unwrap();
            }
            publish(&mut ledger, source);
        }
        drop(ledger);
        let mut reader = Ledger::open_reader(&path).unwrap();
        assert_eq!(read(&mut reader), [(Resolution::Conflicted, None)]);
    }
}

#[test]
fn future_versions_and_wal_sidecars_are_refused() {
    let fixture = Fixture::new();
    let path = fixture.path();
    let ledger = Ledger::open_writer(&path).unwrap();
    ledger
        .connection
        .pragma_update(None, "user_version", VERSION + 1)
        .unwrap();
    drop(ledger);
    assert!(matches!(
        Ledger::open_reader(&path),
        Err(Error::FutureVersion)
    ));
    assert!(matches!(
        Ledger::open_writer(&path),
        Err(Error::FutureVersion)
    ));

    fs::File::create(sidecar(&path, "-shm")).unwrap();
    assert!(matches!(Ledger::open_writer(&path), Err(Error::Invalid)));
}

#[test]
fn failed_commit_against_pinned_reader_does_not_publish() {
    let fixture = Fixture::new();
    let path = fixture.path();
    let mut writer = Ledger::open_writer(&path).unwrap();
    let source = [7; 32];
    writer.begin(source).unwrap();
    writer
        .stage(&[observation(1, source, 1, Some(100), 20)])
        .unwrap();
    publish(&mut writer, [1; 32]);
    writer.begin(source).unwrap();
    writer
        .stage(&[observation(1, source, 2, Some(100), 40)])
        .unwrap();
    while !writer.reconcile_slice().unwrap() {}

    let mut reader = Ledger::open_reader(&path).unwrap();
    let pinned = reader.connection.transaction().unwrap();
    let pinned_meta = info(&pinned).unwrap();
    assert_eq!(pinned_meta.published_epoch, 1);
    let new_checkpoint = Checkpoint {
        provider: Provider::Claude,
        root_key: [8; 32],
        fingerprint: Some([2; 32]),
        prefix_bytes: 2000,
        coverage: 0,
    };
    let result = writer.publish(new_checkpoint.clone());
    assert!(
        matches!(result, Err(Error::Sql(error)) if error.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy))
    );
    assert_eq!(info(&pinned).unwrap().last_success_at_ms, Some(42));
    pinned.commit().unwrap();
    assert_eq!(read(&mut reader), [(Resolution::Resolved, Some(160))]);
    writer.publish(new_checkpoint).unwrap();
    assert_eq!(writer.info().unwrap().last_success_at_ms, Some(42));
    writer
        .mark_provider_refresh_success(Provider::Claude, 43)
        .unwrap();
    assert_eq!(writer.info().unwrap().last_success_at_ms, Some(43));
    assert_eq!(read(&mut reader), [(Resolution::Resolved, Some(180))]);
}

#[test]
fn cancellation_and_undated_coverage_preserve_snapshot_identity() {
    let fixture = Fixture::new();
    let path = fixture.path();
    let mut ledger = Ledger::open_writer(&path).unwrap();
    let source = [7; 32];
    ledger.begin(source).unwrap();
    let mut value = observation(1, source, 1, Some(100), 20);
    value.at_ms = None;
    ledger.stage(&[value]).unwrap();
    publish(&mut ledger, [1; 32]);
    let cancelled = ledger.visit(0, 10_000, Arc::new(AtomicBool::new(true)), |_| Ok(()));
    assert!(matches!(cancelled, Err(Error::Cancelled)));
    let coverage = ledger
        .visit(0, 10_000, Arc::default(), |_| {
            panic!("undated row in the requested interval")
        })
        .unwrap();
    assert_eq!(coverage.meta.published_epoch, 1);
    assert_eq!(coverage.for_provider(Provider::Claude).source_count, 1);
    assert!(coverage.undated);
}

#[test]
fn page_limit_failure_recovers_without_eviction() {
    let fixture = Fixture::new();
    let path = fixture.path();
    let mut ledger = Ledger::open_writer(&path).unwrap();
    let source = [7; 32];
    ledger.begin(source).unwrap();
    ledger
        .stage(&[observation(1, source, 1, Some(100), 20)])
        .unwrap();
    publish(&mut ledger, [1; 32]);

    let pages = pragma_number(&ledger.connection, "page_count").unwrap();
    ledger
        .connection
        .pragma_update(None, "max_page_count", pages + 2)
        .unwrap();
    ledger.begin(source).unwrap();
    let pending: Vec<_> = (2..400)
        .map(|id| observation(id, source, 1, Some(100), 20))
        .collect();
    assert!(matches!(ledger.stage(&pending), Err(Error::Limit)));
    assert_eq!(read(&mut ledger), [(Resolution::Resolved, Some(160))]);
    while !ledger.recover_slice().unwrap() {}
    assert_eq!(read(&mut ledger), [(Resolution::Resolved, Some(160))]);
    assert_eq!(ledger.info().unwrap().published_epoch, 1);
}

// A real Claude history filled the 192 MiB store at 169 223 events (≈1.19 KB each, two
// observations per event), a sixth of the event ceiling: the page ceiling must be sized from the
// bytes an event really takes, never assumed. D127.
#[test]
fn page_ceiling_fits_the_event_ceiling_at_the_bytes_an_event_takes() {
    const EVENTS: u32 = 20_000;
    const FIELD_BYTES_PER_EVENT: u64 = 1_190;
    let fixture = Fixture::new();
    let path = fixture.path();
    let mut ledger = Ledger::open_writer(&path).unwrap();
    let source = [7; 32];
    ledger.begin(source).unwrap();
    ledger
        .stage(&[observation(0, source, 0, Some(100), 20)])
        .unwrap();
    publish(&mut ledger, [1; 32]);
    let before = pragma_number(&ledger.connection, "page_count").unwrap();

    ledger.begin(source).unwrap();
    for chunk in (1..=EVENTS).collect::<Vec<_>>().chunks(500) {
        let batch: Vec<_> = chunk
            .iter()
            .flat_map(|&id| {
                [
                    observation(id, source, 2 * id, Some(100), 20),
                    observation(id, source, 2 * id + 1, Some(100), 20),
                ]
            })
            .collect();
        ledger.stage(&batch).unwrap();
    }
    publish(&mut ledger, [2; 32]);
    let after = pragma_number(&ledger.connection, "page_count").unwrap();

    let measured = (after - before) * PAGE_SIZE / u64::from(EVENTS);
    let per_event = measured.max(FIELD_BYTES_PER_EVENT);
    assert!(
        MAX_PAGES * PAGE_SIZE >= per_event * MAX_EVENTS as u64,
        "{MAX_PAGES} pages hold {} events of {per_event} bytes, not {MAX_EVENTS}",
        MAX_PAGES * PAGE_SIZE / per_event
    );
    assert_eq!(
        pragma_number(&ledger.connection, "max_page_count").unwrap(),
        MAX_PAGES
    );
}

#[test]
fn no_spill_delete_journal_stays_inside_its_original_page_envelope() {
    let fixture = Fixture::new();
    let path = fixture.path();
    let mut ledger = Ledger::open_writer(&path).unwrap();
    let source = [7; 32];
    ledger.begin(source).unwrap();
    let pending: Vec<_> = (0..20_000)
        .map(|id| observation(id, source, 1, Some(100), 20))
        .collect();
    ledger.stage(&pending).unwrap();
    let original_size = fs::metadata(&path).unwrap().len();
    let original_pages = pragma_number(&ledger.connection, "page_count").unwrap();
    assert!(original_size > 4 * 1024 * 1024);
    let transaction = ledger.connection.transaction().unwrap();
    transaction
        .execute("UPDATE usage_observations SET output=output+1", [])
        .unwrap();

    let journal = sidecar(&path, "-journal");
    let journal_size = fs::metadata(&journal).unwrap().len();
    assert_eq!(original_size, fs::metadata(&path).unwrap().len());
    assert!(journal_size > 4 * 1024 * 1024);
    assert!(journal_size <= original_pages * (PAGE_SIZE + 8) + 65_536);
    transaction.rollback().unwrap();
    assert!(!journal.exists());
    let output: i64 = ledger
        .connection
        .query_row("SELECT MAX(output) FROM usage_observations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(output, 20);
}

#[test]
fn upgrade_preserves_claude_and_reconciles_codex_reasoning_independently() {
    let fixture = Fixture::new();
    let path = fixture.path();
    let mut writer = Ledger::open_writer(&path).unwrap();
    let claude_source = [1; 32];
    let codex_source = [2; 32];

    writer.begin(claude_source).unwrap();
    writer
        .stage(&[observation(1, claude_source, 1, Some(100), 20)])
        .unwrap();
    assert!(matches!(writer.upgrade_for_codex(), Err(Error::Invalid)));
    publish(&mut writer, [3; 32]);
    assert_eq!(checked_version(&writer.connection).unwrap(), 1);

    let mut reader = Ledger::open_reader(&path).unwrap();
    assert_eq!(read(&mut reader), [(Resolution::Resolved, Some(160))]);
    writer.upgrade_for_codex().unwrap();
    assert_eq!(checked_version(&writer.connection).unwrap(), 2);

    let mut missing = observation(2, codex_source, 1, Some(70), 20);
    missing.provider = Provider::Codex;
    missing.counts.cache_write = Some(0);
    let mut known = missing.clone();
    known.evidence_key = [6; 32];
    known.counts.reasoning_output = Some(5);
    writer.begin(codex_source).unwrap();
    writer.stage(&[known, missing.clone()]).unwrap();
    while !writer.reconcile_slice().unwrap() {}
    writer
        .publish(Checkpoint {
            provider: Provider::Codex,
            root_key: [8; 32],
            fingerprint: Some([4; 32]),
            prefix_bytes: 1000,
            coverage: 2,
        })
        .unwrap();
    writer
        .mark_provider_refresh_success(Provider::Codex, 99)
        .unwrap();
    assert_eq!(
        writer.checkpoint(codex_source).unwrap().unwrap().provider,
        Provider::Codex
    );

    let mut contribution = None;
    let coverage = reader
        .visit(0, 2000, Arc::new(AtomicBool::new(false)), |row| {
            if row.provider == Provider::Codex {
                contribution = Some(row);
            }
            Ok(())
        })
        .unwrap();
    let contribution = contribution.unwrap();
    assert_eq!(contribution.counts.reasoning_output, Some(5));
    assert_eq!(contribution.counts.known_tokens(), Some(120));
    assert_eq!(coverage.for_provider(Provider::Claude).source_flags, 0);
    assert_eq!(coverage.for_provider(Provider::Codex).source_flags, 2);
    assert_eq!(coverage.meta.last_success_at_ms, Some(42));
    assert_eq!(coverage.meta.codex_last_success_at_ms, Some(99));

    missing.evidence_key = [7; 32];
    missing.counts.reasoning_output = Some(4);
    writer.begin(codex_source).unwrap();
    writer.stage(&[missing]).unwrap();
    while !writer.reconcile_slice().unwrap() {}
    writer
        .publish(Checkpoint {
            provider: Provider::Codex,
            root_key: [8; 32],
            fingerprint: Some([5; 32]),
            prefix_bytes: 1000,
            coverage: 2,
        })
        .unwrap();
    let mut states = Vec::new();
    reader
        .visit(0, 2000, Arc::new(AtomicBool::new(false)), |row| {
            states.push((row.provider, row.resolution, row.counts.known_tokens()));
            Ok(())
        })
        .unwrap();
    states.sort_by_key(|state| state.0 as i64);
    assert_eq!(
        states,
        [
            (Provider::Claude, Resolution::Resolved, Some(160)),
            (Provider::Codex, Resolution::Conflicted, None)
        ]
    );
}

#[test]
fn visit_does_not_require_the_model_index_and_honors_cancellation() {
    let fixture = Fixture::new();
    let mut ledger = Ledger::open_writer(&fixture.path()).unwrap();
    let source = [7; 32];
    ledger.begin(source).unwrap();
    ledger
        .stage(&[observation(1, source, 1, Some(100), 20)])
        .unwrap();
    publish(&mut ledger, [1; 32]);
    ledger
        .connection
        .execute_batch("DROP INDEX usage_canonical_model")
        .unwrap();
    let mut total = 0;
    ledger
        .visit(0, 10000, Arc::default(), |item| {
            total += item.counts.known_tokens().unwrap();
            Ok(())
        })
        .unwrap();
    assert_eq!(total, 160);
    let cancelled = Arc::new(AtomicBool::new(true));
    assert!(matches!(
        ledger.visit(0, 10000, cancelled, |_| {
            panic!("cancelled queries cannot emit totals")
        },),
        Err(Error::Cancelled)
    ));
}

#[test]
fn unordered_visit_emits_each_visible_row_once_with_the_same_coverage() {
    let fixture = Fixture::new();
    let mut ledger = Ledger::open_writer(&fixture.path()).unwrap();
    ledger.upgrade_for_codex().unwrap();
    ledger
        .connection
        .execute(
            "UPDATE usage_meta SET published_epoch=2,stable_event_count=3",
            [],
        )
        .unwrap();
    let versions = [
        (1, 1, Some(2), Some(1200), 101, 0),
        (1, 2, None, Some(1500), 7, 0),
        (2, 3, None, Some(1100), 103, 0),
        (3, 1, Some(3), Some(2500), 11, 0),
        (4, 1, None, Some(1000), 17, 0),
        (5, 1, None, Some(3000), 107, 0),
        (6, 1, None, None, 109, 0),
        (7, 1, None, None, 113, 1),
    ];
    for (key, from, until, at, tokens, provider) in versions {
        ledger
            .connection
            .execute(
                "INSERT INTO usage_canonical
             (event_key,from_epoch,until_epoch,event_at_ms,uncached_input,cache_read,
              cache_write,cache_write_1h,output,category_flags,resolution,provider)
             VALUES(?1,?2,?3,?4,?5,0,0,0,0,0,0,?6)",
                params![[key as u8; 32], from, until, at, tokens, provider],
            )
            .unwrap();
    }
    for provider in 0..=1 {
        ledger.connection.execute(
            "INSERT INTO usage_sources(source_key,root_key,published_prefix_bytes,coverage,provider)
             VALUES(?1,?2,0,?3,?4)",
            params![[provider as u8;32],[8u8;32],provider+1,provider],
        ).unwrap();
    }
    ledger
        .connection
        .execute_batch("PRAGMA reverse_unordered_selects=ON")
        .unwrap();
    let mut values = Vec::new();
    let coverage = ledger
        .visit(1000, 3000, Arc::default(), |item| {
            values.push((item.at_ms, item.counts.known_tokens()));
            Ok(())
        })
        .unwrap();
    values.sort();
    assert_eq!(
        values,
        [(1000, Some(17)), (1500, Some(7)), (2500, Some(11))]
    );
    assert_eq!(coverage.meta.published_epoch, 2);
    assert_eq!(coverage.source_flags, 3);
    for provider in [Provider::Claude, Provider::Codex] {
        assert_eq!(coverage.for_provider(provider).source_count, 1);
        assert!(coverage.for_provider(provider).undated);
    }
}

#[test]
fn last_callback_cancellation_is_checked_and_the_progress_hook_is_removed() {
    let fixture = Fixture::new();
    let mut ledger = Ledger::open_writer(&fixture.path()).unwrap();
    ledger.connection.execute(
        "INSERT INTO usage_canonical(event_key,from_epoch,event_at_ms,output,category_flags,resolution)
         VALUES(?1,0,500,1,0,0)",[[1u8;32]],
    ).unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let mut emitted = 0;
    let result = ledger.visit(0, 1000, Arc::clone(&cancel), |_| {
        emitted += 1;
        cancel.store(true, Ordering::Relaxed);
        Ok(())
    });
    assert_eq!(emitted, 1);
    assert!(matches!(result, Err(Error::Cancelled)));
    let count: i64 = ledger
        .connection
        .query_row(
            "WITH RECURSIVE n(x) AS(VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<5000)
         SELECT COUNT(*) FROM n",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 5000);
}
