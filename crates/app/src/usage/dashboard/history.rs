pub(super) mod cell {
    // What a dashboard figure paints, and what its hover says.
    //
    // The artboards show short figures (`1.28B`, `$293.10`) in fixed columns; the exact amount and
    // the reason for any uncertainty live on hover. A partial amount is a lower bound, so its short
    // form is truncated and carries `≥`, never rounded up past the evidence (D138).

    use super::{count, price, token_label};
    use usage_core::Totals;

    pub(in crate::usage::dashboard) struct Cell {
        pub compact: String,
        pub exact: String,
        pub partial: bool,
    }

    /// Three significant figures with a K/M/B/T suffix; a partial value is truncated, never rounded.
    pub(in crate::usage::dashboard) fn number(value: u128, partial: bool) -> String {
        const UNITS: [(u128, &str); 4] = [
            (1_000_000_000_000, "T"),
            (1_000_000_000, "B"),
            (1_000_000, "M"),
            (1_000, "K"),
        ];
        let Some(at) = UNITS.iter().position(|(unit, _)| value >= *unit) else {
            return value.to_string();
        };
        let (unit, suffix) = UNITS[at];
        let decimals = if value < 10 * unit {
            2
        } else if value < 100 * unit {
            1
        } else {
            0
        };
        if partial {
            let scale = 10u128.pow(decimals);
            let whole = value * scale / unit;
            return if decimals == 0 {
                format!("{whole}{suffix}")
            } else {
                format!(
                    "{}.{:0width$}{suffix}",
                    whole / scale,
                    whole % scale,
                    width = decimals as usize
                )
            };
        }
        // Decimals are chosen before rounding, so a carry (9.996K -> 10.00K) can add a fourth
        // figure: drop a decimal until three remain.
        let mut decimals = decimals as usize;
        let mut text = format!("{:.*}", decimals, value as f64 / unit as f64);
        while decimals > 0 && text.split('.').next().map_or(0, str::len) + decimals > 3 {
            decimals -= 1;
            text = format!("{:.*}", decimals, value as f64 / unit as f64);
        }
        // Rounding 999.6K up reaches the next unit; say it in that unit instead of `1000K`.
        if text.starts_with("1000") && at > 0 {
            return number(UNITS[at - 1].0, false);
        }
        format!("{text}{suffix}")
    }

    pub(in crate::usage::dashboard) fn tokens(value: u128, known: bool, partial: bool) -> Cell {
        Cell {
            compact: if known {
                format!(
                    "{}{}",
                    if partial { "≥" } else { "" },
                    number(value, partial)
                )
            } else {
                "—".into()
            },
            exact: count(value, known, partial),
            partial: partial && known,
        }
    }

    pub(in crate::usage::dashboard) fn total_tokens(t: &Totals) -> Cell {
        Cell {
            exact: token_label(t),
            ..tokens(t.tokens, t.tokens_known, t.partial)
        }
    }

    /// A partial history makes every estimate drawn from it a lower bound, even one whose own
    /// arithmetic completed.
    pub(in crate::usage::dashboard) fn cost(t: &Totals) -> Cell {
        let exact = price(t);
        let Some(estimate) = t.estimate.as_ref().filter(|c| c.usd.is_finite()) else {
            return Cell {
                compact: if t.estimate_causes.missing_rate {
                    "no rate".into()
                } else {
                    "—".into()
                },
                exact,
                partial: false,
            };
        };
        let partial = t.partial || estimate.partial;
        let usd = estimate.usd;
        let compact = if usd > 0.0 && usd < 0.01 {
            if partial { ">$0" } else { "<$0.01" }.to_owned()
        } else if partial {
            format!("≥${:.2}", (usd * 100.0).floor() / 100.0)
        } else {
            format!("${usd:.2}")
        };
        Cell {
            compact,
            exact,
            partial,
        }
    }
}
mod tables;
pub(super) use tables::{daily, hourly, models};

use super::super::paint::token_label;
use eframe::egui;
use usage_core::{GroupKind, Model, Provider, Snapshot, Status, Totals};

pub(super) fn count_of(n: usize, unit: &str) -> String {
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

/// `Nov 27`, the artboards' date; the ISO date stays on hover.
pub(super) fn short_date(date: chrono::NaiveDate) -> String {
    date.format("%b %-d").to_string()
}

/// The selected range as local calendar dates, `Nov 2 – Dec 1`; with the years when the range
/// crosses one, so a 365-day range never reads as `Dec 2 – Dec 1`.
pub(super) fn range_dates(s: &Snapshot) -> Option<String> {
    dates_of(s.range?)
}

pub(super) fn dates_of(r: usage_core::DateRange) -> Option<String> {
    let day = |ms| {
        chrono::DateTime::from_timestamp_millis(ms)
            .map(|d| d.with_timezone(&chrono::Local).date_naive())
    };
    let (first, last) = (day(r.start_ms)?, day(r.end_ms - 1)?);
    use chrono::Datelike;
    Some(if first.year() == last.year() {
        format!("{} – {}", short_date(first), short_date(last))
    } else {
        format!(
            "{} – {}",
            first.format("%b %-d, %Y"),
            last.format("%b %-d, %Y")
        )
    })
}

/// A model's share of all tokens, only when both are complete; the share bar and Top models
/// agree on this one definition.
pub(super) fn complete_share(s: &Snapshot, t: &Totals) -> Option<f32> {
    (coverage(s) && t.tokens_known && !t.partial && s.totals.tokens_known && s.totals.tokens > 0)
        .then(|| (t.tokens as f64 / s.totals.tokens as f64).clamp(0.0, 1.0) as f32)
}

pub(super) fn provider(provider: Provider) -> &'static str {
    match provider {
        Provider::Claude => "Claude Code",
        Provider::Codex => "Codex",
    }
}
pub(super) fn count(value: u128, known: bool, partial: bool) -> String {
    if !known {
        "Unavailable".into()
    } else if partial {
        format!("{value} known")
    } else {
        value.to_string()
    }
}
pub(super) fn price(t: &Totals) -> String {
    let mut reasons = Vec::new();
    if t.estimate_causes.missing_rate {
        reasons.push("no rate");
    }
    if t.estimate_causes.missing_counts {
        reasons.push("missing counts");
    }
    if t.estimate_causes.arithmetic_overflow {
        reasons.push("arithmetic overflow");
    }
    let amount = |usd: f64| {
        if usd == 0.0 {
            "$0.00".to_owned()
        } else if usd > 0.0 && usd < 0.000001 {
            format!("USD {usd}")
        } else {
            format!("USD {usd:.6}")
        }
    };
    let value = match &t.estimate {
        Some(c) if c.partial => format!("Partial estimate · at least {}", amount(c.usd)),
        Some(c) => amount(c.usd),
        None => "Estimate unavailable".into(),
    };
    if reasons.is_empty() {
        value
    } else {
        format!("{value} · {}", reasons.join(", "))
    }
}
fn exact_price(t: &Totals) -> Option<f64> {
    t.estimate
        .as_ref()
        .filter(|c| !c.partial && !t.partial && c.usd.is_finite())
        .map(|c| c.usd)
}
fn coverage(s: &Snapshot) -> bool {
    matches!(s.status, Status::Ready | Status::Empty) && !s.totals.partial
}
#[derive(Default)]
pub(super) struct Prepared {
    ranked: Vec<usize>,
    // The leader by index, not label: two providers can carry the same model label.
    leaders: std::collections::BTreeMap<chrono::NaiveDate, usize>,
}
pub(super) fn prepare(s: &Snapshot) -> Prepared {
    let mut ranked: Vec<_> = (0..s.models.len()).collect();
    ranked.sort_by(|&a, &b| {
        let (a, b) = (&s.models[a], &s.models[b]);
        let price = |m: &Model| {
            (m.group == GroupKind::Named)
                .then(|| exact_price(&m.totals))
                .flatten()
        };
        match (price(a), price(b)) {
            (Some(a), Some(b)) => b.total_cmp(&a),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            _ => a.label.cmp(&b.label),
        }
    });
    #[derive(Default)]
    struct Candidate {
        best: Option<(u128, usize)>,
        tied: bool,
        invalid: bool,
    }
    let mut candidates: std::collections::BTreeMap<_, Candidate> =
        std::collections::BTreeMap::new();
    if coverage(s) && s.model_overflow.is_empty() {
        for row in &s.day_models {
            let entry = candidates.entry(row.date).or_default();
            let index = row.group_index as usize;
            if !row.totals.tokens_known
                || row.totals.partial
                || s.models
                    .get(index)
                    .is_none_or(|m| m.group != GroupKind::Named)
            {
                entry.invalid = true;
                continue;
            }
            match entry.best {
                None => entry.best = Some((row.totals.tokens, index)),
                Some((max, _)) if row.totals.tokens > max => {
                    entry.best = Some((row.totals.tokens, index));
                    entry.tied = false;
                }
                Some((max, _)) if row.totals.tokens == max => entry.tied = true,
                _ => {}
            }
        }
    }
    let leaders = candidates
        .into_iter()
        .filter_map(|(date, candidate)| {
            if candidate.invalid || candidate.tied {
                return None;
            }
            candidate.best.map(|(_, i)| (date, i))
        })
        .collect();
    Prepared { ranked, leaders }
}
fn ranked<'a>(s: &'a Snapshot, prepared: &Prepared) -> Vec<&'a Model> {
    prepared
        .ranked
        .iter()
        .filter_map(|&i| s.models.get(i))
        .collect()
}
fn complete_rank(s: &Snapshot) -> bool {
    coverage(s)
        && s.model_overflow.is_empty()
        && s.models
            .iter()
            .all(|m| m.group == GroupKind::Named && exact_price(&m.totals).is_some())
}
const RANK_NOTE: &str = "Incomplete ranking · complete observed estimates first; unknown and partial estimates are unranked. Omitted models may change the order.";

/// What the card meta's hover owes the reader beyond the visible line: rates, caps, ranking.
fn caveats(s: &Snapshot, ranked: bool) -> String {
    let mut lines = vec![format!(
        "{} tokens · {}",
        token_label(&s.totals),
        price(&s.totals)
    )];
    lines.push(
        "API list-rate estimate · not your subscription charge. Reasoning is included in output."
            .into(),
    );
    if !s.pricing_version.is_empty() {
        lines.push(format!(
            "Claude rates: {} · {}",
            s.pricing_version, s.pricing_source
        ));
    }
    if !s.model_overflow.is_empty() {
        lines.push("Model detail is capped; Other models combines omitted names and is not an individual model.".into());
    }
    if ranked && !complete_rank(s) {
        lines.push(RANK_NOTE.into());
    }
    lines.join("\n")
}

pub(super) fn overview(ui: &mut egui::Ui, s: &Snapshot) {
    let complete = coverage(s);
    let exact_cost = price(&s.totals);
    let cost_cell = cell::cost(&s.totals);
    let partial_cost = cost_cell.partial;
    // The same test `cell::cost` applies: a non-finite estimate is no estimate.
    let estimated = s
        .totals
        .estimate
        .as_ref()
        .is_some_and(|c| c.usd.is_finite());
    let cost = if estimated {
        cost_cell.compact
    } else {
        "Unavailable".into()
    };
    let tokens = if s.totals.tokens_known {
        cell::total_tokens(&s.totals).compact
    } else {
        "Unavailable".into()
    };
    let busiest = if complete
        && s.daily
            .iter()
            .all(|d| d.totals.tokens_known && !d.totals.partial)
    {
        s.daily.iter().max_by_key(|d| d.totals.tokens)
    } else {
        None
    };
    let range_days = s.range.and_then(|r| {
        let first = chrono::DateTime::from_timestamp_millis(r.start_ms)?
            .with_timezone(&chrono::Local)
            .date_naive();
        let last = chrono::DateTime::from_timestamp_millis(r.end_ms - 1)?
            .with_timezone(&chrono::Local)
            .date_naive();
        Some((last - first).num_days() + 1)
    });
    let active = if complete {
        range_days
            .map(|n| format!("{} / {n}", s.daily.len()))
            .unwrap_or_else(|| s.daily.len().to_string())
    } else {
        s.daily.len().to_string()
    };
    let dates = range_dates(s).map(|d| d.replace(" – ", " → "));
    let cache_share =
        (complete && s.totals.tokens_known && s.totals.cache_read_known && s.totals.tokens > 0)
            .then(|| s.totals.cache_read * 100 / s.totals.tokens);
    let streak = complete.then(|| {
        let mut longest = 0;
        let mut run = 0;
        let mut previous: Option<chrono::NaiveDate> = None;
        for day in &s.daily {
            run = if previous.is_some_and(|p| day.date - p == chrono::Duration::days(1)) {
                run + 1
            } else {
                1
            };
            longest = longest.max(run);
            previous = Some(day.date);
        }
        longest
    });
    let cards = [
        (
            "Est. cost",
            cost,
            // The `≥` or `>` on the figure already says lower bound; the line says what it covers.
            match (estimated, &dates) {
                (false, _) => "Unavailable".to_owned(),
                (true, Some(dates)) => dates.clone(),
                (true, None) if partial_cost => "Partial estimate".to_owned(),
                (true, None) => "API list rate".to_owned(),
            },
            exact_cost,
        ),
        (
            "Tokens",
            tokens,
            if !s.totals.tokens_known {
                "Unavailable".to_owned()
            } else if s.totals.partial {
                "Partial · known tokens".to_owned()
            } else if let Some(share) = cache_share {
                format!("{share}% cache reads")
            } else {
                "Observed tokens".to_owned()
            },
            token_label(&s.totals),
        ),
        (
            "Active days",
            active,
            match streak {
                Some(1) => "streak 1 day".to_owned(),
                Some(n) => format!("streak {n} days"),
                None => "Partial · observed".to_owned(),
            },
            format!("{} observed dated days", s.daily.len()),
        ),
        (
            "Busiest day",
            busiest
                .map(|d| {
                    cell::tokens(d.totals.tokens, d.totals.tokens_known, d.totals.partial).compact
                })
                .unwrap_or_else(|| "Unavailable".into()),
            busiest
                .map(|d| format!("{} · tokens", short_date(d.date)))
                .unwrap_or_else(|| "Unavailable · incomplete".into()),
            busiest
                .map(|d| format!("{} · {} tokens", d.date, d.totals.tokens))
                .unwrap_or_else(|| "Unavailable · incomplete coverage".into()),
        ),
    ];
    let columns = if ui.available_width() >= 600.0 { 4 } else { 2 };
    let frame = super::style::card(ui).inner_margin(egui::Margin::symmetric(16, 14));
    let card_width = ((ui.available_width() - 12.0 * (columns - 1) as f32) / columns as f32
        - frame.total_margin().sum().x)
        .max(110.0);
    egui::Grid::new("usage-kpis")
        .num_columns(columns)
        .spacing([12.0, 12.0])
        .show(ui, |ui| {
            for (i, (label, value, qualifier, exact)) in cards.iter().enumerate() {
                frame.show(ui, |ui| {
                    ui.set_width(card_width);
                    ui.vertical(|ui| {
                        super::style::note(ui, *label);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(value).monospace().size(22.0).color(
                                    if *label == "Est. cost" {
                                        super::style::readable_ink(
                                            ui,
                                            super::style::palette(ui).green,
                                        )
                                    } else {
                                        super::style::palette(ui).ink
                                    },
                                ),
                            )
                            .truncate(),
                        )
                        .on_hover_text(exact);
                        super::style::note(ui, qualifier);
                    });
                });
                if (i + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
}
/// Returns whether `All models` was clicked.
pub(super) fn top(ui: &mut egui::Ui, s: &Snapshot, prepared: &Prepared) -> bool {
    let mut open = false;
    super::style::card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        if let Some(link) = super::style::card_header(ui, "Top models", Some("All models"), true) {
            open = link.clicked();
        }
        if !complete_rank(s) {
            super::style::note(ui, "Ranking incomplete").on_hover_text(RANK_NOTE);
        }
        let p = super::style::palette(ui);
        let green = super::style::readable_ink(ui, p.green);
        let rule = super::style::rule(ui);
        for model in ranked(s, prepared)
            .into_iter()
            .filter(|m| m.group == GroupKind::Named && exact_price(&m.totals).is_some())
            .take(3)
        {
            let index = s
                .models
                .iter()
                .position(|m| std::ptr::eq(m, model))
                .unwrap_or(0);
            let cost = cell::cost(&model.totals);
            let (row, response) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::hover());
            let painter = ui.painter_at(row);
            painter.circle_filled(
                egui::pos2(row.left() + 4.0, row.center().y),
                4.0,
                super::chart::series_color(s, index),
            );
            let cost_galley =
                painter.layout_no_wrap(cost.compact.clone(), egui::FontId::monospace(13.0), green);
            let cost_left = row.right() - cost_galley.size().x;
            painter.galley(
                egui::pos2(cost_left, row.center().y - cost_galley.size().y / 2.0),
                cost_galley,
                green,
            );
            let name_left = row.left() + 18.0;
            let share =
                complete_share(s, &model.totals).map(|share| format!("{:.0}%", share * 100.0));
            let share_width = share.as_ref().map_or(0.0, |share| {
                painter
                    .layout_no_wrap(share.clone(), egui::FontId::proportional(13.0), p.muted)
                    .size()
                    .x
                    + 6.0
            });
            let name = super::style::truncated(
                ui,
                &model.label,
                13.0,
                p.ink,
                cost_left - 10.0 - name_left - share_width,
            );
            let name_right = name_left + name.size().x;
            painter.galley(
                egui::pos2(name_left, row.center().y - name.size().y / 2.0),
                name,
                p.ink,
            );
            if let Some(share) = share {
                painter.text(
                    egui::pos2(name_right + 6.0, row.center().y),
                    egui::Align2::LEFT_CENTER,
                    share,
                    egui::FontId::proportional(13.0),
                    p.muted,
                );
            }
            painter.hline(
                row.x_range(),
                row.bottom() - 0.5,
                egui::Stroke::new(1.0, rule),
            );
            response.on_hover_text(format!(
                "{} · {} · {}",
                model.label,
                provider(model.provider),
                cost.exact
            ));
        }
        if !s
            .models
            .iter()
            .any(|m| m.group == GroupKind::Named && exact_price(&m.totals).is_some())
        {
            ui.label("No complete model estimates available.");
        }
        ui.add_space(2.0);
        super::style::note(
            ui,
            "Est. cost at bundled API list rates · not what your plan charges.",
        )
        .on_hover_text(caveats(s, false));
    });
    open
}
