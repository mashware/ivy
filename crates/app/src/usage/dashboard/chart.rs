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
pub(super) fn color(ui: &egui::Ui, index: usize) -> egui::Color32 {
    let base = ui.visuals().selection.bg_fill;
    let palette = [
        base,
        egui::Color32::from_rgb(226, 133, 97),
        egui::Color32::from_rgb(76, 153, 230),
        egui::Color32::from_rgb(186, 155, 214),
        egui::Color32::from_rgb(190, 176, 105),
    ];
    palette[index % palette.len()]
}
pub(super) fn paint(ui: &mut egui::Ui, s: &Snapshot, metric: &mut Metric) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Usage per day · stacked by model");
        ui.selectable_value(metric, Metric::Tokens, "Tokens");
        ui.selectable_value(metric, Metric::Cost, "Est. cost");
    });
    ui.small("Gaps have no observed contribution; missing values are unavailable. Partial estimates are lower bounds.");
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
        egui::vec2(ui.available_width(), 180.0),
        egui::Sense::hover(),
    );
    let step = area.width() / count;
    let mut heights = vec![0.0f32; count as usize];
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
            .rect_filled(rect, 0.0, color(ui, row.group_index as usize));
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
    ui.horizontal(|ui| {
        ui.small(first.to_string());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.small(last.to_string());
        });
    });
    ui.horizontal_wrapped(|ui| {
        for (index, model) in s.models.iter().enumerate() {
            ui.colored_label(color(ui, index), "●");
            ui.small(format!(
                "{}{} · {}",
                model.label,
                if model.group == GroupKind::Other {
                    " (combined remainder)"
                } else {
                    ""
                },
                history::provider(model.provider)
            ));
        }
    });
}
