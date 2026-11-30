use super::*;

mod chart;
mod history;
mod limits;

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

pub(super) fn header(view: &mut View, ui: &mut egui::Ui) {
    let before = (
        view.provider,
        view.period,
        view.applied_model.clone(),
        view.granularity,
    );
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut view.provider, None, "All providers");
        ui.selectable_value(&mut view.provider, Some(Provider::Claude), "Claude Code");
        ui.selectable_value(&mut view.provider, Some(Provider::Codex), "Codex");
        if view.dashboard.page == Page::Hourly {
            ui.label("Last 7 days · local hours");
        } else {
            egui::ComboBox::from_id_salt("usage-period")
                .selected_text(
                    Period::OPTIONS
                        .iter()
                        .find(|(p, _)| *p == view.period)
                        .unwrap()
                        .1,
                )
                .show_ui(ui, |ui| {
                    for (period, label) in Period::OPTIONS {
                        ui.selectable_value(&mut view.period, period, label);
                    }
                });
        }
    });
    ui.horizontal_wrapped(|ui| {
        for (page, label) in Page::ALL {
            ui.selectable_value(&mut view.dashboard.page, page, label);
        }
    });
    if view.dashboard.page.historical() {
        view.granularity = if view.dashboard.page == Page::Hourly {
            Granularity::Hour
        } else {
            Granularity::Day
        };
        ui.horizontal_wrapped(|ui| {
            let input = ui.add(
                egui::TextEdit::singleline(&mut view.model_filter)
                    .hint_text("Exact model name")
                    .char_limit(128)
                    .desired_width(180.0),
            );
            if ui.button("Filter model").clicked()
                || (input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                view.applied_model = (!view.model_filter.trim().is_empty())
                    .then(|| view.model_filter.trim().to_owned());
            }
            if view.applied_model.is_some() && ui.button("Clear model filter").clicked() {
                view.model_filter.clear();
                view.applied_model = None;
            }
        });
        let provider = view
            .provider
            .map(history::provider)
            .unwrap_or("All providers");
        let dates = view
            .effective_period()
            .range()
            .map(|r| {
                let date = |ms| {
                    chrono::DateTime::from_timestamp_millis(ms)
                        .unwrap()
                        .with_timezone(&Local)
                        .format("%b %d, %Y")
                        .to_string()
                };
                format!("{} - {}", date(r.start_ms), date(r.end_ms - 1))
            })
            .unwrap_or_else(|| "Date range unavailable".into());
        ui.small(format!(
            "{provider} · {dates} · Model: {}",
            view.applied_model.as_deref().unwrap_or("All models")
        ));
        if let Some(s) = &view.snapshot {
            for (p, timestamp) in [
                (Provider::Claude, s.last_success_at_ms),
                (Provider::Codex, s.codex_last_success_at_ms),
            ] {
                if view.provider.is_none_or(|selected| selected == p) {
                    let at = timestamp
                        .and_then(chrono::DateTime::from_timestamp_millis)
                        .map(|at| {
                            at.with_timezone(&Local)
                                .format("%b %d %H:%M %Z")
                                .to_string()
                        })
                        .unwrap_or_else(|| "not collected yet".into());
                    ui.small(format!("{} collected: {at}", history::provider(p)));
                }
            }
        }
    } else {
        ui.small("Current sources · independent of historical provider, model and date filters");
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
    ui.separator();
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
    match view.dashboard.page {
        Page::Sources => {
            ui.heading("Local usage history");
            ui.small("History stays on this computer. Stopping collection retains already imported usage.");
            view.sources(ui);
            ui.separator();
            ui.heading("Subscription allowance sources");
            view.oauth.show(ui);
            ui.separator();
            #[cfg(target_os = "linux")]
            {
                if let Some(ready) = view.quota.show(ui) {
                    *launch = Some(ready);
                }
            }
            #[cfg(not(target_os = "linux"))]
            ui.small("Claude reporting is unavailable on this platform.");
            view.allowances.show(ui);
        }
        Page::Allowances => {
            ui.heading("Current subscription windows");
            ui.small("Independent of the history date range · no allowance history is stored.");
            limits::paint(view, ui, theme);
            if ui.button("Manage in Sources").clicked() {
                view.dashboard.page = Page::Sources;
            }
        }
        page => {
            if let Some(s) = &view.snapshot {
                ui.label(status_label(s.status));
            }
            if snapshot_has_partial_codex(view.snapshot.as_ref()) {
                ui.small("Codex coverage can be incomplete. Compressed rollouts and unverified fork history are skipped.");
            }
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
            if !matches!(s.status, Status::Ready | Status::Empty) {
                ui.small("Figures describe the available history; coverage or collection may be incomplete.");
            }
            match page {
                Page::Overview => {
                    let mut metric = view.dashboard.metric;
                    history::overview(ui, s);
                    ui.separator();
                    if ui.available_width() >= 900.0 {
                        let width = ui.available_width();
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                egui::vec2(width * 0.62, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    chart::paint(ui, s, &mut metric);
                                },
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(width * 0.35, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.strong("Current allowances");
                                    limits::paint(view, ui, theme);
                                    ui.separator();
                                    history::top(ui, s, &view.dashboard.prepared);
                                },
                            );
                        });
                    } else {
                        chart::paint(ui, s, &mut metric);
                        ui.separator();
                        history::top(ui, s, &view.dashboard.prepared);
                        ui.separator();
                        ui.strong("Current allowances");
                        limits::paint(view, ui, theme);
                    }
                    view.dashboard.metric = metric;
                }
                Page::Models => history::models(ui, s, &view.dashboard.prepared),
                Page::Daily => history::daily(ui, s, &view.dashboard.prepared),
                Page::Hourly => history::hourly(ui, s),
                _ => unreachable!(),
            }
        }
    }
}

// Keep tests last for the literal census (D27).
#[cfg(test)]
mod tests;
