use crate::accounting::Counts;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

const ATTODOLLARS_PER_DOLLAR: i128 = 1_000_000_000_000_000_000;
const ATTODOLLARS_PER_TOKEN_PER_MICRODOLLAR_PER_MTOK: i128 = 1_000_000;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Price(i128);

impl Price {
    pub fn attodollars(self) -> i128 {
        self.0
    }
}

impl fmt::Display for Price {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let units = self.0 / ATTODOLLARS_PER_DOLLAR;
        let decimals = self.0 % ATTODOLLARS_PER_DOLLAR;
        if decimals == 0 {
            return write!(f, "{units}");
        }
        let fraction = format!("{decimals:018}");
        write!(f, "{units}.{}", fraction.trim_end_matches('0'))
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum Estimate {
    Unavailable,
    Partial(Price),
    Complete(Price),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EstimateCauses {
    pub missing_rate: bool,
    pub missing_counts: bool,
    pub arithmetic_overflow: bool,
}

impl EstimateCauses {
    fn merge(&mut self, other: Self) {
        self.missing_rate |= other.missing_rate;
        self.missing_counts |= other.missing_counts;
        self.arithmetic_overflow |= other.arithmetic_overflow;
    }

    pub(crate) fn no_rate(counts: &Counts) -> Self {
        Self {
            missing_rate: true,
            missing_counts: missing_counts(counts),
            ..Self::default()
        }
    }
}

fn missing_counts(counts: &Counts) -> bool {
    counts.flags != 0
        || counts.uncached_input.is_none()
        || counts.cache_read.is_none()
        || counts.output.is_none()
        || match (counts.cache_write, counts.cache_write_1h) {
            (Some(0), None | Some(0)) => false,
            (Some(total), Some(hour)) if hour <= total => false,
            _ => true,
        }
}

#[derive(Debug, Default)]
pub(crate) struct EstimateTotal {
    known: Option<Price>,
    incomplete: bool,
    overflowed: bool,
    pub(crate) causes: EstimateCauses,
}

impl EstimateTotal {
    pub(crate) fn add_with_causes(&mut self, estimate: Estimate, causes: EstimateCauses) {
        self.causes.merge(causes);
        self.add(estimate);
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.incomplete |= other.incomplete;
        self.overflowed |= other.overflowed;
        self.causes.merge(other.causes);
        if let Some(price) = other.known {
            self.add(Estimate::Complete(price));
        }
    }

    pub(crate) fn add(&mut self, estimate: Estimate) {
        self.incomplete |= !matches!(estimate, Estimate::Complete(_));
        if let Estimate::Partial(price) | Estimate::Complete(price) = estimate {
            let total = self.known.map_or(0, Price::attodollars);
            if let Some(amount) = total.checked_add(price.attodollars()) {
                self.known = Some(Price(amount));
            } else {
                self.overflowed = true;
                self.causes.arithmetic_overflow = true;
            }
        }
    }

    pub(crate) fn estimate(&self) -> Estimate {
        match (self.overflowed, self.known, self.incomplete) {
            (false, Some(price), false) => Estimate::Complete(price),
            (false, Some(price), true) => Estimate::Partial(price),
            _ => Estimate::Unavailable,
        }
    }
}

#[cfg(test)]
#[path = "pricing_merge_tests.rs"]
mod merge_tests;

#[derive(Deserialize)]
struct Rates {
    input: u64,
    cache_read: u64,
    cache_write_5m: u64,
    cache_write_1h: u64,
    output: u64,
}

impl Rates {
    #[cfg(test)]
    fn estimate(&self, counts: &Counts) -> Estimate {
        self.estimate_with_causes(counts).0
    }

    fn estimate_with_causes(&self, counts: &Counts) -> (Estimate, EstimateCauses) {
        let mut causes = EstimateCauses {
            missing_counts: missing_counts(counts),
            ..EstimateCauses::default()
        };
        let writes = match (counts.cache_write, counts.cache_write_1h) {
            (Some(0), None | Some(0)) => (Some(0), Some(0)),
            (Some(total), Some(hour)) if hour <= total => (Some(total - hour), Some(hour)),
            _ => (None, None),
        };
        let mut amount = 0i128;
        let mut known = false;
        let mut incomplete = counts.flags != 0;
        for (count, rate) in [
            (counts.uncached_input, self.input),
            (counts.cache_read, self.cache_read),
            (writes.0, self.cache_write_5m),
            (writes.1, self.cache_write_1h),
            (counts.output, self.output),
        ] {
            if let Some(count) = count {
                known = true;
                let contribution =
                    i128::from(count)
                        .checked_mul(i128::from(rate))
                        .and_then(|value| {
                            value.checked_mul(ATTODOLLARS_PER_TOKEN_PER_MICRODOLLAR_PER_MTOK)
                        });
                let Some(sum) = contribution.and_then(|value| amount.checked_add(value)) else {
                    causes.arithmetic_overflow = true;
                    return (Estimate::Unavailable, causes);
                };
                amount = sum;
            } else {
                incomplete = true;
            }
        }

        let estimate = match (known, incomplete) {
            (false, _) => Estimate::Unavailable,
            (true, true) => Estimate::Partial(Price(amount)),
            (true, false) => Estimate::Complete(Price(amount)),
        };
        (estimate, causes)
    }
}

#[derive(Deserialize)]
pub struct Catalog {
    pub version: String,
    pub source: String,
    models: BTreeMap<String, Option<Rates>>,
}

impl Catalog {
    pub fn bundled() -> &'static Self {
        static BUNDLED: OnceLock<Catalog> = OnceLock::new();
        BUNDLED.get_or_init(|| {
            serde_json::from_str(include_str!("claude_prices.json"))
                .expect("bundled Claude pricing catalog")
        })
    }

    pub(crate) fn known_model(&self, id: &str) -> bool {
        self.models.contains_key(id)
    }

    #[cfg(test)]
    pub(crate) fn estimate(&self, model: Option<&str>, counts: &Counts) -> Estimate {
        self.estimate_with_causes(model, counts).0
    }

    pub(crate) fn estimate_with_causes(
        &self,
        model: Option<&str>,
        counts: &Counts,
    ) -> (Estimate, EstimateCauses) {
        model
            .and_then(|id| self.models.get(id))
            .and_then(Option::as_ref)
            .map_or_else(
                || (Estimate::Unavailable, EstimateCauses::no_rate(counts)),
                |rates| rates.estimate_with_causes(counts),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn witness() -> Counts {
        Counts {
            uncached_input: Some(100),
            cache_read: Some(30),
            cache_write: Some(10),
            cache_write_1h: Some(0),
            output: Some(20),
            reasoning_output: None,
            flags: 0,
        }
    }

    fn fixture_rates() -> Rates {
        Rates {
            input: 2_000_000,
            cache_read: 200_000,
            cache_write_5m: 2_500_000,
            cache_write_1h: 4_000_000,
            output: 10_000_000,
        }
    }

    #[test]
    fn fixture_prices_to_431_millionths_before_rounding() {
        let Estimate::Complete(price) = fixture_rates().estimate(&witness()) else {
            panic!("expected complete price");
        };
        assert_eq!(price.attodollars(), 431_000_000_000_000);
        assert_eq!(price.to_string(), "0.000431");
    }

    #[test]
    fn one_hour_writes_are_a_subset_with_a_distinct_rate() {
        let counts = Counts {
            cache_write_1h: Some(4),
            ..witness()
        };
        assert_eq!(counts.known_tokens(), Some(160));
        assert_eq!(
            fixture_rates().estimate(&counts),
            Estimate::Complete(Price(437_000_000_000_000)),
        );
    }

    #[test]
    fn unknown_duration_reports_only_the_known_subtotal() {
        let counts = Counts {
            cache_write_1h: None,
            ..witness()
        };
        assert_eq!(
            fixture_rates().estimate(&counts),
            Estimate::Partial(Price(406_000_000_000_000)),
        );
    }

    #[test]
    fn priced_zero_is_distinct_from_unavailable_and_aggregates_stay_partial() {
        let complete_zero = Counts {
            uncached_input: Some(0),
            cache_read: Some(0),
            cache_write: Some(0),
            cache_write_1h: None,
            output: Some(0),
            reasoning_output: None,
            flags: 0,
        };
        let catalog = Catalog::bundled();
        let priced = catalog.estimate(Some("claude-sonnet-4-6"), &complete_zero);
        assert_eq!(priced, Estimate::Complete(Price(0)));
        assert_eq!(
            catalog.estimate(Some("unknown-model"), &complete_zero),
            Estimate::Unavailable
        );
        assert_eq!(
            catalog.estimate(Some("claude-haiku-5-5"), &witness()),
            Estimate::Unavailable
        );
        assert!(catalog.known_model("claude-haiku-5-5"));
        let mut sum = EstimateTotal::default();
        sum.add(priced);
        sum.add(Estimate::Unavailable);
        assert_eq!(sum.estimate(), Estimate::Partial(Price(0)));
    }
}

#[cfg(test)]
mod cause_tests {
    use super::*;
    fn zero() -> Counts {
        Counts {
            uncached_input: Some(0),
            cache_read: Some(0),
            cache_write: Some(0),
            cache_write_1h: None,
            output: Some(0),
            ..Counts::default()
        }
    }
    #[test]
    fn causes_distinguish_known_zero_missing_rate_missing_counts_and_mixed_partial() {
        let catalog = Catalog::bundled();
        let (zero, causes) = catalog.estimate_with_causes(Some("claude-sonnet-4-6"), &zero());
        assert_eq!(zero, Estimate::Complete(Price(0)));
        assert_eq!(causes, EstimateCauses::default());
        let (missing, causes) = catalog.estimate_with_causes(Some("missing"), &self::zero());
        assert_eq!(missing, Estimate::Unavailable);
        assert_eq!(
            causes,
            EstimateCauses {
                missing_rate: true,
                ..EstimateCauses::default()
            }
        );
        let (counts, causes2) =
            catalog.estimate_with_causes(Some("claude-sonnet-4-6"), &Counts::default());
        assert_eq!(counts, Estimate::Unavailable);
        assert_eq!(
            causes2,
            EstimateCauses {
                missing_counts: true,
                ..EstimateCauses::default()
            }
        );
        let mut sum = EstimateTotal::default();
        sum.add_with_causes(zero, EstimateCauses::default());
        sum.add_with_causes(missing, causes);
        sum.add_with_causes(counts, causes2);
        assert_eq!(sum.estimate(), Estimate::Partial(Price(0)));
        assert_eq!(
            sum.causes,
            EstimateCauses {
                missing_counts: true,
                missing_rate: true,
                arithmetic_overflow: false
            }
        );
        let (_, both) = catalog.estimate_with_causes(None, &Counts::default());
        assert!(both.missing_counts && both.missing_rate);
        for counts in [
            Counts {
                cache_write: Some(5),
                cache_write_1h: None,
                ..self::zero()
            },
            Counts {
                cache_write: Some(1),
                cache_write_1h: Some(2),
                ..self::zero()
            },
            Counts {
                flags: Counts::INPUT_INVALID,
                ..self::zero()
            },
        ] {
            let (estimate, causes) =
                catalog.estimate_with_causes(Some("claude-sonnet-4-6"), &counts);
            assert_eq!(estimate, Estimate::Partial(Price(0)));
            assert_eq!(
                causes,
                EstimateCauses {
                    missing_counts: true,
                    ..EstimateCauses::default()
                }
            );
        }
    }
    #[test]
    fn arithmetic_failure_is_independent_of_missing_counts_and_rate() {
        let rates = Rates {
            input: u64::MAX,
            cache_read: 1,
            cache_write_5m: 1,
            cache_write_1h: 1,
            output: 1,
        };
        let (estimate, causes) = rates.estimate_with_causes(&Counts {
            uncached_input: Some(i64::MAX),
            ..zero()
        });
        assert_eq!(estimate, Estimate::Unavailable);
        assert_eq!(
            causes,
            EstimateCauses {
                arithmetic_overflow: true,
                ..EstimateCauses::default()
            }
        );
        let (_, causes2) = rates.estimate_with_causes(&Counts {
            uncached_input: Some(i64::MAX),
            output: None,
            ..zero()
        });
        assert!(causes2.missing_counts && causes2.arithmetic_overflow && !causes2.missing_rate);
        let mut sum = EstimateTotal::default();
        sum.add_with_causes(Estimate::Complete(Price(17)), EstimateCauses::default());
        sum.add_with_causes(estimate, causes);
        assert_eq!(sum.estimate(), Estimate::Partial(Price(17)));
        assert!(sum.causes.arithmetic_overflow);
        let mut sum = EstimateTotal::default();
        sum.add_with_causes(
            Estimate::Complete(Price(i128::MAX)),
            EstimateCauses::default(),
        );
        sum.add_with_causes(Estimate::Complete(Price(1)), EstimateCauses::default());
        assert_eq!(sum.estimate(), Estimate::Unavailable);
        assert_eq!(sum.causes, causes);
    }
}
