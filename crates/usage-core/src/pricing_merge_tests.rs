use super::*;

fn total(estimates: &[Estimate]) -> EstimateTotal {
    let mut total = EstimateTotal::default();
    for &estimate in estimates {
        total.add(estimate);
    }
    total
}

#[test]
fn merge_preserves_known_zero_and_unknown_in_both_orders() {
    for reverse in [false, true] {
        let zero = total(&[Estimate::Complete(Price(0))]);
        let unknown = total(&[Estimate::Unavailable]);
        let (mut left, right) = if reverse {
            (unknown, zero)
        } else {
            (zero, unknown)
        };
        left.merge(right);
        assert_eq!(left.estimate(), Estimate::Partial(Price(0)));
    }
}

#[test]
fn merge_keeps_exact_integer_amount_and_partial_provenance() {
    let mut left = total(&[Estimate::Complete(Price(9_007_199_254_740_993))]);
    left.merge(total(&[
        Estimate::Partial(Price(17)),
        Estimate::Complete(Price(3)),
    ]));
    assert_eq!(
        left.estimate(),
        Estimate::Partial(Price(9_007_199_254_741_013))
    );
}

#[test]
fn merge_preserves_overflow_from_either_input_and_detects_new_overflow() {
    for overflowed_on_left in [false, true] {
        let overflowed = total(&[
            Estimate::Complete(Price(i128::MAX)),
            Estimate::Complete(Price(1)),
        ]);
        let ordinary = total(&[Estimate::Complete(Price(0))]);
        let (mut left, right) = if overflowed_on_left {
            (overflowed, ordinary)
        } else {
            (ordinary, overflowed)
        };
        left.merge(right);
        assert_eq!(left.estimate(), Estimate::Unavailable);
    }
    let mut left = total(&[Estimate::Complete(Price(i128::MAX))]);
    left.merge(total(&[Estimate::Complete(Price(1))]));
    assert_eq!(left.estimate(), Estimate::Unavailable);
}

#[test]
fn merge_preserves_independent_causes_in_both_orders() {
    for reverse in [false, true] {
        let mut missing = EstimateTotal::default();
        missing.add_with_causes(
            Estimate::Unavailable,
            EstimateCauses {
                missing_rate: true,
                missing_counts: true,
                arithmetic_overflow: false,
            },
        );
        let mut overflow = total(&[
            Estimate::Complete(Price(i128::MAX)),
            Estimate::Complete(Price(1)),
        ]);
        if reverse {
            missing.merge(overflow);
            overflow = missing;
        } else {
            overflow.merge(missing);
        }
        assert_eq!(overflow.estimate(), Estimate::Unavailable);
        assert_eq!(
            overflow.causes,
            EstimateCauses {
                missing_rate: true,
                missing_counts: true,
                arithmetic_overflow: true,
            }
        );
    }
}
