//! The header every AI usage view shares: title, provider filter, the applied model, the range,
//! one collected time and Close (D138, second visual amendment).

use super::*;

pub(in crate::usage) fn header(view: &mut View, ui: &mut egui::Ui) -> bool {
    let before = (
        view.provider,
        view.period,
        view.applied_model.clone(),
        view.granularity,
    );
    let p = style::palette(ui);
    let wide = ui.available_width() >= 900.0;
    let mut close = false;
    let (collected, collected_detail) = collected(view);
    let mut chip_below = false;
    egui::Frame::new()
        .fill(p.card)
        .inner_margin(egui::Margin::symmetric(24, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                style::heading(ui, "AI usage", 18.0);
                provider_segments(view, ui);
                let right_width = if wide {
                    style::text_width(ui, &collected, egui::FontId::proportional(12.0))
                        + range_width(view, ui)
                        + 32.0
                        + 2.0 * 16.0
                } else {
                    32.0
                };
                // Reserved before the chip: a long model name must never push Close out. Where the
                // chip cannot fit at its narrowest, it moves to the row below.
                let chip_room = ui.available_width() - right_width - 16.0;
                if chip_room >= CHIP_MIN {
                    filter_chip(view, ui, chip_room);
                } else {
                    chip_below = true;
                }
                ui.add_space((ui.available_width() - right_width).max(0.0));
                if wide {
                    range_control(view, ui);
                    collected_label(ui, &collected, &collected_detail);
                }
                close = crate::ui::icons::close_button(ui).clicked();
            });
            if !wide || chip_below {
                ui.horizontal(|ui| {
                    if !wide {
                        range_control(view, ui);
                        collected_label(ui, &collected, &collected_detail);
                    }
                    if chip_below {
                        filter_chip(view, ui, ui.available_width());
                    }
                });
            }
        });
    egui::Frame::new()
        .fill(p.card)
        .inner_margin(egui::Margin {
            left: 24,
            right: 24,
            top: 8,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (page, label) in Page::ALL {
                    let selected = view.dashboard.page == page;
                    let text = if selected {
                        egui::RichText::new(label)
                            .font(egui::FontId::new(
                                13.0,
                                crate::fonts::ui_weight(ui.ctx(), 600),
                            ))
                            .color(p.ink)
                    } else {
                        egui::RichText::new(label).color(p.muted)
                    };
                    let response = ui.add(
                        egui::Button::new(text)
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(0)
                            .min_size(egui::vec2(0.0, 38.0)),
                    );
                    if selected {
                        ui.painter().line_segment(
                            [
                                response.rect.left_bottom() - egui::vec2(0.0, 1.0),
                                response.rect.right_bottom() - egui::vec2(0.0, 1.0),
                            ],
                            egui::Stroke::new(2.0, p.green),
                        );
                    }
                    if response.clicked() {
                        view.dashboard.page = page;
                    }
                }
            });
        });
    let (line, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(
        line.x_range(),
        line.center().y,
        egui::Stroke::new(1.0, p.line),
    );
    if view.dashboard.page.historical() {
        view.granularity = if view.dashboard.page == Page::Hourly {
            Granularity::Hour
        } else {
            Granularity::Day
        };
    }
    let after = (
        view.provider,
        view.period,
        view.applied_model.clone(),
        view.granularity,
    );
    if before != after {
        view.hide_result = true;
        request_comparison(view);
    }
    close
}

fn provider_segments(view: &mut View, ui: &mut egui::Ui) {
    let p = style::palette(ui);
    egui::Frame::new()
        .fill(p.base)
        .stroke(egui::Stroke::new(1.0, p.line))
        .corner_radius(8)
        .inner_margin(3)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal(|ui| {
                for (provider, label, color) in [
                    (None, "All", p.muted),
                    (Some(Provider::Claude), "Claude Code", style::CLAUDE),
                    (Some(Provider::Codex), "Codex", style::CODEX),
                ] {
                    let selected = view.provider == provider;
                    let ink = if selected { p.ink } else { p.muted };
                    let galley = ui.painter().layout_no_wrap(
                        label.to_owned(),
                        egui::FontId::proportional(13.0),
                        ink,
                    );
                    let size = egui::vec2(12.0 + 8.0 + 6.0 + galley.size().x + 12.0, 28.0);
                    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                    if selected {
                        ui.painter().rect_filled(rect, 6.0, p.line);
                    }
                    ui.painter().circle_filled(
                        egui::pos2(rect.left() + 16.0, rect.center().y),
                        4.0,
                        color,
                    );
                    let at =
                        egui::pos2(rect.left() + 26.0, rect.center().y - galley.size().y / 2.0);
                    ui.painter().galley(at, galley, ink);
                    if response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        view.provider = provider;
                    }
                }
            });
        });
}

/// An applied exact-model filter scopes every historical view, so it stays visible and removable
/// in the shared header on those views; it is set from the Models card. Allowances and Sources
/// are not scoped by it, so it is not shown over them.
fn filter_chip(view: &mut View, ui: &mut egui::Ui, max_width: f32) {
    let Some(model) = view.applied_model.clone() else {
        return;
    };
    if !view.dashboard.page.historical() {
        return;
    }
    let p = style::palette(ui);
    let clear = style::text_width(ui, "Clear", egui::FontId::proportional(12.0));
    // Inner margin both sides, the gap before Clear, and the 1-point stroke both sides.
    let label_width = (max_width - 16.0 - 6.0 - 2.0 - clear).max(0.0);
    egui::Frame::new()
        .fill(p.base)
        .stroke(egui::Stroke::new(1.0, p.line))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.horizontal(|ui| {
                let text = format!("Model: {model}");
                let galley = style::truncated(ui, &text, 12.0, p.ink, label_width);
                let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
                ui.painter().galley(rect.min, galley, p.ink);
                response.on_hover_text(text);
                if style::link(ui, "Clear")
                    .on_hover_text("Clear model filter")
                    .clicked()
                {
                    view.model_filter.clear();
                    view.applied_model = None;
                }
            });
        });
}

/// The chip's narrowest useful size: `Model: x…`, Clear, padding and stroke.
const CHIP_MIN: f32 = 140.0;

fn range_width(view: &View, ui: &egui::Ui) -> f32 {
    if view.dashboard.page == Page::Hourly {
        style::text_width(
            ui,
            "Last 7 days · local hours",
            egui::FontId::proportional(12.0),
        )
    } else {
        40.0 + 8.0 + ui.spacing().combo_width + 24.0
    }
}

fn range_control(view: &mut View, ui: &mut egui::Ui) {
    if view.dashboard.page == Page::Hourly {
        style::note(ui, "Last 7 days · local hours");
        return;
    }
    // The dates the figures below describe; while a new range is loading, the one requested.
    let dates = if view.hide_result {
        view.effective_period().range()
    } else {
        view.snapshot.as_ref().and_then(|s| s.range)
    }
    .and_then(history::dates_of)
    .unwrap_or_else(|| "Date range unavailable".into());
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(egui::RichText::new("Range").color(style::palette(ui).muted));
        egui::ComboBox::from_id_salt("usage-period")
            .selected_text(format!(
                "Last {}",
                Period::OPTIONS
                    .iter()
                    .find(|(p, _)| *p == view.period)
                    .unwrap()
                    .1
            ))
            .show_ui(ui, |ui| {
                for (period, label) in Period::OPTIONS {
                    ui.selectable_value(&mut view.period, period, label);
                }
            })
            .response
            .on_hover_text(dates);
    });
}

/// One "Collected" time for the providers in scope: the oldest successful sweep among those whose
/// figures can be on screen, so the header never claims fresher data than one of them has (D138
/// amended). A provider whose collection is off still counts when it has a sweep: its retained
/// history is still in the figures.
pub(super) fn collected_text(
    scope: Option<Provider>,
    sources: [(Provider, bool, Option<i64>); 2],
    now_ms: i64,
) -> (String, String) {
    let local = |ms| chrono::DateTime::from_timestamp_millis(ms).map(|d| d.with_timezone(&Local));
    let in_scope = sources
        .into_iter()
        .filter(|(provider, _, _)| scope.is_none_or(|s| s == *provider));
    let mut detail = Vec::new();
    let mut off = false;
    let mut counted = false;
    let mut never = false;
    let mut unreadable = false;
    let mut oldest: Option<i64> = None;
    for (provider, enabled, at) in in_scope {
        let name = history::provider(provider);
        let when = at.map(|ms| {
            local(ms)
                .map(|at| at.format("%b %d %H:%M %Z").to_string())
                .unwrap_or_else(|| "at an unreadable time".into())
        });
        detail.push(match (enabled, &when) {
            (false, Some(when)) => format!("{name}: collection off, last collected {when}"),
            (false, None) => format!("{name}: collection off"),
            (true, Some(when)) => format!("{name}: collected {when}"),
            (true, None) => format!("{name}: not collected yet"),
        });
        match at {
            Some(ms) => {
                counted = true;
                off |= !enabled;
                unreadable |= local(ms).is_none();
                oldest = Some(oldest.map_or(ms, |o| o.min(ms)));
            }
            None if enabled => {
                counted = true;
                never = true;
            }
            None => {}
        }
    }
    use chrono::Datelike;
    let label = match (
        counted,
        never || unreadable,
        oldest.and_then(local),
        local(now_ms),
    ) {
        (false, _, _, _) => "Collection off".to_owned(),
        (true, true, _, _) if unreadable => "Collected time unreadable".to_owned(),
        (true, true, _, _) | (true, false, None, _) => "Not collected yet".to_owned(),
        (true, false, Some(at), Some(now)) if at.date_naive() == now.date_naive() => {
            format!("Collected {}", at.format("%H:%M"))
        }
        (true, false, Some(at), Some(now)) if at.year() == now.year() => {
            format!("Collected {}", at.format("%b %-d %H:%M"))
        }
        (true, false, Some(at), _) => format!("Collected {}", at.format("%b %-d, %Y %H:%M")),
    };
    // A sweep from a provider that no longer collects will not be followed by another.
    let label = if off && label.starts_with("Collected ") {
        format!("{label} · off")
    } else {
        label
    };
    (label, detail.join("\n"))
}

fn collected(view: &View) -> (String, String) {
    let Some(s) = view.snapshot.as_ref() else {
        // Nothing has been read yet: say that, not something about collection.
        return ("Waiting for history".into(), "Waiting for history".into());
    };
    collected_text(
        view.provider,
        [
            (Provider::Claude, s.enabled, s.last_success_at_ms),
            (Provider::Codex, s.codex_enabled, s.codex_last_success_at_ms),
        ],
        chrono::Utc::now().timestamp_millis(),
    )
}

fn collected_label(ui: &mut egui::Ui, label: &str, detail: &str) {
    let ink = style::palette(ui).muted;
    ui.add(egui::Label::new(egui::RichText::new(label).size(12.0).color(ink)).truncate())
        .on_hover_text(detail);
}
