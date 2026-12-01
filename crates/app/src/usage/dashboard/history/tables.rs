use super::super::{chart, style};
use super::cell::{self, Cell};
use super::*;

const PAD: f32 = 16.0;
const GAP: f32 = 8.0;
const HEADER_HEIGHT: f32 = 33.0;
const FOOTER_HEIGHT: f32 = 41.0;
const MONO: f32 = 13.0;

/// One column: its artboard share (`fr`) and the narrowest it may get before the table scrolls.
struct Column {
    title: &'static str,
    fr: f32,
    min: f32,
    numeric: bool,
}

/// Column rectangles relative to the row's left edge, and the row's full width.
struct Grid {
    columns: Vec<(f32, f32)>,
    width: f32,
}

/// The artboards' `fr` proportions with a per-column floor: a column too narrow for its widest
/// figure keeps that width and the others share what is left; when the floors alone do not fit,
/// the table keeps them and scrolls sideways.
fn grid(available: f32, columns: &[Column]) -> Grid {
    let inner = available - 2.0 * PAD - GAP * (columns.len() - 1) as f32;
    let mut widths: Vec<f32> = columns.iter().map(|c| c.min).collect();
    if widths.iter().sum::<f32>() < inner {
        let mut fixed = vec![false; columns.len()];
        loop {
            let free = inner
                - (0..columns.len())
                    .filter(|&i| fixed[i])
                    .map(|i| widths[i])
                    .sum::<f32>();
            let share: f32 = (0..columns.len())
                .filter(|&i| !fixed[i])
                .map(|i| columns[i].fr)
                .sum();
            let unit = free / share;
            let mut changed = false;
            for (i, column) in columns.iter().enumerate() {
                if !fixed[i] && column.fr * unit < column.min {
                    fixed[i] = true;
                    changed = true;
                }
            }
            if !changed {
                for (i, column) in columns.iter().enumerate() {
                    if !fixed[i] {
                        widths[i] = column.fr * unit;
                    }
                }
                break;
            }
        }
    }
    let mut x = PAD;
    let mut placed = Vec::with_capacity(widths.len());
    for width in widths {
        placed.push((x, width));
        x += width + GAP;
    }
    Grid {
        columns: placed,
        width: x - GAP + PAD,
    }
}

fn text_width(ui: &egui::Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter()
        .layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE)
        .size()
        .x
        .ceil()
}

/// The six figures of a row: four token kinds, the total and the estimate.
fn figures(t: &Totals) -> [Cell; 6] {
    [
        cell::tokens(t.uncached_input, t.uncached_input_known, t.partial),
        cell::tokens(t.output, t.output_known, t.partial),
        cell::tokens(t.cache_read, t.cache_read_known, t.partial),
        cell::tokens(t.cache_write, t.cache_write_known, t.partial),
        cell::total_tokens(t),
        cell::cost(t),
    ]
}

const FIGURES: [&str; 6] = [
    "Input",
    "Output",
    "Cache read",
    "Cache write",
    "Total",
    "Est. cost",
];

fn columns<'a>(
    ui: &egui::Ui,
    label: (&'static str, f32, f32),
    rows: impl Iterator<Item = &'a Totals>,
    trailing: Option<(&'static str, f32, f32)>,
) -> Vec<Column> {
    let mut mins = FIGURES.map(|title| text_width(ui, title, egui::FontId::proportional(12.0)));
    for t in rows {
        for (min, figure) in mins.iter_mut().zip(figures(t)) {
            *min = min.max(text_width(
                ui,
                &figure.compact,
                egui::FontId::monospace(MONO),
            ));
        }
    }
    let mut out = vec![Column {
        title: label.0,
        fr: label.1,
        min: label.2,
        numeric: false,
    }];
    out.extend(FIGURES.iter().zip(mins).map(|(title, min)| Column {
        title,
        fr: 1.0,
        min,
        numeric: true,
    }));
    if let Some((title, fr, min)) = trailing {
        out.push(Column {
            title,
            fr,
            min,
            numeric: true,
        });
    }
    out
}

fn cell_rect(row: egui::Rect, (x, width): (f32, f32)) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(row.left() + x, row.top()),
        egui::vec2(width, row.height()),
    )
}

/// Paints `text` inside `rect` and nowhere else; the full text is the hover.
fn paint_text(
    ui: &egui::Ui,
    rect: egui::Rect,
    text: &str,
    font: egui::FontId,
    color: egui::Color32,
    right: bool,
) {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, color);
    let x = if right {
        rect.right() - galley.size().x
    } else {
        rect.left()
    };
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .galley(
            egui::pos2(x, rect.center().y - galley.size().y / 2.0),
            galley,
            color,
        );
}

/// A single-line galley cut with `…` to `width`, so a long model name never runs under the
/// next column.
pub(in crate::usage::dashboard) fn truncated(
    ui: &egui::Ui,
    text: &str,
    size: f32,
    color: egui::Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.to_owned(),
        egui::FontId::proportional(size),
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    ui.fonts_mut(|f| f.layout_job(job))
}

fn hover(
    ui: &egui::Ui,
    rect: egui::Rect,
    id: impl std::hash::Hash + std::fmt::Debug,
    text: String,
) {
    ui.interact(rect, ui.id().with(id), egui::Sense::hover())
        .on_hover_text(text);
}

fn header_row(ui: &mut egui::Ui, grid: &Grid, columns: &[Column]) {
    let p = style::palette(ui);
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(grid.width.max(ui.available_width()), HEADER_HEIGHT),
        egui::Sense::hover(),
    );
    let stroke = egui::Stroke::new(1.0, p.line);
    ui.painter().hline(row.x_range(), row.top() + 0.5, stroke);
    ui.painter()
        .hline(row.x_range(), row.bottom() - 0.5, stroke);
    for (column, place) in columns.iter().zip(&grid.columns) {
        paint_text(
            ui,
            cell_rect(row, *place),
            column.title,
            egui::FontId::proportional(12.0),
            p.muted,
            column.numeric,
        );
    }
}

/// Allocates one body row, paints its six figures and returns its rectangle for the label cells.
fn figure_row(
    ui: &mut egui::Ui,
    grid: &Grid,
    height: f32,
    totals: &Totals,
    id: &str,
) -> egui::Rect {
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(grid.width.max(ui.available_width()), height),
        egui::Sense::hover(),
    );
    let colors = [0x7ee2a8, 0xf09a8a, 0x8cc4ff, 0xf2c879];
    let p = style::palette(ui);
    for (i, figure) in figures(totals).into_iter().enumerate() {
        let rect = cell_rect(row, grid.columns[i + 1]);
        let color = match i {
            0..=3 => style::readable_ink(ui, style::rgb(colors[i])),
            4 => p.ink,
            _ => style::readable_ink(ui, p.green),
        };
        paint_text(
            ui,
            rect,
            &figure.compact,
            egui::FontId::monospace(MONO),
            color,
            true,
        );
        hover(ui, rect, (id, i), figure.exact);
    }
    ui.painter().hline(
        row.x_range(),
        row.bottom() - 0.5,
        egui::Stroke::new(1.0, style::rule(ui)),
    );
    row
}

fn count_of(n: usize, unit: &str) -> String {
    format!("{n} {unit}{}", if n == 1 { "" } else { "s" })
}

fn card_bottom(ui: &egui::Ui) -> f32 {
    let start = ui.cursor().top();
    let clip = ui.clip_rect();
    start + (clip.bottom() - start - 16.0).clamp(0.0, (clip.height() - 16.0).max(0.0))
}

/// The artboards' one-line footer pinned to the card's bottom: caveat left, totals right.
fn footer(ui: &mut egui::Ui, s: &Snapshot, bottom: f32, caveat: &str, count: Option<String>) {
    ui.add_space((bottom - 1.0 - FOOTER_HEIGHT - ui.cursor().top()).max(0.0));
    let p = style::palette(ui);
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), FOOTER_HEIGHT),
        egui::Sense::hover(),
    );
    ui.painter().hline(
        row.x_range(),
        row.top() + 0.5,
        egui::Stroke::new(1.0, p.line),
    );
    let inner = row.shrink2(egui::vec2(PAD, 0.0));
    let mut summary_width = 0.0;
    if let Some(count) = count {
        let mono = |color| egui::TextFormat::simple(egui::FontId::monospace(12.0), color);
        let mut job = egui::text::LayoutJob::default();
        job.append(
            &format!("{} tokens · est. ", cell::total_tokens(&s.totals).compact),
            0.0,
            mono(p.ink),
        );
        job.append(
            &cell::cost(&s.totals).compact,
            0.0,
            mono(style::readable_ink(ui, p.green)),
        );
        job.append(&format!(" · {count}"), 0.0, mono(p.ink));
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        summary_width = galley.size().x;
        let at = egui::pos2(
            inner.right() - galley.size().x,
            inner.center().y - galley.size().y / 2.0,
        );
        let rect = egui::Rect::from_min_size(at, galley.size());
        ui.painter().galley(at, galley, p.ink);
        hover(ui, rect, "usage-footer-summary", super::caveats(s, false));
    }
    let left = egui::Rect::from_min_max(
        inner.min,
        egui::pos2(inner.right() - summary_width - 16.0, inner.bottom()),
    );
    paint_text(
        ui,
        left,
        caveat,
        egui::FontId::proportional(12.0),
        p.muted,
        false,
    );
    hover(ui, left, "usage-footer-caveat", caveat.to_owned());
}

/// A history card: header with meta, a table that scrolls sideways under its floors, a footer.
fn card(
    ui: &mut egui::Ui,
    title: &str,
    meta: &str,
    meta_hover: String,
    body: impl FnOnce(&mut egui::Ui),
    after: impl FnOnce(&mut egui::Ui, f32),
) {
    let bottom = card_bottom(ui);
    style::card(ui).inner_margin(0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: 16,
                right: 16,
                top: 16,
                bottom: 12,
            })
            .show(ui, |ui| {
                if let Some(meta) = style::card_header(ui, title, Some(meta), false) {
                    meta.on_hover_text(meta_hover);
                }
            });
        body(ui);
        after(ui, bottom);
    });
}

fn table(ui: &mut egui::Ui, id: &str, columns: &[Column], rows: impl FnOnce(&mut egui::Ui, &Grid)) {
    egui::ScrollArea::horizontal()
        .id_salt((id, "horizontal"))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let grid = grid(ui.available_width(), columns);
            ui.vertical(|ui| {
                header_row(ui, &grid, columns);
                rows(ui, &grid);
            });
        });
}

/// Returns `true` when the exact-model filter field was submitted.
pub(in crate::usage::dashboard) fn models(
    ui: &mut egui::Ui,
    s: &Snapshot,
    prepared: &Prepared,
    filter: &mut String,
) -> bool {
    let mut submitted = false;
    let meta = format!(
        "{} models · {} tokens · {}{}{}",
        s.models.len(),
        cell::total_tokens(&s.totals).compact,
        cell::cost(&s.totals).compact,
        range_dates(s)
            .map(|d| format!(" · {d}"))
            .unwrap_or_default(),
        if complete_rank(s) {
            ""
        } else {
            " · ranking incomplete"
        }
    );
    card(
        ui,
        "Models by estimated cost",
        &meta,
        caveats(s, true),
        |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 16,
                    right: 16,
                    top: 0,
                    bottom: 10,
                })
                .show(ui, |ui| {
                    let input = ui.add(
                        egui::TextEdit::singleline(filter)
                            .hint_text("Filter by exact model name")
                            .char_limit(128)
                            .desired_width(220.0),
                    );
                    submitted = input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                });
            let columns = columns(
                ui,
                ("Model", 2.2, 170.0),
                s.models.iter().map(|m| &m.totals),
                None,
            );
            table(ui, "usage-model-detail", &columns, |ui, grid| {
                let p = style::palette(ui);
                for model in ranked(s, prepared) {
                    let index = s
                        .models
                        .iter()
                        .position(|m| std::ptr::eq(m, model))
                        .unwrap_or(0);
                    let color = chart::series_color(s, index);
                    let row = figure_row(ui, grid, 53.0, &model.totals, &model.label);
                    let rect = cell_rect(row, grid.columns[0]);
                    let line = egui::Rect::from_min_size(
                        egui::pos2(rect.left(), rect.top() + 12.0),
                        egui::vec2(rect.width(), 18.0),
                    );
                    ui.painter().circle_filled(
                        egui::pos2(line.left() + 4.0, line.center().y),
                        4.0,
                        color,
                    );
                    let note = match model.group {
                        GroupKind::Other => " · combined remainder",
                        GroupKind::Unknown => " · unknown model group",
                        GroupKind::Named => "",
                    };
                    let name_rect = egui::Rect::from_min_max(
                        egui::pos2(line.left() + 16.0, line.top()),
                        egui::pos2(rect.right(), line.bottom()),
                    );
                    let name = truncated(ui, &model.label, 13.0, p.ink, name_rect.width());
                    let name_width = name.size().x;
                    ui.painter()
                        .with_clip_rect(rect.intersect(ui.clip_rect()))
                        .galley(
                            egui::pos2(name_rect.left(), line.center().y - name.size().y / 2.0),
                            name,
                            p.ink,
                        );
                    let rest = egui::Rect::from_min_max(
                        egui::pos2(name_rect.left() + name_width + 8.0, line.top()),
                        name_rect.max,
                    );
                    if rest.width() > 0.0 {
                        let galley = truncated(
                            ui,
                            &format!("{}{note}", provider(model.provider)),
                            13.0,
                            p.muted,
                            rest.width(),
                        );
                        ui.painter()
                            .with_clip_rect(rest.intersect(ui.clip_rect()))
                            .galley(
                                egui::pos2(rest.left(), line.center().y - galley.size().y / 2.0),
                                galley,
                                p.muted,
                            );
                    }
                    let bar = egui::Rect::from_min_size(
                        egui::pos2(rect.left(), line.bottom() + 6.0),
                        egui::vec2(rect.width(), 4.0),
                    );
                    if let Some(share) = complete_share(s, &model.totals) {
                        ui.painter().rect_filled(bar, 2.0, style::rule(ui));
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                bar.min,
                                egui::vec2(bar.width() * share, 4.0),
                            ),
                            2.0,
                            color,
                        );
                    }
                    hover(
                        ui,
                        rect,
                        ("usage-model-name", index),
                        format!("{} · {}{note}", model.label, provider(model.provider)),
                    );
                }
            });
        },
        |ui, bottom| {
            footer(
                ui,
                s,
                bottom,
                "Estimated at API list rates. A model with no bundled rate shows its tokens and «no rate» instead of a cost.",
                None,
            )
        },
    );
    submitted
}

fn day_label(day: &usage_core::Day) -> String {
    let mark = if day.totals.partial {
        " · partial"
    } else if day.date == chrono::Local::now().date_naive() {
        " · today"
    } else {
        ""
    };
    format!("{}{mark}", short_date(day.date))
}

pub(in crate::usage::dashboard) fn daily(ui: &mut egui::Ui, s: &Snapshot, prepared: &Prepared) {
    let meta = format!(
        "{}newest first",
        range_dates(s)
            .map(|d| format!("{d} · "))
            .unwrap_or_default()
    );
    card(
        ui,
        "Daily usage",
        &meta,
        "Sorted by date · unavailable leaders include ties or incomplete competition".into(),
        |ui| {
            let label_min = s
                .daily
                .iter()
                .map(|d| text_width(ui, &day_label(d), egui::FontId::monospace(MONO)))
                .fold(60.0, f32::max);
            let columns = columns(
                ui,
                ("Date", 1.2, label_min),
                s.daily.iter().map(|d| &d.totals),
                Some(("Top model", 0.9, 90.0)),
            );
            table(ui, "usage-day-detail", &columns, |ui, grid| {
                let p = style::palette(ui);
                for day in s.daily.iter().rev() {
                    let id = day.date.to_string();
                    let row = figure_row(ui, grid, 36.0, &day.totals, &id);
                    let date = cell_rect(row, grid.columns[0]);
                    paint_text(
                        ui,
                        date,
                        &day_label(day),
                        egui::FontId::monospace(MONO),
                        p.ink,
                        false,
                    );
                    hover(
                        ui,
                        date,
                        (&id, "date"),
                        format!(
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
                        ),
                    );
                    let leader = cell_rect(row, *grid.columns.last().unwrap());
                    match prepared.leaders.get(&day.date) {
                        Some(name) => {
                            let index = s.models.iter().position(|m| &m.label == name);
                            let width = text_width(ui, name, egui::FontId::proportional(12.0))
                                .min(leader.width() - 14.0);
                            let text = egui::Rect::from_min_max(
                                egui::pos2(leader.right() - width, leader.top()),
                                leader.max,
                            );
                            ui.painter().circle_filled(
                                egui::pos2(text.left() - 10.0, leader.center().y),
                                4.0,
                                index.map_or(p.muted, |i| chart::series_color(s, i)),
                            );
                            paint_text(
                                ui,
                                text,
                                name,
                                egui::FontId::proportional(12.0),
                                p.ink,
                                false,
                            );
                            hover(ui, leader, (&id, "leader"), format!("{name} · most tokens"));
                        }
                        None => {
                            paint_text(
                                ui,
                                leader,
                                "—",
                                egui::FontId::proportional(12.0),
                                p.muted,
                                true,
                            );
                            hover(
                                ui,
                                leader,
                                (&id, "leader"),
                                "Unavailable · a tie or incomplete competition".into(),
                            );
                        }
                    }
                }
            });
        },
        |ui, bottom| {
            footer(
                ui,
                s,
                bottom,
                "A day marked partial had files Ivy could not finish reading.",
                Some(count_of(s.daily.len(), "day")),
            )
        },
    );
}

pub(in crate::usage::dashboard) fn hourly(ui: &mut egui::Ui, s: &Snapshot) {
    let label = |b: &usage_core::Bucket| {
        format!(
            "{}{}",
            b.label,
            if b.totals.partial { " · partial" } else { "" }
        )
    };
    card(
        ui,
        "Hourly usage",
        "local time · newest first",
        "Individual active hours · local time · newest first · repeated hours retain their UTC offset".into(),
        |ui| {
            let label_min = s
                .buckets
                .iter()
                .map(|b| text_width(ui, &label(b), egui::FontId::monospace(MONO)))
                .fold(60.0, f32::max);
            let columns = columns(ui, ("Hour", 1.2, label_min), s.buckets.iter().map(|b| &b.totals), None);
            table(ui, "usage-hour-detail", &columns, |ui, grid| {
                let p = style::palette(ui);
                for (n, bucket) in s.buckets.iter().rev().enumerate() {
                    let id = format!("hour-{n}");
                    let row = figure_row(ui, grid, 36.0, &bucket.totals, &id);
                    let rect = cell_rect(row, grid.columns[0]);
                    paint_text(ui, rect, &label(bucket), egui::FontId::monospace(MONO), p.ink, false);
                    hover(ui, rect, (&id, "label"), bucket.label.clone());
                }
            });
        },
        |ui, bottom| {
            footer(
                ui,
                s,
                bottom,
                "An hour marked partial had files Ivy could not finish reading.",
                Some(count_of(s.buckets.len(), "hour")),
            )
        },
    );
}
