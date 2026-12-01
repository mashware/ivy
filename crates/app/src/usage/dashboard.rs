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
    egui::Frame::new()
        .fill(p.card)
        .inner_margin(egui::Margin::symmetric(24, 16))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("AI usage").size(18.0).strong());
                ui.add_space(8.0);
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
                                ui.scope(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let response = ui
                                        .horizontal(|ui| {
                                            style::dot(ui, color);
                                            style::segment(ui, label, view.provider == provider)
                                        })
                                        .inner;
                                    if response.clicked() {
                                        view.provider = provider;
                                    }
                                });
                            }
                        });
                    });
                let right_width = if wide {
                    collection_width(view, ui) + 154.0
                } else {
                    32.0
                };
                ui.add_space((ui.available_width() - right_width).max(0.0));
                if wide {
                    collection_times(view, ui);
                    range_control(view, ui);
                }
                close = crate::ui::icons::close_button(ui).clicked();
            });
            if !wide {
                ui.horizontal(|ui| {
                    range_control(view, ui);
                    collection_times(view, ui);
                });
            }
        });
    egui::Frame::new()
        .fill(p.card)
        .inner_margin(egui::Margin::symmetric(24, 0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (page, label) in Page::ALL {
                    let selected = view.dashboard.page == page;
                    let response = ui.add(
                        egui::Button::new(egui::RichText::new(label).color(if selected {
                            p.ink
                        } else {
                            p.muted
                        }))
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(egui::Stroke::NONE)
                        .corner_radius(0)
                        .min_size(egui::vec2(0.0, 40.0)),
                    );
                    if selected {
                        ui.painter().line_segment(
                            [response.rect.left_bottom(), response.rect.right_bottom()],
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

fn range_control(view: &mut View, ui: &mut egui::Ui) {
    if view.dashboard.page == Page::Hourly {
        style::note(ui, "Last 7 days · local hours");
    } else {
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
            });
    }
}

fn collected_labels(view: &View) -> Vec<(String, String)> {
    [
        (
            Provider::Claude,
            view.snapshot.as_ref().and_then(|s| s.last_success_at_ms),
        ),
        (
            Provider::Codex,
            view.snapshot
                .as_ref()
                .and_then(|s| s.codex_last_success_at_ms),
        ),
    ]
    .into_iter()
    .filter(|(provider, _)| view.provider.is_none_or(|selected| selected == *provider))
    .map(|(provider, timestamp)| {
        let at = timestamp.and_then(chrono::DateTime::from_timestamp_millis);
        let brief = at
            .map(|at| at.with_timezone(&Local).format("%H:%M").to_string())
            .unwrap_or_else(|| "—".into());
        let full = at
            .map(|at| {
                at.with_timezone(&Local)
                    .format("%b %d %H:%M %Z")
                    .to_string()
            })
            .unwrap_or_else(|| "not collected yet".into());
        (
            format!("{} collected: {brief}", history::provider(provider)),
            format!("{} collected: {full}", history::provider(provider)),
        )
    })
    .collect()
}

fn collection_width(view: &View, ui: &egui::Ui) -> f32 {
    collected_labels(view)
        .iter()
        .map(|(label, _)| {
            ui.painter()
                .layout_no_wrap(
                    label.clone(),
                    egui::FontId::proportional(12.0),
                    style::palette(ui).muted,
                )
                .size()
                .x
                + 8.0
        })
        .sum()
}

fn collection_times(view: &View, ui: &mut egui::Ui) {
    for (label, full) in collected_labels(view) {
        let ink = style::palette(ui).muted;
        let width = ui
            .painter()
            .layout_no_wrap(label.clone(), egui::FontId::proportional(12.0), ink)
            .size()
            .x;
        ui.add_sized(
            egui::vec2(width, 28.0),
            egui::Label::new(egui::RichText::new(label).size(12.0).color(ink)).truncate(),
        )
        .on_hover_text(full);
    }
}

fn scope_controls(view: &mut View, ui: &mut egui::Ui) {
    if !view.dashboard.page.historical() {
        return;
    }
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
    egui::CollapsingHeader::new(format!(
        "{provider} · {dates} · Model: {}",
        view.applied_model.as_deref().unwrap_or("All models")
    ))
    .id_salt("usage-model-scope")
    .show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let input = ui.add(
                egui::TextEdit::singleline(&mut view.model_filter)
                    .hint_text("Exact model name")
                    .char_limit(128)
                    .desired_width(180.0),
            );
            let mut changed = false;
            if ui.button("Filter model").clicked()
                || (input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
            {
                view.applied_model = (!view.model_filter.trim().is_empty())
                    .then(|| view.model_filter.trim().to_owned());
                changed = true;
            }
            if view.applied_model.is_some() && ui.button("Clear model filter").clicked() {
                view.model_filter.clear();
                view.applied_model = None;
                changed = true;
            }
            if changed {
                view.hide_result = true;
                request_comparison(view);
            }
        });
    });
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
    scope_controls(view, ui);
    match view.dashboard.page {
        Page::Sources => {
            style::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.heading("Local usage history");
                style::note(ui, "History stays on this computer. Stopping collection retains already imported usage.");
                view.sources(ui);
            });
            ui.add_space(10.0);
            style::card(ui).show(ui, |ui| {
                ui.set_width(ui.available_width());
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
                style::note(ui, "Claude reporting is unavailable on this platform.");
                view.allowances.show(ui);
            });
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
            if let Some(s) = &view.snapshot
                && !matches!(s.status, Status::Ready | Status::Empty)
            {
                let p = style::palette(ui);
                egui::Frame::new()
                    .fill(p.amber.gamma_multiply(0.12))
                    .stroke(egui::Stroke::new(1.0, p.amber.gamma_multiply(0.5)))
                    .corner_radius(8)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.colored_label(p.amber, status_label(s.status));
                    });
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
                    if ui.available_width() >= 900.0 {
                        let width = ui.available_width();
                        let side = 320.0;
                        let left = width - side - 16.0;
                        ui.spacing_mut().item_spacing.x = 16.0;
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
                                    limits::paint_compact(view, ui, theme);
                                    ui.add_space(10.0);
                                    history::top(ui, s, &view.dashboard.prepared);
                                },
                            );
                        });
                    } else {
                        history::overview(ui, s);
                        ui.add_space(10.0);
                        chart::paint(ui, s, &mut metric);
                        ui.add_space(10.0);
                        history::top(ui, s, &view.dashboard.prepared);
                        ui.add_space(10.0);
                        limits::paint_compact(view, ui, theme);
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
#[cfg(test)]
mod visual_tests;

#[cfg(test)]
mod fidelity_tests;
