use super::*;
use crate::accounting::Counts;
use crate::collector::{GroupKind, Model};

fn finish(models: Models) -> Vec<Model> {
    let (mut result, mut days, mut overflow) = (Vec::new(), Vec::new(), Vec::new());
    models.finish(&mut result, &mut days, &mut overflow);
    result
}

fn item(provider: Provider, model: Option<&str>, n: i64) -> Contribution {
    Contribution {
        provider,
        at_ms: 0,
        model: model.map(str::to_owned),
        counts: Counts {
            uncached_input: Some(n),
            cache_read: Some(2),
            cache_write: Some(3),
            cache_write_1h: Some(1),
            output: Some(4),
            reasoning_output: Some(1),
            ..Counts::default()
        },
        resolution: Resolution::Resolved,
    }
}

// Direct reducer fixture: current importer allowlists do not produce this cardinality.
#[test]
fn unordered_selection_matches_independent_sorted_groups_and_conserves_totals() {
    for provider in [Provider::Claude, Provider::Codex] {
        let catalog = Catalog::bundled();
        let mut rows: Vec<_> = (0..55)
            .rev()
            .map(|i| item(provider, Some(&format!("model-{i:02}")), i + 1))
            .collect();
        rows.push(item(provider, None, 7));
        rows.push(item(provider, Some("Unknown model"), 11));
        rows.push(item(provider, Some("model-00"), 13));
        rows.push(item(provider, Some("model-54"), 17));
        let mut partial = item(provider, Some("model-54"), 19);
        partial.counts.output = None;
        partial.resolution = Resolution::Conflicted;
        rows.push(partial);

        let mut groups: BTreeMap<Option<String>, Vec<Contribution>> = BTreeMap::new();
        let mut models = Models::new(provider);
        for row in rows {
            groups
                .entry(row.model.clone())
                .or_default()
                .push(Contribution {
                    provider: row.provider,
                    at_ms: row.at_ms,
                    model: row.model.clone(),
                    counts: row.counts,
                    resolution: row.resolution,
                });
            models.add(row, catalog, Granularity::Day);
            assert!(models.len() <= 50);
        }
        assert_eq!(models.len(), 50);
        let mut expected = Vec::new();
        let mut other = Accumulator::default();
        for (index, (key, group)) in groups.into_iter().enumerate() {
            let mut total = Accumulator::default();
            for row in &group {
                total.add(row, catalog);
            }
            if index < 50 {
                expected.push(Model {
                    provider,
                    group: if key.is_some() {
                        GroupKind::Named
                    } else {
                        GroupKind::Unknown
                    },
                    label: key.unwrap_or_else(|| "Unknown model".into()),
                    totals: total.finish(),
                });
            } else {
                for row in &group {
                    other.add(row, catalog);
                }
            }
        }
        expected.push(Model {
            provider,
            group: GroupKind::Other,
            label: "Other models".into(),
            totals: other.finish(),
        });
        let actual = finish(models);
        assert_eq!(actual.len(), 51);
        for (actual, expected) in actual.iter().zip(&expected) {
            assert_eq!(actual, expected);
        }
        assert_eq!(actual[0].label, "Unknown model");
        assert_eq!(actual[1].label, "Unknown model");
        assert_eq!(actual[0].totals.tokens, 16);
        assert_eq!(actual[1].totals.tokens, 20);
        let remainder = &actual[50].totals;
        assert!(remainder.partial && remainder.output_known && remainder.reasoning_output_known);
        assert!(remainder.estimate.is_none());
        assert_eq!(
            actual.iter().map(|m| m.totals.uncached_input).sum::<u128>(),
            1607
        );
        assert_eq!(
            actual.iter().map(|m| m.totals.cache_read).sum::<u128>(),
            120
        );
        assert_eq!(
            actual.iter().map(|m| m.totals.cache_write).sum::<u128>(),
            180
        );
        assert_eq!(actual.iter().map(|m| m.totals.output).sum::<u128>(), 236);
        assert_eq!(
            actual
                .iter()
                .map(|m| m.totals.reasoning_output)
                .sum::<u128>(),
            60
        );
        assert_eq!(actual.iter().map(|m| m.totals.tokens).sum::<u128>(), 2143);
        if provider == Provider::Codex {
            assert!(actual.iter().all(|m| m.totals.estimate.is_none()));
        }
    }
}

#[test]
fn exact_boundary_has_no_remainder_and_codex_never_uses_claude_prices() {
    let mut models = Models::new(Provider::Codex);
    for i in 0..49 {
        models.add(
            item(Provider::Codex, Some(&format!("m{i:02}")), 1),
            Catalog::bundled(),
            Granularity::Day,
        );
    }
    models.add(
        item(Provider::Codex, Some("claude-sonnet-4-6"), 100),
        Catalog::bundled(),
        Granularity::Day,
    );
    assert_eq!(models.len(), 50);
    let result = finish(models);
    assert_eq!(result.len(), 50);
    let priced_name = result
        .iter()
        .find(|m| m.label == "claude-sonnet-4-6")
        .unwrap();
    assert_eq!(priced_name.totals.tokens, 109);
    assert!(priced_name.totals.estimate.is_none());
}

#[test]
fn overflowed_evicted_model_remains_unavailable_in_remainder() {
    let catalog: Catalog = serde_json::from_str(r#"{"version":"test","source":"test","models":{"z-priced":{"input":1000000000000,"cache_read":0,"cache_write_5m":0,"cache_write_1h":0,"output":0}}}"#).unwrap();
    let mut models = Models::default();
    for _ in 0..25 {
        models.add(
            item(Provider::Claude, Some("z-priced"), i64::MAX),
            &catalog,
            Granularity::Day,
        );
    }
    for i in 0..50 {
        models.add(
            item(Provider::Claude, Some(&format!("a{i:02}")), 1),
            &catalog,
            Granularity::Day,
        );
    }
    let result = finish(models);
    let other = result.last().unwrap();
    assert_eq!(other.label, "Other models");
    assert_eq!(other.totals.uncached_input, 25 * i64::MAX as u128);
    assert!(other.totals.estimate.is_none());
}

#[test]
fn evicted_priced_zero_and_unknown_form_a_partial_zero() {
    let catalog = Catalog::bundled();
    let mut models = Models::default();
    let mut zero = item(Provider::Claude, Some("claude-sonnet-4-6"), 0);
    zero.counts = Counts {
        uncached_input: Some(0),
        cache_read: Some(0),
        cache_write: Some(0),
        cache_write_1h: Some(0),
        output: Some(0),
        ..Counts::default()
    };
    models.add(zero, catalog, Granularity::Day);
    models.add(
        item(Provider::Claude, Some("zz-unknown"), 5),
        catalog,
        Granularity::Day,
    );
    for i in 0..50 {
        models.add(
            item(Provider::Claude, Some(&format!("a{i:02}")), 1),
            catalog,
            Granularity::Day,
        );
    }
    let result = finish(models);
    let other = result.last().unwrap();
    assert_eq!(other.label, "Other models");
    assert_eq!(other.totals.tokens, 14);
    let cost = other.totals.estimate.as_ref().unwrap();
    assert_eq!(cost.usd, 0.0);
    assert!(cost.partial);
}

#[test]
fn evicted_conflict_marks_remainder_partial() {
    let catalog = Catalog::bundled();
    let mut models = Models::default();
    let mut conflicted = item(Provider::Claude, Some("z-conflicted"), 42);
    conflicted.resolution = Resolution::Conflicted;
    models.add(conflicted, catalog, Granularity::Day);
    for i in 0..50 {
        models.add(
            item(Provider::Claude, Some(&format!("a{i:02}")), 1),
            catalog,
            Granularity::Day,
        );
    }
    let result = finish(models);
    let other = result.last().unwrap();
    assert_eq!(other.label, "Other models");
    assert_eq!(other.totals.tokens, 51);
    assert!(other.totals.partial);
}

#[test]
fn scrambled_ledger_summary_matches_sorted_reference_across_calendar_and_filters() {
    use super::super::DateRange;
    use rusqlite::{Connection, params};

    struct Fixture(std::path::PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).unwrap();
        }
    }
    let mut nonce = [0_u8; 8];
    getrandom::fill(&mut nonce).unwrap();
    let fixture = Fixture(std::env::temp_dir().canonicalize().unwrap().join(format!(
        "ivy-summary-parity-{:016x}",
        u64::from_le_bytes(nonce)
    )));
    std::fs::create_dir(&fixture.0).unwrap();
    let path = fixture.0.join("usage.sqlite");
    let mut ledger = Ledger::open_writer(&path).unwrap();
    ledger.upgrade_for_codex().unwrap();
    drop(ledger);

    let first = DateTime::parse_from_rfc3339("2026-10-30T12:00:00Z")
        .unwrap()
        .timestamp_millis();
    let last = DateTime::parse_from_rfc3339("2026-11-02T12:00:00Z")
        .unwrap()
        .timestamp_millis();
    let mut rows = [
        item(Provider::Claude, Some("claude-sonnet-4-6"), 100),
        item(Provider::Claude, Some("claude-sonnet-4-6"), 200),
        item(Provider::Claude, None, 7),
        item(Provider::Claude, Some("Unknown model"), 11),
        item(Provider::Codex, Some("claude-sonnet-4-6"), 300),
        item(Provider::Codex, Some("gpt-5.3-codex"), 400),
    ];
    for (index, row) in rows.iter_mut().enumerate() {
        row.at_ms = if index % 2 == 0 { first } else { last };
    }
    rows[3].counts.output = None;
    rows[3].resolution = Resolution::Conflicted;
    rows[5].counts.reasoning_output = None;
    let connection = Connection::open(&path).unwrap();
    for index in [5, 2, 0, 4, 3, 1] {
        let row = &rows[index];
        let counts = row.counts;
        connection
            .execute(
                "INSERT INTO usage_canonical(event_key,from_epoch,event_at_ms,model,
             uncached_input,cache_read,cache_write,cache_write_1h,output,category_flags,
             resolution,provider,reasoning_output)
             VALUES(?1,1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
                params![
                    [index as u8; 32],
                    row.at_ms,
                    row.model,
                    counts.uncached_input,
                    counts.cache_read,
                    counts.cache_write,
                    counts.cache_write_1h,
                    counts.output,
                    counts.flags,
                    row.resolution as i64,
                    row.provider as i64,
                    counts.reasoning_output
                ],
            )
            .unwrap();
    }
    connection
        .execute(
            "UPDATE usage_meta SET published_epoch=1,stable_event_count=6",
            [],
        )
        .unwrap();
    drop(connection);
    let mut ledger = Ledger::open_reader(&path).unwrap();
    let mut sorted: Vec<_> = rows.iter().collect();
    sorted.sort_by_key(|row| (row.at_ms, row.provider as i64, row.model.clone()));
    let catalog = Catalog::bundled();
    for (provider, model, expected_tokens) in [
        (None, None, 1068),
        (Some(Provider::Claude), None, 350),
        (Some(Provider::Codex), None, 718),
        (None, Some("claude-sonnet-4-6"), 627),
        (Some(Provider::Claude), Some("claude-sonnet-4-6"), 318),
        (Some(Provider::Codex), Some("claude-sonnet-4-6"), 309),
        (Some(Provider::Claude), Some("Unknown model"), 32),
        (Some(Provider::Codex), Some("gpt-5.3-codex"), 409),
    ] {
        for granularity in [Granularity::Day, Granularity::Hour, Granularity::Month] {
            let request = Request {
                range: DateRange {
                    start_ms: first - 1,
                    end_ms: last + 1,
                },
                provider,
                model: model.map(str::to_owned),
                granularity,
            };
            let actual = read(&mut ledger, &request, Arc::default())
                .unwrap()
                .snapshot;
            let mut overall = Accumulator::default();
            let mut days = BTreeMap::<NaiveDate, Accumulator>::new();
            let mut periods = BTreeMap::<String, Accumulator>::new();
            let mut models = BTreeMap::<(i64, Option<String>), Accumulator>::new();
            for row in &sorted {
                if matches!(provider, Some(selected) if selected != row.provider) {
                    continue;
                }
                if matches!(model, Some(selected) if selected != row.model.as_deref().unwrap_or("Unknown model"))
                {
                    continue;
                }
                overall.add(row, catalog);
                let local = DateTime::<Utc>::from_timestamp_millis(row.at_ms)
                    .unwrap()
                    .with_timezone(&Local);
                match granularity {
                    Granularity::Day => days
                        .entry(local.date_naive())
                        .or_default()
                        .add(row, catalog),
                    Granularity::Hour | Granularity::Month => {
                        let format = if granularity == Granularity::Hour {
                            "%Y-%m-%d %H:00 %:z"
                        } else {
                            "%Y-%m"
                        };
                        periods
                            .entry(local.format(format).to_string())
                            .or_default()
                            .add(row, catalog);
                    }
                }
                models
                    .entry((row.provider as i64, row.model.clone()))
                    .or_default()
                    .add(row, catalog);
            }
            assert_eq!(actual.totals.tokens, expected_tokens, "{request:?}");
            assert_eq!(actual.totals, overall.finish(), "{request:?}");
            assert_eq!(
                actual.daily,
                days.into_iter()
                    .map(|(date, total)| Day {
                        date,
                        totals: total.finish()
                    })
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                actual.buckets,
                periods
                    .into_iter()
                    .map(|(label, total)| Bucket {
                        label,
                        totals: total.finish()
                    })
                    .collect::<Vec<_>>()
            );
            assert_eq!(
                actual.models,
                models
                    .into_iter()
                    .map(|((provider, model), total)| Model {
                        provider: if provider == 0 {
                            Provider::Claude
                        } else {
                            Provider::Codex
                        },
                        group: if model.is_some() {
                            GroupKind::Named
                        } else {
                            GroupKind::Unknown
                        },
                        label: model.unwrap_or_else(|| "Unknown model".into()),
                        totals: total.finish(),
                    })
                    .collect::<Vec<_>>()
            );
            if provider.is_none() && model.is_none() {
                let totals = &actual.totals;
                assert_eq!(
                    [
                        totals.uncached_input,
                        totals.cache_read,
                        totals.cache_write,
                        totals.output,
                        totals.reasoning_output,
                        totals.tokens
                    ],
                    [1018, 12, 18, 20, 5, 1068]
                );
                assert!(
                    totals.tokens_known
                        && totals.uncached_input_known
                        && totals.cache_read_known
                        && totals.cache_write_known
                        && totals.output_known
                        && totals.reasoning_output_known
                        && totals.partial
                );
                let calendar_tokens: Vec<_> = if granularity == Granularity::Day {
                    actual.daily.iter().map(|day| day.totals.tokens).collect()
                } else {
                    actual
                        .buckets
                        .iter()
                        .map(|bucket| bucket.totals.tokens)
                        .collect()
                };
                assert_eq!(calendar_tokens, [434, 634]);
            }
        }
    }
}
