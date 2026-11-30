use super::*;
use crate::accounting::{Counts, Observation};
use crate::collector::{DateRange, GroupKind};
use crate::ledger::Checkpoint;
use std::path::PathBuf;

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let mut nonce = [0; 8];
        getrandom::fill(&mut nonce).unwrap();
        let path =
            std::env::temp_dir().join(format!("ivy-282-report-{:016x}", u64::from_le_bytes(nonce)));
        std::fs::create_dir(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn counts(n: i64) -> Counts {
    Counts {
        uncached_input: Some(10 * n),
        cache_read: Some(2 * n),
        cache_write: Some(3 * n),
        cache_write_1h: Some(n),
        output: Some(5 * n),
        reasoning_output: Some(n),
        flags: 0,
    }
}
fn timestamp(day: u32) -> i64 {
    chrono::NaiveDate::from_ymd_opt(2026, 1, 1)
        .unwrap()
        .and_hms_opt(12, 0, 0)
        .unwrap()
        .and_utc()
        .timestamp_millis()
        + i64::from(day) * 86_400_000
}
fn contribution(provider: Provider, label: Option<&str>, day: u32, n: i64) -> Contribution {
    Contribution {
        provider,
        model: label.map(str::to_owned),
        at_ms: timestamp(day),
        counts: counts(n),
        resolution: Resolution::Resolved,
    }
}
fn publish(ledger: &mut Ledger, provider: Provider, rows: &[Contribution]) {
    let source = [provider as u8 + 1; 32];
    ledger.begin(source).unwrap();
    let mut observations: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let mut key = [0; 32];
            key[..8].copy_from_slice(&(i as u64).to_be_bytes());
            key[31] = provider as u8;
            Observation {
                provider,
                source_key: source,
                event_key: key,
                evidence_key: key,
                at_ms: Some(row.at_ms),
                model: row.model.clone(),
                model_key: row.model.as_ref().map(|_| [i as u8; 32]),
                counts: row.counts,
            }
        })
        .collect();
    if provider == Provider::Claude {
        observations.push(Observation {
            provider,
            source_key: source,
            event_key: [99; 32],
            evidence_key: [99; 32],
            at_ms: None,
            model: Some("undated".into()),
            model_key: Some([99; 32]),
            counts: counts(1000),
        });
    }
    ledger.stage(&observations).unwrap();
    while !ledger.reconcile_slice().unwrap() {}
    ledger
        .publish(Checkpoint {
            provider,
            root_key: source,
            fingerprint: Some([1; 32]),
            prefix_bytes: 100,
            coverage: 0,
        })
        .unwrap();
}
fn request(granularity: Granularity) -> Request {
    Request {
        range: DateRange {
            start_ms: timestamp(0) - 43_200_000,
            end_ms: timestamp(3),
        },
        provider: None,
        model: None,
        granularity,
    }
}
fn components(t: &Totals) -> [u128; 6] {
    [
        t.uncached_input,
        t.cache_read,
        t.cache_write,
        t.output,
        t.reasoning_output,
        t.tokens,
    ]
}

#[test]
fn dated_cross_preserves_hand_derived_components_and_provider_model_marginals() {
    let fixture = Fixture::new();
    let mut ledger = Ledger::open_writer(&fixture.0.join("usage.sqlite")).unwrap();
    ledger.upgrade_for_codex().unwrap();
    publish(
        &mut ledger,
        Provider::Claude,
        &[
            contribution(Provider::Claude, Some("claude-sonnet-4-6"), 0, 1),
            contribution(Provider::Claude, Some("claude-sonnet-4-6"), 1, 2),
            contribution(Provider::Claude, Some("claude-haiku-4-5-20251001"), 1, 3),
        ],
    );
    publish(
        &mut ledger,
        Provider::Codex,
        &[
            contribution(Provider::Codex, Some("claude-sonnet-4-6"), 0, 4),
            contribution(Provider::Codex, None, 1, 5),
        ],
    );
    let reading = read(&mut ledger, &request(Granularity::Day), Arc::default()).unwrap();
    assert!(reading.partial, "undated events are coverage evidence only");
    let report = reading.snapshot;
    assert_eq!(components(&report.totals), [150, 30, 45, 75, 15, 300]);
    assert_eq!(report.models.len(), 4);
    assert!((report.totals.estimate.as_ref().unwrap().usd - 0.0004764).abs() < 1e-15);
    assert!(report.totals.estimate.as_ref().unwrap().partial);
    assert!(report.totals.estimate_causes.missing_rate);
    assert!(!report.totals.estimate_causes.missing_counts);
    assert_eq!(report.day_models.len(), 5);
    assert!(report.model_overflow.is_empty());
    assert_eq!(
        components(&report.daily[0].totals),
        [50, 10, 15, 25, 5, 100]
    );
    assert_eq!(
        components(&report.daily[1].totals),
        [100, 20, 30, 50, 10, 200]
    );
    for day in &report.daily {
        let sum = report
            .day_models
            .iter()
            .filter(|row| row.date == day.date)
            .fold([0; 6], |mut sum, row| {
                for (a, b) in sum.iter_mut().zip(components(&row.totals)) {
                    *a += b;
                }
                sum
            });
        assert_eq!(sum, components(&day.totals));
        let cost: f64 = report
            .day_models
            .iter()
            .filter(|row| row.date == day.date)
            .filter_map(|row| row.totals.estimate.as_ref())
            .map(|cost| cost.usd)
            .sum();
        assert!((cost - day.totals.estimate.as_ref().unwrap().usd).abs() < 1e-15);
    }
    for (index, model) in report.models.iter().enumerate() {
        let sum = report
            .day_models
            .iter()
            .filter(|row| usize::from(row.group_index) == index)
            .fold([0; 6], |mut sum, row| {
                for (a, b) in sum.iter_mut().zip(components(&row.totals)) {
                    *a += b;
                }
                sum
            });
        assert_eq!(sum, components(&model.totals));
        if model.provider == Provider::Codex {
            assert!(model.totals.estimate_causes.missing_rate);
        }
    }
    let mut scoped = request(Granularity::Day);
    scoped.provider = Some(Provider::Claude);
    scoped.model = Some("claude-sonnet-4-6".into());
    let scoped = read(&mut ledger, &scoped, Arc::default()).unwrap().snapshot;
    assert_eq!(scoped.models.len(), 1);
    assert_eq!(scoped.day_models.len(), 2);
    assert_eq!(scoped.totals.tokens, 60);
    for granularity in [Granularity::Hour, Granularity::Month] {
        let other = read(&mut ledger, &request(granularity), Arc::default())
            .unwrap()
            .snapshot;
        assert!(other.day_models.is_empty());
        assert!(other.daily.is_empty());
        assert_eq!(other.totals, report.totals);
    }
}

#[test]
fn admission_is_shared_across_days_unknown_and_literal_other_remain_distinct() {
    let mut groups = Models::default();
    groups.add(
        contribution(Provider::Claude, None, 0, 1),
        Catalog::bundled(),
        Granularity::Day,
    );
    groups.add(
        contribution(Provider::Claude, Some("Other models"), 1, 2),
        Catalog::bundled(),
        Granularity::Day,
    );
    for index in 0..50 {
        let label = format!("a-model-{index:02}");
        groups.add(
            contribution(Provider::Claude, Some(&label), index % 2, 3),
            Catalog::bundled(),
            Granularity::Day,
        );
    }
    groups.add(
        contribution(Provider::Claude, Some("claude-sonnet-4-6"), 1, 1_000_000),
        Catalog::bundled(),
        Granularity::Day,
    );
    let (mut models, mut days, mut overflow) = (Vec::new(), Vec::new(), Vec::new());
    groups.finish(&mut models, &mut days, &mut overflow);
    assert_eq!(models.len(), 51);
    assert_eq!(overflow, [Provider::Claude]);
    assert_eq!(models[0].group, GroupKind::Unknown);
    assert_eq!(models[1].group, GroupKind::Named);
    assert_eq!(models[1].label, "Other models");
    assert_eq!(models[50].group, GroupKind::Other);
    assert_eq!(models[50].totals.tokens, 20_000_120);
    assert!(!models.iter().any(|m| m.label == "claude-sonnet-4-6"));
    assert!(models[50].totals.estimate.as_ref().unwrap().usd > 50.0);
    let remainder: Vec<_> = days.iter().filter(|row| row.group_index == 50).collect();
    assert_eq!(remainder.len(), 2);
    assert_eq!(remainder[0].totals.tokens, 60);
    assert_eq!(remainder[1].totals.tokens, 20_000_060);
    assert!(
        days.iter()
            .all(|row| usize::from(row.group_index) < models.len())
    );
}

#[test]
fn max_cross_has_shared_metadata_and_sparse_rows_only() {
    let (mut models, mut days, mut overflow) = (Vec::new(), Vec::new(), Vec::new());
    for provider in [Provider::Claude, Provider::Codex] {
        let mut groups = Models::new(provider);
        for index in 0..51 {
            let label = format!("a-model-{index:02}");
            for day in 0..366 {
                groups.add(
                    contribution(provider, Some(&label), day, 1),
                    Catalog::bundled(),
                    Granularity::Day,
                );
            }
        }
        groups.finish(&mut models, &mut days, &mut overflow);
    }
    assert_eq!(models.len(), 102);
    assert_eq!(days.len(), 37_332);
    assert_eq!(overflow, [Provider::Claude, Provider::Codex]);
    assert!(days.iter().all(|row| row.group_index < 102));
    assert!(
        std::mem::size_of::<crate::collector::DayModel>() <= std::mem::size_of::<Totals>() + 16
    );
    let mut sparse = Models::default();
    sparse.add(
        contribution(Provider::Claude, Some("one"), 365, 1),
        Catalog::bundled(),
        Granularity::Day,
    );
    let (mut models, mut days, mut overflow) = (Vec::new(), Vec::new(), Vec::new());
    sparse.finish(&mut models, &mut days, &mut overflow);
    assert_eq!(days.len(), 1);
    assert_eq!(models.len(), 1);
    assert!(overflow.is_empty());
}

// Direct reducer cardinality exceeds importer allowlists to exercise eviction boundaries.
#[test]
fn unordered_eviction_keeps_final_dated_identities_and_all_provenance() {
    let catalog: Catalog = serde_json::from_str(r#"{"version":"test","source":"test","models":{"z-priced":{"input":1000000000000,"cache_read":0,"cache_write_5m":0,"cache_write_1h":0,"output":0}}}"#).unwrap();
    for order in 0..3 {
        let (mut models, mut days, mut overflow) = (Vec::new(), Vec::new(), Vec::new());
        let mut expected_days = Vec::new();
        for provider in [Provider::Claude, Provider::Codex] {
            let mut rows: Vec<_> = (0..55)
                .map(|i| {
                    contribution(
                        provider,
                        Some(&format!("a-model-{i:02}")),
                        i % 2,
                        i64::from(i + 1),
                    )
                })
                .collect();
            for label in [None, Some("Unknown model"), Some("Other models")] {
                rows.push(contribution(provider, label, 0, 2));
                rows.push(contribution(provider, label, 1, 3));
            }
            for _ in 0..25 {
                let mut row = contribution(provider, Some("z-priced"), 0, 1);
                row.counts.uncached_input = Some(i64::MAX);
                rows.push(row);
            }
            let mut incomplete = contribution(provider, Some("z-conflicted"), 1, 7);
            incomplete.counts.output = None;
            incomplete.resolution = Resolution::Conflicted;
            rows.push(incomplete);
            match order {
                1 => rows.reverse(),
                2 => rows.rotate_left(37),
                _ => {}
            }
            let admitted: std::collections::BTreeSet<_> = rows
                .iter()
                .map(|row| row.model.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .take(50)
                .collect();
            let offset = models.len() as u16;
            let mut expected = BTreeMap::<(NaiveDate, u16), Accumulator>::new();
            let mut groups = Models::new(provider);
            for row in rows {
                let index = admitted
                    .iter()
                    .position(|key| *key == row.model)
                    .unwrap_or(50) as u16;
                let date = DateTime::<Utc>::from_timestamp_millis(row.at_ms)
                    .unwrap()
                    .with_timezone(&Local)
                    .date_naive();
                expected
                    .entry((date, offset + index))
                    .or_default()
                    .add(&row, &catalog);
                groups.add(row, &catalog, Granularity::Day);
                assert!(groups.len() <= 50);
            }
            groups.finish(&mut models, &mut days, &mut overflow);
            for (index, key) in admitted.iter().enumerate() {
                let model = &models[usize::from(offset) + index];
                assert_eq!(model.provider, provider);
                assert_eq!(
                    model.group,
                    if key.is_some() {
                        GroupKind::Named
                    } else {
                        GroupKind::Unknown
                    }
                );
                assert_eq!(model.label, key.as_deref().unwrap_or("Unknown model"));
            }
            expected_days.extend(expected.into_iter().map(|((date, group_index), total)| {
                crate::collector::DayModel {
                    date,
                    group_index,
                    totals: total.finish(),
                }
            }));
        }
        days.sort_by_key(|row| (row.date, row.group_index));
        expected_days.sort_by_key(|row| (row.date, row.group_index));
        assert_eq!(days, expected_days, "visit order {order}");
        assert_eq!(overflow, [Provider::Claude, Provider::Codex]);
        for index in [50, 101] {
            assert_eq!(models[index].group, GroupKind::Other);
            let crosses: Vec<_> = days
                .iter()
                .filter(|row| usize::from(row.group_index) == index)
                .collect();
            assert_eq!(crosses.len(), 2);
            assert_eq!(
                crosses.iter().map(|row| row.totals.tokens).sum::<u128>(),
                models[index].totals.tokens
            );
            let overflow_day = &crosses[0].totals;
            let partial_day = &crosses[1].totals;
            assert!(partial_day.partial && partial_day.estimate_causes.missing_counts);
            assert!(partial_day.estimate_causes.missing_rate);
            assert_eq!(
                overflow_day.estimate_causes.arithmetic_overflow,
                index == 50
            );
            assert!(overflow_day.estimate.is_none());
        }
    }
}
