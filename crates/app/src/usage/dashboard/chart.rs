use super::history;
use eframe::egui;
use usage_core::{GroupKind, Snapshot, Totals};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Metric {
    #[default]
    Tokens,
    Cost,
}
fn value(t: &Totals, metric: Metric) -> Option<f64> {
    match metric {
        Metric::Tokens => t.tokens_known.then_some(t.tokens as f64),
        Metric::Cost => t.estimate.as_ref().map(|c| c.usd).filter(|v| v.is_finite()),
    }
}
fn color_family(model: &usage_core::Model) -> u8 {
    if model.group != GroupKind::Named {
        return 0;
    }
    if model.provider == usage_core::Provider::Codex {
        return 4;
    }
    let label = model.label.as_bytes();
    if label
        .windows(6)
        .any(|part| part.eq_ignore_ascii_case(b"sonnet"))
    {
        2
    } else if label
        .windows(5)
        .any(|part| part.eq_ignore_ascii_case(b"haiku"))
    {
        3
    } else {
        1
    }
}
pub(super) fn series_color(s: &Snapshot, index: usize) -> egui::Color32 {
    let Some(model) = s.models.get(index) else {
        return super::style::rgb(0x7d8590);
    };
    let family = color_family(model);
    let ordinal = s.models[..index]
        .iter()
        .filter(|m| color_family(m) == family)
        .count();
    if ordinal == 0 {
        return match family {
            1 => super::style::CLAUDE,
            2 => super::style::rgb(0xf0b99a),
            3 => super::style::rgb(0xc9b8ae),
            4 => super::style::CODEX,
            _ => super::style::rgb(0x7d8590),
        };
    }
    let x = ((ordinal - 1) % 7) as u8;
    let y = ((ordinal - 1) / 7) as u8;
    match family {
        1 => egui::Color32::from_rgb(180 + x * 10, 85 + y * 14, 65 + y * 12),
        2 => egui::Color32::from_rgb(210 + x * 6, 140 + y * 9, 105 + y * 10),
        3 => egui::Color32::from_rgb(145 + x * 10, 120 + y * 10, 115 + y * 10),
        4 => egui::Color32::from_rgb(55 + y * 12, 120 + x * 12, 200 + y * 7),
        _ => egui::Color32::from_rgb(112 + x * 12, 118 + x * 12, 126 + x * 12),
    }
}
pub(super) fn paint(ui: &mut egui::Ui, s: &Snapshot, metric: &mut Metric) {
    super::style::card(ui).show(ui, |ui| {
    ui.set_width(ui.available_width());
    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            super::style::heading(ui, match metric { Metric::Tokens => "Tokens per day", Metric::Cost => "Est. cost per day" }, 15.0)
                .on_hover_text("Gaps have no observed contribution; missing values are unavailable. Partial estimates are lower bounds.");
            super::style::note(ui, "Stacked by model");
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if super::style::segment(ui, "Est. cost", *metric == Metric::Cost).clicked() { *metric = Metric::Cost; }
            if super::style::segment(ui, "Tokens", *metric == Metric::Tokens).clicked() { *metric = Metric::Tokens; }
        });
    });
    let Some(range) = s.range else {
        return;
    };
    let date = |ms| {
        chrono::DateTime::from_timestamp_millis(ms)
            .map(|d| d.with_timezone(&chrono::Local).date_naive())
    };
    let (Some(first), Some(last)) = (date(range.start_ms), date(range.end_ms - 1)) else {
        return;
    };
    if s.day_models.is_empty() {
        ui.label("No dated model detail available.");
        return;
    }
    let count = (last - first).num_days().clamp(0, 365) as f32 + 1.0;
    let max = s
        .daily
        .iter()
        .filter_map(|d| value(&d.totals, *metric))
        .fold(0.0, f64::max);
    let (area, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), (ui.clip_rect().bottom() - ui.cursor().min.y - 96.0).clamp(260.0, 480.0)),
        egui::Sense::hover(),
    );
    let step = area.width() / count;
    let mut heights = vec![0.0f32; count as usize];
    let colors: Vec<_> = (0..s.models.len()).map(|index| series_color(s, index)).collect();
    for row in &s.day_models {
        let Some(model) = s.models.get(row.group_index as usize) else {
            continue;
        };
        let day = (row.date - first).num_days();
        if day < 0 || day >= count as i64 {
            continue;
        }
        let Some(v) = value(&row.totals, *metric) else {
            continue;
        };
        let height = if max > 0.0 {
            (v / max) as f32 * area.height()
        } else {
            0.0
        };
        let bottom = area.bottom() - heights[day as usize];
        let left = area.left() + day as f32 * step;
        let rect = egui::Rect::from_min_max(
            egui::pos2(left + step * 0.1, bottom - height),
            egui::pos2(left + step * 0.9, bottom),
        );
        ui.painter()
            .rect_filled(rect, 0.0, colors[row.group_index as usize]);
        heights[day as usize] += height;
        let label = match metric {
            Metric::Tokens => format!("{} tokens", super::super::paint::token_label(&row.totals)),
            Metric::Cost => history::price(&row.totals),
        };
        ui.interact(
            rect.expand(1.0),
            ui.id().with((row.date, row.group_index)),
            egui::Sense::hover(),
        )
        .on_hover_text(format!(
            "{} · {} · {} · {label}",
            row.date,
            history::provider(model.provider),
            model.label
        ));
    }
    ui.painter().hline(
        area.x_range(),
        area.bottom() + 0.5,
        egui::Stroke::new(1.0, super::style::palette(ui).line),
    );
    let (dates, _) =
        ui.allocate_exact_size(egui::vec2(area.width(), 16.0), egui::Sense::hover());
    // Labels name the days the bars draw: the bars stop at `count`, and the middle label sits
    // under its own bar. A range too short for three distinct dates paints only the distinct ones.
    let days = count as i64;
    let middle = (days - 1) / 2;
    let bar_x = |day: i64| area.left() + (day as f32 + 0.5) * step;
    let mut labels = vec![(0, egui::Align2::LEFT_CENTER, dates.left())];
    if middle > 0 && middle < days - 1 {
        labels.push((middle, egui::Align2::CENTER_CENTER, bar_x(middle)));
    }
    if days > 1 {
        labels.push((days - 1, egui::Align2::RIGHT_CENTER, dates.right()));
    }
    for (day, align, x) in labels {
        ui.painter().text(
            egui::pos2(x, dates.center().y),
            align,
            history::short_date(first + chrono::Duration::days(day)),
            egui::FontId::proportional(12.0),
            super::style::palette(ui).muted,
        );
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for (index, model) in s.models.iter().enumerate() {
            super::style::dot(ui, colors[index]);
            // Each provider has its own "Unknown model" and "Other models": name the provider
            // when the label alone would not tell two series apart.
            let shared = s
                .models
                .iter()
                .filter(|m| m.label == model.label)
                .count()
                > 1;
            ui.small(format!(
                "{}{}{}",
                model.label,
                if shared {
                    format!(" · {}", history::provider(model.provider))
                } else {
                    String::new()
                },
                if model.group == GroupKind::Other {
                    " (combined remainder)"
                } else {
                    ""
                }
            ))
            .on_hover_text(history::provider(model.provider));
            ui.add_space(10.0);
        }
    });
    });
}
