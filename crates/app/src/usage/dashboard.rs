use super::*;

mod chart;
mod header;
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

#[cfg(test)]
use header::collected_text;
pub(super) use header::header;

pub(super) fn frame(ctx: &egui::Context, theme: &Theme) -> egui::Frame {
    style::Palette::of(ctx, theme).dialog()
}

pub(super) fn apply_style(ui: &mut egui::Ui, theme: &Theme) {
    style::apply(ui, theme);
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
