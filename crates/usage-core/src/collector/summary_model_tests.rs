use super::*;
use crate::accounting::Counts;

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
        let mut models = Models {
            provider,
            ..Models::default()
        };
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
            models.add(row, catalog);
            assert!(models.visible.len() <= 50);
        }
        assert_eq!(models.visible.len(), 50);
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
            label: "Other models".into(),
            totals: other.finish(),
        });
        let actual = models.finish();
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
    let mut models = Models {
        provider: Provider::Codex,
        ..Models::default()
    };
    for i in 0..49 {
        models.add(
            item(Provider::Codex, Some(&format!("m{i:02}")), 1),
            Catalog::bundled(),
        );
    }
    models.add(
        item(Provider::Codex, Some("claude-sonnet-4-6"), 100),
        Catalog::bundled(),
    );
    assert_eq!(models.visible.len(), 50);
    let result = models.finish();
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
        models.add(item(Provider::Claude, Some("z-priced"), i64::MAX), &catalog);
    }
    for i in 0..50 {
        models.add(
            item(Provider::Claude, Some(&format!("a{i:02}")), 1),
            &catalog,
        );
    }
    let result = models.finish();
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
    models.add(zero, catalog);
    models.add(item(Provider::Claude, Some("zz-unknown"), 5), catalog);
    for i in 0..50 {
        models.add(
            item(Provider::Claude, Some(&format!("a{i:02}")), 1),
            catalog,
        );
    }
    let result = models.finish();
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
    models.add(conflicted, catalog);
    for i in 0..50 {
        models.add(
            item(Provider::Claude, Some(&format!("a{i:02}")), 1),
            catalog,
        );
    }
    let result = models.finish();
    let other = result.last().unwrap();
    assert_eq!(other.label, "Other models");
    assert_eq!(other.totals.tokens, 51);
    assert!(other.totals.partial);
}
