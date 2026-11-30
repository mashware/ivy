use usage_core::Totals;

pub(super) fn token_label(totals: &Totals) -> String {
    if !totals.tokens_known {
        "Unavailable".into()
    } else if totals.partial {
        format!("{} known", totals.tokens)
    } else {
        totals.tokens.to_string()
    }
}
