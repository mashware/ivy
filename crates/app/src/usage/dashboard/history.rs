mod tables;
pub(super) use tables::{daily, hourly, models};

use super::super::paint::token_label;
use eframe::egui;
use usage_core::{GroupKind, Model, Provider, Snapshot, Status, Totals};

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
    leaders: std::collections::BTreeMap<chrono::NaiveDate, String>,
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
            candidate
                .best
                .map(|(_, i)| (date, s.models[i].label.clone()))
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
fn rank_note(ui: &mut egui::Ui, s: &Snapshot) {
    if !complete_rank(s) {
        ui.small("Incomplete ranking · complete observed estimates first; unknown and partial estimates are unranked. Omitted models may change the order.");
    }
}
fn footer(ui: &mut egui::Ui, s: &Snapshot) {
    ui.separator();
    ui.small(format!(
        "{} tokens · {}",
        token_label(&s.totals),
        price(&s.totals)
    ));
    ui.small(
        "API list-rate estimate · not your subscription charge. Reasoning is included in output.",
    );
    if !s.pricing_version.is_empty() {
        ui.small(format!("Claude rates: {}", s.pricing_version))
            .on_hover_text(&s.pricing_source);
    }
    if !s.model_overflow.is_empty() {
        ui.small("Model detail is capped; Other models combines omitted names and is not an individual model.");
    }
}

fn compact_number(value: u128, partial: bool) -> String {
    for (unit, suffix) in [
        (1_000_000_000_000u128, "T"),
        (1_000_000_000, "B"),
        (1_000_000, "M"),
        (1_000, "K"),
    ] {
        if value >= unit {
            if partial {
                let hundredths = value / (unit / 100);
                return format!("{}.{:02}{}", hundredths / 100, hundredths % 100, suffix);
            }
            return format!("{:.2}{}", value as f64 / unit as f64, suffix);
        }
    }
    value.to_string()
}

pub(super) fn overview(ui: &mut egui::Ui, s: &Snapshot) {
    let complete = coverage(s);
    let exact_cost = price(&s.totals);
    let partial_cost = s.totals.partial || s.totals.estimate.as_ref().is_some_and(|c| c.partial);
    let cost = s
        .totals
        .estimate
        .as_ref()
        .map(|c| {
            if c.usd > 0.0 && c.usd < 0.01 {
                if partial_cost {
                    ">$0".to_owned()
                } else {
                    "<$0.01".to_owned()
                }
            } else if partial_cost {
                // A displayed lower bound must not round above the known amount (D138).
                format!("≥${:.2}", (c.usd * 100.0).floor() / 100.0)
            } else {
                format!("${:.2}", c.usd)
            }
        })
        .unwrap_or_else(|| "Unavailable".into());
    let tokens = if s.totals.tokens_known {
        format!(
            "{}{}",
            if s.totals.partial { "≥" } else { "" },
            compact_number(s.totals.tokens, s.totals.partial)
        )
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
    let cards = [
        (
            "Est. cost",
            cost,
            if s.totals.estimate.is_none() {
                "Unavailable".to_owned()
            } else if partial_cost {
                "Partial estimate".to_owned()
            } else {
                "API list rate".to_owned()
            },
            exact_cost,
        ),
        (
            "Tokens",
            tokens,
            if !s.totals.tokens_known {
                "Unavailable"
            } else if s.totals.partial {
                "Partial · known tokens"
            } else {
                "Observed tokens"
            }
            .to_owned(),
            token_label(&s.totals),
        ),
        (
            "Active days",
            active,
            if complete {
                "Dated activity"
            } else {
                "Partial · observed"
            }
            .to_owned(),
            format!("{} observed dated days", s.daily.len()),
        ),
        (
            "Busiest day",
            busiest
                .map(|d| compact_number(d.totals.tokens, false))
                .unwrap_or_else(|| "Unavailable".into()),
            busiest
                .map(|d| format!("{} · tokens", d.date))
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
pub(super) fn top(ui: &mut egui::Ui, s: &Snapshot, prepared: &Prepared) {
    super::style::card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.strong("Top models");
        rank_note(ui, s);
        for model in ranked(s, prepared)
            .into_iter()
            .filter(|m| m.group == GroupKind::Named && exact_price(&m.totals).is_some())
            .take(3)
        {
            ui.horizontal(|ui| {
                let index = s
                    .models
                    .iter()
                    .position(|m| std::ptr::eq(m, model))
                    .unwrap_or(0);
                super::style::dot(ui, super::chart::series_color(s, index));
                let amount = exact_price(&model.totals).unwrap_or_default();
                let compact = if amount > 0.0 && amount < 0.01 {
                    "<$0.01".to_owned()
                } else {
                    format!("${amount:.2}")
                };
                let cost_width = ui
                    .painter()
                    .layout_no_wrap(
                        compact.clone(),
                        egui::FontId::monospace(13.0),
                        super::style::readable_ink(ui, super::style::palette(ui).green),
                    )
                    .size()
                    .x;
                let available = ui.available_width();
                let gap = ui.spacing().item_spacing.x;
                let name_width = (available - cost_width - gap).max(0.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(name_width, ui.spacing().interact_size.y),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.add_sized(
                            [name_width, ui.spacing().interact_size.y],
                            egui::Label::new(&model.label).truncate(),
                        )
                        .on_hover_text(format!(
                            "{} · {} · {}",
                            model.label,
                            provider(model.provider),
                            price(&model.totals)
                        ));
                    },
                );
                ui.add_sized(
                    [
                        cost_width.min(ui.available_width()),
                        ui.spacing().interact_size.y,
                    ],
                    egui::Label::new(egui::RichText::new(compact).monospace().color(
                        super::style::readable_ink(ui, super::style::palette(ui).green),
                    ))
                    .truncate(),
                )
                .on_hover_text(price(&model.totals));
            });
            ui.separator();
        }
        if !s
            .models
            .iter()
            .any(|m| m.group == GroupKind::Named && exact_price(&m.totals).is_some())
        {
            ui.label("No complete model estimates available.");
        }
        super::style::note(
            ui,
            "Est. cost at bundled API list rates - not your subscription charge.",
        )
        .on_hover_text(format!(
            "{} · Claude rates: {} · {}",
            price(&s.totals),
            s.pricing_version,
            s.pricing_source
        ));
    });
}
