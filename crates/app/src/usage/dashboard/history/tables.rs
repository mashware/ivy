use super::super::{chart, style};
use super::*;

fn table_widths<'a>(
    ui: &egui::Ui,
    totals: impl Iterator<Item = &'a Totals>,
    leader: bool,
) -> [f32; 6] {
    let mut widths = [85.0_f32; 6];
    for t in totals {
        let values = [
            count(t.uncached_input, t.uncached_input_known, t.partial),
            count(t.output, t.output_known, t.partial),
            count(t.cache_read, t.cache_read_known, t.partial),
            count(t.cache_write, t.cache_write_known, t.partial),
            token_label(t),
            price(t),
        ];
        for (width, value) in widths.iter_mut().zip(values) {
            let measured = ui
                .painter()
                .layout_no_wrap(
                    value,
                    egui::FontId::monospace(13.0),
                    ui.visuals().text_color(),
                )
                .size()
                .x;
            *width = width.max(measured + 4.0);
        }
    }
    // Grid rounds each cell's position independently; reserve its cumulative pixel slack.
    let spare = (ui.available_width()
        - 4.0
        - 220.0
        - widths.iter().sum::<f32>()
        - 6.0 * 8.0
        - if leader { 168.0 } else { 0.0 })
    .max(0.0);
    for width in &mut widths {
        *width += spare / 6.0;
    }
    widths
}
fn numeric_cell(ui: &mut egui::Ui, width: f32, text: egui::RichText) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 28.0), egui::Sense::hover());
    let galley = egui::WidgetText::from(text).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        width,
        egui::TextStyle::Body,
    );
    let at = egui::pos2(
        rect.right() - galley.size().x,
        rect.center().y - galley.size().y / 2.0,
    );
    ui.painter()
        .galley(at, galley.clone(), ui.visuals().text_color());
    response.on_hover_text(galley.text());
}

fn table(
    ui: &mut egui::Ui,
    id: &str,
    leader: bool,
    widths: &[f32; 6],
    mut rows: impl FnMut(&mut egui::Ui),
) {
    egui::ScrollArea::horizontal()
        .id_salt((id, "horizontal"))
        .show(ui, |ui| {
            egui::Grid::new(id)
                .min_col_width(0.0)
                .spacing([8.0, 12.0])
                .show(ui, |ui| {
                    let (heading, _) =
                        ui.allocate_exact_size(egui::vec2(220.0, 28.0), egui::Sense::hover());
                    ui.painter().text(
                        heading.left_center(),
                        egui::Align2::LEFT_CENTER,
                        "Model / local date",
                        egui::FontId::proportional(12.0),
                        style::palette(ui).muted,
                    );
                    for (name, width) in [
                        "Input",
                        "Output",
                        "Cache read",
                        "Cache write",
                        "Total",
                        "Est. cost",
                    ]
                    .into_iter()
                    .zip(widths)
                    {
                        numeric_cell(
                            ui,
                            *width,
                            egui::RichText::new(name)
                                .size(12.0)
                                .color(style::palette(ui).muted),
                        );
                    }
                    if leader {
                        numeric_cell(
                            ui,
                            160.0,
                            egui::RichText::new("Top model · tokens")
                                .size(12.0)
                                .color(style::palette(ui).muted),
                        );
                    }
                    end_table_row(ui);
                    rows(ui);
                });
        });
}
fn end_table_row(ui: &mut egui::Ui) {
    ui.end_row();
    let y = ui.cursor().top() - 4.5;
    let clip = ui.clip_rect();
    ui.painter().line_segment(
        [egui::pos2(clip.left(), y), egui::pos2(clip.right(), y)],
        egui::Stroke::new(1.0, style::palette(ui).line),
    );
}
fn cells(ui: &mut egui::Ui, totals: &Totals, widths: &[f32; 6]) {
    let colors = [0x7ee2a8, 0xf09a8a, 0x8cc4ff, 0xf2c879];
    for (i, ((value, known), color)) in [
        (totals.uncached_input, totals.uncached_input_known),
        (totals.output, totals.output_known),
        (totals.cache_read, totals.cache_read_known),
        (totals.cache_write, totals.cache_write_known),
    ]
    .into_iter()
    .zip(colors)
    .enumerate()
    {
        numeric_cell(
            ui,
            widths[i],
            egui::RichText::new(count(value, known, totals.partial))
                .monospace()
                .color(style::readable_ink(ui, style::rgb(color))),
        );
    }
    numeric_cell(
        ui,
        widths[4],
        egui::RichText::new(token_label(totals)).monospace(),
    );
    numeric_cell(
        ui,
        widths[5],
        egui::RichText::new(price(totals))
            .monospace()
            .color(style::readable_ink(ui, style::palette(ui).green)),
    );
}
fn card_bottom(ui: &egui::Ui) -> f32 {
    let start = ui.cursor().top();
    let clip = ui.clip_rect();
    start + (clip.bottom() - start - 16.0).clamp(0.0, (clip.height() - 16.0).max(0.0))
}

fn bottom_footer(ui: &mut egui::Ui, s: &Snapshot, bottom: f32) {
    let mut measuring = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("usage-footer-size")
            .max_rect(egui::Rect::from_min_size(
                ui.cursor().min,
                egui::vec2(ui.available_width(), 0.0),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min))
            .sizing_pass()
            .invisible(),
    );
    footer(&mut measuring, s);
    let gap = (bottom - 16.0 - ui.cursor().top() - measuring.min_rect().height()).max(0.0);
    ui.add_space(gap);
    footer(ui, s);
}

pub(in crate::usage::dashboard) fn models(ui: &mut egui::Ui, s: &Snapshot, prepared: &Prepared) {
    let bottom = card_bottom(ui);
    style::card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.heading("Models by estimated cost");
        rank_note(ui, s);
        let widths = table_widths(ui, s.models.iter().map(|m| &m.totals), false);
        table(ui, "usage-model-detail", false, &widths, |ui| {
            for model in ranked(s, prepared) {
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        let index = s
                            .models
                            .iter()
                            .position(|m| std::ptr::eq(m, model))
                            .unwrap_or(0);
                        style::dot(ui, chart::series_color(s, index));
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
                    });
                    if coverage(s)
                        && model.totals.tokens_known
                        && !model.totals.partial
                        && s.totals.tokens_known
                        && s.totals.tokens > 0
                    {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(180.0, 4.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 2.0, style::palette(ui).line);
                        let fraction = (model.totals.tokens as f64 / s.totals.tokens as f64)
                            .clamp(0.0, 1.0) as f32;
                        let index = s
                            .models
                            .iter()
                            .position(|m| std::ptr::eq(m, model))
                            .unwrap_or(0);
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                rect.min,
                                egui::vec2(rect.width() * fraction, 4.0),
                            ),
                            2.0,
                            chart::series_color(s, index),
                        );
                    }
                });
                cells(ui, &model.totals, &widths);
                end_table_row(ui);
            }
        });
        bottom_footer(ui, s, bottom);
    });
}
pub(in crate::usage::dashboard) fn daily(ui: &mut egui::Ui, s: &Snapshot, prepared: &Prepared) {
    let bottom = card_bottom(ui);
    style::card(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.heading("Daily usage");
        ui.small("Newest first · unavailable leaders include ties or incomplete competition");
        let widths = table_widths(ui, s.daily.iter().map(|d| &d.totals), true);
        table(ui, "usage-day-detail", true, &widths, |ui| {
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
                cells(ui, &day.totals, &widths);
                ui.label(
                    prepared
                        .leaders
                        .get(&day.date)
                        .map(String::as_str)
                        .unwrap_or("Unavailable"),
                );
                end_table_row(ui);
            }
        });
        bottom_footer(ui, s, bottom);
    });
}
pub(in crate::usage::dashboard) fn hourly(ui: &mut egui::Ui, s: &Snapshot) {
    let bottom = card_bottom(ui);
    style::card(ui).show(ui, |ui| {
    ui.set_width(ui.available_width());
    ui.heading("Hourly usage");
    ui.small("Individual active hours · local time · newest first · repeated hours retain their UTC offset");
    let widths = table_widths(ui, s.buckets.iter().map(|b| &b.totals), false);
    table(ui, "usage-hour-detail", false, &widths, |ui| {
        for bucket in s.buckets.iter().rev() {
            ui.label(&bucket.label);
            cells(ui, &bucket.totals, &widths);
            end_table_row(ui);
        }
    });
    bottom_footer(ui, s, bottom);
    });
}
