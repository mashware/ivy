use super::{Bucket, Cost, Day, Granularity, Model, Provider, Request, Snapshot, Totals};
use crate::accounting::Resolution;
use crate::ledger::{Contribution, Ledger};
use crate::pricing::{Catalog, Estimate, EstimateTotal};
use chrono::{DateTime, Local, NaiveDate, Utc};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[derive(Default)]
struct Accumulator {
    totals: Totals,
    estimates: EstimateTotal,
}

impl Accumulator {
    fn merge(&mut self, other: Self) {
        let left = &mut self.totals;
        let right = other.totals;
        left.uncached_input += right.uncached_input;
        left.cache_read += right.cache_read;
        left.cache_write += right.cache_write;
        left.output += right.output;
        left.reasoning_output += right.reasoning_output;
        left.tokens += right.tokens;
        left.reasoning_output_known |= right.reasoning_output_known;
        left.tokens_known |= right.tokens_known;
        left.uncached_input_known |= right.uncached_input_known;
        left.cache_read_known |= right.cache_read_known;
        left.cache_write_known |= right.cache_write_known;
        left.output_known |= right.output_known;
        left.partial |= right.partial;
        self.estimates.merge(other.estimates);
    }

    fn add(&mut self, item: &Contribution, catalog: &Catalog) {
        let counts = &item.counts;
        self.totals.partial |= !counts.is_complete() || item.resolution == Resolution::Conflicted;
        if let Some(tokens) = counts.known_tokens() {
            self.totals.tokens += tokens as u128;
            self.totals.tokens_known = true;
        }
        self.totals.uncached_input_known |= counts.uncached_input.is_some();
        self.totals.cache_read_known |= counts.cache_read.is_some();
        self.totals.cache_write_known |= counts.cache_write.is_some();
        self.totals.output_known |= counts.output.is_some();
        self.totals.uncached_input += counts.uncached_input.unwrap_or_default() as u128;
        self.totals.cache_read += counts.cache_read.unwrap_or_default() as u128;
        self.totals.cache_write += counts.cache_write.unwrap_or_default() as u128;
        self.totals.reasoning_output_known |= counts.reasoning_output.is_some();
        self.totals.reasoning_output += counts.reasoning_output.unwrap_or_default() as u128;
        self.totals.output += counts.output.unwrap_or_default() as u128;
        self.estimates.add(match item.provider {
            Provider::Claude => catalog.estimate(item.model.as_deref(), counts),
            Provider::Codex => Estimate::Unavailable,
        });
    }

    fn finish(mut self) -> Totals {
        self.totals.estimate = match self.estimates.estimate() {
            Estimate::Unavailable => None,
            Estimate::Partial(price) => Some(Cost {
                usd: price.attodollars() as f64 / 1e18,
                partial: true,
            }),
            Estimate::Complete(price) => Some(Cost {
                usd: price.attodollars() as f64 / 1e18,
                partial: false,
            }),
        };
        self.totals
    }
}

#[derive(Default)]
struct Models {
    provider: Provider,
    visible: BTreeMap<Option<String>, Accumulator>,
    remainder: Accumulator,
    has_remainder: bool,
}

impl Models {
    fn add(&mut self, item: Contribution, catalog: &Catalog) {
        if let Some(total) = self.visible.get_mut(&item.model) {
            total.add(&item, catalog);
            return;
        }
        if self.visible.len() == 50 {
            self.has_remainder = true;
            if self
                .visible
                .last_key_value()
                .is_some_and(|(last, _)| item.model > *last)
            {
                self.remainder.add(&item, catalog);
                return;
            }
            if let Some((_, total)) = self.visible.pop_last() {
                self.remainder.merge(total);
            }
        }
        let mut total = Accumulator::default();
        total.add(&item, catalog);
        self.visible.insert(item.model, total);
    }

    fn finish(self) -> Vec<Model> {
        let mut visible: Vec<_> = self
            .visible
            .into_iter()
            .map(|(label, total)| Model {
                provider: self.provider,
                label: label.unwrap_or_else(|| "Unknown model".into()),
                totals: total.finish(),
            })
            .collect();
        if self.has_remainder {
            visible.push(Model {
                provider: self.provider,
                label: "Other models".into(),
                totals: self.remainder.finish(),
            });
        }
        visible
    }
}

pub(super) struct Summary {
    pub(super) snapshot: Snapshot,
    pub(super) source_counts: [u64; 2],
    pub(super) has_events: bool,
    pub(super) partial: bool,
}

pub(super) fn read(
    ledger: &mut Ledger,
    request: &Request,
    cancel: Arc<AtomicBool>,
) -> crate::ledger::Result<Summary> {
    let range = request.range;
    let catalog = Catalog::bundled();
    let mut days: BTreeMap<NaiveDate, Accumulator> = BTreeMap::new();
    let mut claude_models = Models::default();
    let mut codex_models = Models {
        provider: Provider::Codex,
        ..Models::default()
    };
    let mut buckets = BTreeMap::<(chrono::NaiveDate, u32, i32), (String, Accumulator)>::new();
    let matches_provider =
        |item: &Contribution| request.provider.is_none_or(|p| p == item.provider);
    let mut overall = Accumulator::default();
    let mut has_events = false;
    let coverage = ledger.visit(range.start_ms, range.end_ms, cancel, |item| {
        if !matches_provider(&item)
            || request
                .model
                .as_ref()
                .is_some_and(|m| item.model.as_deref().unwrap_or("Unknown model") != m)
        {
            return Ok(());
        }
        has_events = true;
        if let Some(at) = DateTime::<Utc>::from_timestamp_millis(item.at_ms) {
            let local = at.with_timezone(&Local).fixed_offset();
            if request.granularity == Granularity::Day {
                days.entry(bucket_key(local, Granularity::Day).0)
                    .or_default()
                    .add(&item, catalog);
            } else {
                let key = bucket_key(local, request.granularity);
                buckets
                    .entry(key)
                    .or_insert_with(|| {
                        let label = match request.granularity {
                            Granularity::Hour => local.format("%Y-%m-%d %H:00 %:z").to_string(),
                            Granularity::Month => local.format("%Y-%m").to_string(),
                            Granularity::Day => unreachable!("days use the calendar trend"),
                        };
                        (label, Accumulator::default())
                    })
                    .1
                    .add(&item, catalog);
            }
        }
        overall.add(&item, catalog);
        match item.provider {
            Provider::Claude => claude_models.add(item, catalog),
            Provider::Codex => codex_models.add(item, catalog),
        }
        Ok(())
    })?;
    let totals = overall.finish();
    let (source_flags, undated) =
        request
            .provider
            .map_or((coverage.source_flags, coverage.undated), |provider| {
                let scoped = coverage.for_provider(provider);
                (scoped.source_flags, scoped.undated)
            });
    let partial = totals.partial || source_flags != 0 || undated;
    let summary = Snapshot {
        range: Some(range),
        provider: request.provider,
        model_filter: request.model.clone(),
        granularity: request.granularity,
        buckets: buckets
            .into_values()
            .map(|(label, value)| Bucket {
                label,
                totals: value.finish(),
            })
            .collect(),
        codex_last_success_at_ms: coverage.meta.codex_last_success_at_ms,
        last_success_at_ms: coverage.meta.last_success_at_ms,
        pricing_version: catalog.version.to_string(),
        pricing_source: catalog.source.to_string(),
        has_history: coverage.meta.published_epoch > 0,
        totals,
        daily: days
            .into_iter()
            .map(|(date, total)| Day {
                date,
                totals: total.finish(),
            })
            .collect(),
        models: claude_models
            .finish()
            .into_iter()
            .chain(codex_models.finish())
            .collect(),
        ..Snapshot::default()
    };
    Ok(Summary {
        snapshot: summary,
        source_counts: [
            coverage.for_provider(Provider::Claude).source_count,
            coverage.for_provider(Provider::Codex).source_count,
        ],
        has_events,
        partial,
    })
}

pub(super) fn read_totals(
    ledger: &mut Ledger,
    range: super::SummaryRange,
    cancel: Arc<AtomicBool>,
) -> crate::ledger::Result<Summary> {
    let catalog = Catalog::bundled();
    let mut today = Accumulator::default();
    let mut last_30_days = Accumulator::default();
    let mut has_events = false;
    let coverage = ledger.visit(
        range.last_30_days.start_ms,
        range.last_30_days.end_ms,
        cancel,
        |item| {
            has_events = true;
            if item.at_ms >= range.today.start_ms && item.at_ms < range.today.end_ms {
                today.add(&item, catalog);
            }
            last_30_days.add(&item, catalog);
            Ok(())
        },
    )?;
    let today = today.finish();
    let last_30_days = last_30_days.finish();
    let partial =
        today.partial || last_30_days.partial || coverage.source_flags != 0 || coverage.undated;
    Ok(Summary {
        snapshot: Snapshot {
            summary: Some(super::UsageSummary {
                range,
                today,
                last_30_days: last_30_days.clone(),
                status: super::Status::Importing,
            }),
            totals: last_30_days,
            codex_last_success_at_ms: coverage.meta.codex_last_success_at_ms,
            last_success_at_ms: coverage.meta.last_success_at_ms,
            pricing_version: catalog.version.to_string(),
            pricing_source: catalog.source.to_string(),
            has_history: coverage.meta.published_epoch > 0,
            ..Snapshot::default()
        },
        source_counts: [
            coverage.for_provider(Provider::Claude).source_count,
            coverage.for_provider(Provider::Codex).source_count,
        ],
        has_events,
        partial,
    })
}

fn bucket_key(
    local: DateTime<chrono::FixedOffset>,
    granularity: Granularity,
) -> (NaiveDate, u32, i32) {
    use chrono::{Datelike, Timelike};
    let date = local.date_naive();
    match granularity {
        Granularity::Hour => (date, local.hour(), -local.offset().local_minus_utc()),
        Granularity::Day => (date, 0, 0),
        Granularity::Month => (date.with_day(1).expect("valid month"), 0, 0),
    }
}

#[cfg(test)]
#[path = "summary_model_tests.rs"]
mod model_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_tokens_never_receive_a_claude_estimate() {
        let mut total = Accumulator::default();
        total.add(
            &Contribution {
                provider: Provider::Codex,
                at_ms: 0,
                model: Some("claude-sonnet-4-6".into()),
                counts: crate::accounting::Counts {
                    uncached_input: Some(100),
                    cache_read: Some(30),
                    cache_write: Some(0),
                    cache_write_1h: Some(0),
                    output: Some(20),
                    ..Default::default()
                },
                resolution: Resolution::Resolved,
            },
            Catalog::bundled(),
        );
        let total = total.finish();
        assert_eq!(total.tokens, 150);
        assert!(total.tokens_known);
        assert!(total.estimate.is_none());
        let empty = Accumulator::default().finish();
        assert!(!empty.tokens_known);
        assert!(empty.estimate.is_none());
    }

    #[test]
    fn local_periods_keep_repeated_hours_and_month_boundaries_distinct() {
        let time = |text| DateTime::parse_from_rfc3339(text).unwrap();
        let early = time("2026-11-01T01:30:00-04:00");
        let late = time("2026-11-01T01:30:00-05:00");
        assert!(bucket_key(early, Granularity::Hour) < bucket_key(late, Granularity::Hour));
        assert_eq!(
            bucket_key(early, Granularity::Day),
            bucket_key(late, Granularity::Day)
        );
        let october = time("2026-10-31T23:59:00-04:00");
        assert!(bucket_key(october, Granularity::Month) < bucket_key(early, Granularity::Month));
    }
}
