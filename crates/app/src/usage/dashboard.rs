use super::*;

mod chart;
mod history;
mod limits;
mod style;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub(super) enum Page {
    #[default]
    Overview,
    Models,
    Daily,
    Hourly,
    Allowances,
    Sources,
}
impl Page {
    const ALL: [(Self, &'static str); 6] = [
        (Self::Overview, "Overview"),
        (Self::Models, "Models"),
        (Self::Daily, "Daily"),
        (Self::Hourly, "Hourly"),
        (Self::Allowances, "Allowances"),
        (Self::Sources, "Sources"),
    ];
    pub(super) fn historical(self) -> bool {
        !matches!(self, Self::Allowances | Self::Sources)
    }
}
#[derive(Default)]
pub(super) struct State {
    pub(super) page: Page,
    metric: chart::Metric,
    prepared: history::Prepared,
}
pub(super) fn measured_cost(state: &State) -> bool {
    state.metric == chart::Metric::Cost
}
pub(super) fn measure_metric(state: &mut State, cost: bool) {
    state.metric = if cost {
        chart::Metric::Cost
    } else {
        chart::Metric::Tokens
    };
}
impl View {
    pub(super) fn effective_period(&self) -> Period {
        if self.granularity == Granularity::Hour {
            Period::Week
        } else {
            self.period
        }
    }
}

pub(super) fn prepare(view: &mut View) {
    view.dashboard.prepared = view
        .snapshot
        .as_ref()
        .map(history::prepare)
        .unwrap_or_default();
}

pub(super) fn frame(ctx: &egui::Context, theme: &Theme) -> egui::Frame {
    style::Palette::of(ctx, theme).dialog()
}

pub(super) fn apply_style(ui: &mut egui::Ui, theme: &Theme) {
    style::apply(ui, theme);
}

pub(super) fn header(view: &mut View, ui: &mut egui::Ui) -> bool {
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

/// The artboard's amber notice: what limits the figures below, with the way to fix it.
fn banner(view: &mut View, ui: &mut egui::Ui) {
    let Some(s) = view.snapshot.as_ref() else {
        return;
    };
    let mut lines = Vec::new();
    if !matches!(s.status, Status::Ready | Status::Empty) {
        lines.push(status_label(s.status).to_owned());
        if s.has_history {
            lines.push(match history::range_dates(s) {
                Some(dates) => format!("Figures cover {dates} and may not be a full total."),
                None => {
                    "Figures describe the available history and may not be a full total.".into()
                }
            });
        }
    }
    if snapshot_has_partial_codex(Some(s)) {
        lines.push("Codex coverage can be incomplete: compressed rollouts and unverified fork history are skipped.".into());
    }
    if lines.is_empty() {
        return;
    }
    let p = style::palette(ui);
    let ink = p.ink.lerp_to_gamma(p.amber, 0.45);
    let mut open = false;
    egui::Frame::new()
        .fill(p.base.lerp_to_gamma(p.amber, 0.12))
        .stroke(egui::Stroke::new(1.0, p.base.lerp_to_gamma(p.amber, 0.35)))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                let (icon, _) =
                    ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                let stroke = egui::Stroke::new(1.5, ink);
                ui.painter().add(egui::Shape::closed_line(
                    vec![
                        icon.center_top() + egui::vec2(0.0, 1.5),
                        icon.right_bottom() - egui::vec2(1.5, 2.5),
                        icon.left_bottom() + egui::vec2(1.5, -2.5),
                    ],
                    stroke,
                ));
                ui.painter().line_segment(
                    [
                        icon.center() - egui::vec2(0.0, 2.0),
                        icon.center() + egui::vec2(0.0, 1.5),
                    ],
                    stroke,
                );
                ui.painter()
                    .circle_filled(icon.center() + egui::vec2(0.0, 4.0), 0.9, ink);
                let width = (ui.available_width() - 64.0).max(40.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(width, 0.0),
                    egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for line in &lines {
                            ui.add(egui::Label::new(egui::RichText::new(line).color(ink)).wrap());
                        }
                    },
                );
                // Left to right with explicit space, as in `style::card_header`.
                let link = egui::RichText::new("Sources").color(ink).underline();
                let link_width = ui
                    .painter()
                    .layout_no_wrap("Sources".into(), egui::FontId::proportional(13.0), ink)
                    .size()
                    .x;
                ui.add_space((ui.available_width() - link_width).max(0.0));
                open = ui
                    .add(egui::Label::new(link).sense(egui::Sense::click()))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked();
            });
        });
    if open {
        view.dashboard.page = Page::Sources;
    }
}

pub(super) fn body(
    view: &mut View,
    ui: &mut egui::Ui,
    theme: &Theme,
    #[cfg(target_os = "linux")] launch: &mut Option<quota_view::Launch>,
) {
    if let Some(error) = &view.consent.error {
        ui.colored_label(ui.visuals().error_fg_color, error);
    }
    let mut go = None;
    let mut apply_filter = false;
    match view.dashboard.page {
        Page::Sources => {
            style::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                style::heading(ui, "Local usage history", 15.0);
                style::note(ui, "History stays on this computer. Stopping collection retains already imported usage.");
                view.sources(ui);
            });
            ui.add_space(10.0);
            style::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                style::heading(ui, "Subscription allowance sources", 15.0);
                view.oauth.show(ui);
                ui.separator();
                #[cfg(target_os = "linux")]
                {
                    if let Some(ready) = view.quota.show(ui) {
                        *launch = Some(ready);
                    }
                }
                #[cfg(not(target_os = "linux"))]
                style::note(ui, "Claude reporting is unavailable on this platform.");
                view.allowances.show(ui);
            });
        }
        Page::Allowances => {
            style::heading(ui, "Current subscription windows", 15.0);
            style::note(
                ui,
                "Independent of the history date range · no allowance history is stored.",
            );
            limits::paint(view, ui, theme);
            if ui.button("Manage in Sources").clicked() {
                go = Some(Page::Sources);
            }
        }
        page => {
            banner(view, ui);
            if view.snapshot.as_ref().is_some_and(|s| {
                s.range.is_none() && !s.has_history && s.status == Status::Disabled
            }) {
                ui.label("No stored usage. Manage local history in Sources.");
                return;
            }
            if view.hide_result {
                ui.label("Updating selected scope...");
                return;
            }
            let Some(s) = view
                .snapshot
                .as_ref()
                .filter(|s| view.snapshot_matches_range(s) && s.status != Status::WaitingToClear)
            else {
                ui.label("Waiting for selected history...");
                return;
            };
            match page {
                Page::Overview => {
                    let mut metric = view.dashboard.metric;
                    let (allowances, models);
                    if ui.available_width() >= 900.0 {
                        let width = ui.available_width();
                        let side = 320.0;
                        let left = width - side - 16.0;
                        ui.spacing_mut().item_spacing.x = 16.0;
                        let mut links = (false, false);
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(left, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    history::overview(ui, s);
                                    ui.add_space(10.0);
                                    chart::paint(ui, s, &mut metric);
                                },
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(side, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    links.0 = limits::paint_compact(view, ui, theme);
                                    ui.add_space(10.0);
                                    links.1 = history::top(ui, s, &view.dashboard.prepared);
                                },
                            );
                        });
                        (allowances, models) = links;
                    } else {
                        history::overview(ui, s);
                        ui.add_space(10.0);
                        chart::paint(ui, s, &mut metric);
                        ui.add_space(10.0);
                        models = history::top(ui, s, &view.dashboard.prepared);
                        ui.add_space(10.0);
                        allowances = limits::paint_compact(view, ui, theme);
                    }
                    if allowances {
                        go = Some(Page::Allowances);
                    }
                    if models {
                        go = Some(Page::Models);
                    }
                    view.dashboard.metric = metric;
                }
                Page::Models => {
                    apply_filter =
                        history::models(ui, s, &view.dashboard.prepared, &mut view.model_filter);
                }
                Page::Daily => history::daily(ui, s, &view.dashboard.prepared),
                Page::Hourly => history::hourly(ui, s),
                _ => unreachable!(),
            }
        }
    }
    if let Some(page) = go {
        view.dashboard.page = page;
    }
    if apply_filter {
        let model = view.model_filter.trim();
        view.applied_model = (!model.is_empty()).then(|| model.to_owned());
        view.hide_result = true;
        request_comparison(view);
    }
}

// Keep tests last for the literal census (D27).
#[cfg(test)]
mod tests;
#[cfg(test)]
mod visual_tests;

#[cfg(test)]
mod fidelity_tests;
