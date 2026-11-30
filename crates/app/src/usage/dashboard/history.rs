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

pub(super) fn overview(ui: &mut egui::Ui, s: &Snapshot) {
    let busiest = s
        .daily
        .iter()
        .filter(|d| d.totals.tokens_known && !d.totals.partial)
        .max_by_key(|d| d.totals.tokens);
    let busiest = if coverage(s)
        && s.daily
            .iter()
            .all(|d| d.totals.tokens_known && !d.totals.partial)
    {
        busiest
            .map(|d| format!("{} · {} tokens", d.date, d.totals.tokens))
            .unwrap_or_else(|| "Unavailable".into())
    } else {
        "Unavailable · incomplete coverage".into()
    };
    let tokens = if s.totals.tokens_known {
        format!("{} tokens", token_label(&s.totals))
    } else {
        "Tokens unavailable".into()
    };
    let cards = [
        ("Est. API cost", price(&s.totals)),
        ("Tokens", tokens),
        (
            "Active dated days",
            format!(
                "{}{}",
                s.daily.len(),
                if coverage(s) { "" } else { " observed" }
            ),
        ),
        ("Busiest day by tokens", busiest),
    ];
    let columns = if ui.available_width() >= 850.0 { 4 } else { 2 };
    let frame = egui::Frame::group(ui.style());
    let card_width = ((ui.available_width() - 12.0 * (columns - 1) as f32) / columns as f32
        - frame.total_margin().sum().x)
        .max(110.0);
    egui::Grid::new("usage-kpis")
        .num_columns(columns)
        .spacing([12.0, 12.0])
        .show(ui, |ui| {
            for (i, (label, value)) in cards.iter().enumerate() {
                frame.show(ui, |ui| {
                    ui.set_width(card_width);
                    ui.vertical(|ui| {
                        ui.small(*label);
                        ui.strong(value);
                    });
                });
                if (i + 1) % columns == 0 {
                    ui.end_row();
                }
            }
        });
}
pub(super) fn top(ui: &mut egui::Ui, s: &Snapshot, prepared: &Prepared) {
    ui.strong("Top models by observed estimated cost");
    rank_note(ui, s);
    for model in ranked(s, prepared)
        .into_iter()
        .filter(|m| m.group == GroupKind::Named && exact_price(&m.totals).is_some())
        .take(3)
    {
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} · {}", model.label, provider(model.provider)));
            ui.label(price(&model.totals));
        });
    }
    if !s
        .models
        .iter()
        .any(|m| m.group == GroupKind::Named && exact_price(&m.totals).is_some())
    {
        ui.label("No complete model estimates available.");
    }
    footer(ui, s);
}
fn table(ui: &mut egui::Ui, id: &str, leader: bool, mut rows: impl FnMut(&mut egui::Ui)) {
    egui::ScrollArea::horizontal()
        .id_salt((id, "horizontal"))
        .show(ui, |ui| {
            egui::Grid::new(id)
                .striped(true)
                .min_col_width(74.0)
                .spacing([14.0, 12.0])
                .show(ui, |ui| {
                    for name in [
                        "Model / local date",
                        "Input",
                        "Output",
                        "Cache read",
                        "Cache write",
                        "Total",
                        "Est. cost",
                    ] {
                        ui.strong(name);
                    }
                    if leader {
                        ui.strong("Top model · tokens");
                    }
                    ui.end_row();
                    rows(ui);
                });
        });
}
fn cells(ui: &mut egui::Ui, totals: &Totals) {
    for (value, known) in [
        (totals.uncached_input, totals.uncached_input_known),
        (totals.output, totals.output_known),
        (totals.cache_read, totals.cache_read_known),
        (totals.cache_write, totals.cache_write_known),
    ] {
        ui.label(count(value, known, totals.partial));
    }
    ui.label(token_label(totals));
    ui.label(price(totals));
}
pub(super) fn models(ui: &mut egui::Ui, s: &Snapshot, prepared: &Prepared) {
    ui.heading("Models by estimated cost");
    rank_note(ui, s);
    table(ui, "usage-model-detail", false, |ui| {
        for model in ranked(s, prepared) {
            ui.label(format!(
                "{} · {}{}",
                model.label,
                provider(model.provider),
                match model.group {
                    GroupKind::Other => " · combined remainder",
                    GroupKind::Unknown => " · unknown model group",
                    GroupKind::Named => "",
                }
            ));
            cells(ui, &model.totals);
            ui.end_row();
        }
    });
    footer(ui, s);
}
pub(super) fn daily(ui: &mut egui::Ui, s: &Snapshot, prepared: &Prepared) {
    ui.heading("Daily usage");
    ui.small("Newest first · unavailable leaders include ties or incomplete competition");
    table(ui, "usage-day-detail", true, |ui| {
        for day in s.daily.iter().rev() {
            ui.label(format!(
                "{}{}{}",
                day.date,
                if day.totals.partial {
                    " · partial coverage"
                } else {
                    ""
                },
                if day.date == chrono::Local::now().date_naive() {
                    " · today, ongoing"
                } else {
                    ""
                }
            ));
            cells(ui, &day.totals);
            ui.label(
                prepared
                    .leaders
                    .get(&day.date)
                    .map(String::as_str)
                    .unwrap_or("Unavailable"),
            );
            ui.end_row();
        }
    });
    footer(ui, s);
}
pub(super) fn hourly(ui: &mut egui::Ui, s: &Snapshot) {
    ui.heading("Hourly usage");
    ui.small("Individual active hours · local time · newest first · repeated hours retain their UTC offset");
    table(ui, "usage-hour-detail", false, |ui| {
        for bucket in s.buckets.iter().rev() {
            ui.label(&bucket.label);
            cells(ui, &bucket.totals);
            ui.end_row();
        }
    });
    footer(ui, s);
}
