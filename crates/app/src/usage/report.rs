//! What AI usage declares in the frame report (D13): its measured modes and one named series per
//! kind of work, so none of it is published as the framework's cost.

use super::{View, request_comparison};
use crate::Window;
use eframe::egui;
use std::{
    io::{self, Write},
    path::PathBuf,
    time::Duration,
};
use usage_core::Service;

#[derive(Clone, Copy)]
pub(super) enum Measurement {
    Open,
    Closed,
    Allowances,
    Dashboard,
}

pub(crate) fn configure_measurement(window: &mut Window, ctx: &egui::Context, measuring: bool) {
    window.usage.measuring = measuring;
    if !measuring {
        return;
    }
    let mode = match std::env::var("MEASURE_USAGE").ok().as_deref() {
        Some("open") => Measurement::Open,
        Some("closed") => Measurement::Closed,
        Some("allowances") => Measurement::Allowances,
        Some("dashboard") => {
            if let Some(cache) = std::env::var_os("MEASURE_USAGE_CACHE") {
                let ctx = ctx.clone();
                window.usage.service = Some(Service::new(PathBuf::from(cache), move || {
                    ctx.request_repaint()
                }));
            }
            window.usage.measured = Some(Measurement::Dashboard);
            window.usage.open = true;
            window.usage.allowances.prepare_measurement();
            window.usage.allowances.set_enabled(true);
            return;
        }
        _ => return,
    };
    let Some(root) = std::env::var_os("MEASURE_USAGE_ROOT").map(PathBuf::from) else {
        return;
    };
    let Some(cache) = std::env::var_os("MEASURE_USAGE_CACHE").map(PathBuf::from) else {
        return;
    };
    let ctx = ctx.clone();
    let service = Service::new(cache, move || ctx.request_repaint());
    service.enable(vec![root]);
    window.usage.service = Some(service);
    window.usage.measured = Some(mode);
    window.usage.open = matches!(mode, Measurement::Open | Measurement::Allowances);
    if matches!(mode, Measurement::Allowances) {
        window.usage.dashboard.page = super::dashboard::Page::Allowances;
        window.usage.allowances.prepare_measurement();
        window.usage.allowances.set_enabled(true);
    }
    request_comparison(&mut window.usage);
}

/// The report's names for the series, by index. The chip's work — reading the sources, scheduling
/// the Codex read, painting the chip and its summary — is a series of its own, so it is never
/// published as the integrated chrome's cost or the framework's (#283).
const SERIES: [&str; 3] = ["Usage snapshot", "Usage paint", "Usage chip"];
pub(super) const CHIP: usize = 2;

#[derive(Default)]
pub(super) struct Timing {
    pub(super) pending: [Option<Duration>; 3],
    series: [crate::measure::Series; 3],
    totals: [Duration; 3],
    frames: [usize; 3],
    painted: [usize; 8],
    scrolled: usize,
    allowance_windows: usize,
}

impl Timing {
    pub(super) fn record(&mut self, index: usize, cost: Duration) -> Duration {
        *self.pending[index].get_or_insert_default() += cost;
        cost
    }
}

impl View {
    #[cfg(all(test, unix))]
    pub(crate) fn reference_dashboard_report() -> String {
        let view = Self {
            measured: Some(Measurement::Dashboard),
            ..Self::default()
        };
        let mut report = Vec::new();
        view.publish(&mut report).expect("memory report");
        String::from_utf8(report).expect("the report is text")
    }

    pub(crate) fn close_frame(&mut self) {
        let timing = &mut self.timing;
        for (index, pending) in timing.pending.iter_mut().enumerate() {
            if let Some(cost) = pending.take() {
                timing.series[index].record(cost);
                timing.totals[index] += cost;
                timing.frames[index] += 1;
            }
        }
    }

    pub(crate) fn publish(&self, to: &mut dyn Write) -> io::Result<()> {
        let mode = match self.measured {
            Some(Measurement::Open) => "open",
            Some(Measurement::Closed) => "closed",
            Some(Measurement::Allowances) => "allowances",
            Some(Measurement::Dashboard) => "dashboard",
            None => "none",
        };
        let tokens = self.snapshot.as_ref().map_or(0, |s| s.totals.tokens);
        writeln!(to, "usage measurement: {mode}, tokens={tokens}")?;
        writeln!(
            to,
            "allowance fixture windows: {}",
            self.timing
                .allowance_windows
                .max(self.allowances.measured_windows())
        )?;
        writeln!(
            to,
            "usage dashboard painted: overview_tokens={}, overview_cost={}, models={}, daily={}, hourly={}, allowances={}, sources={}, chart_rects={}, scrolled={}",
            self.timing.painted[0],
            self.timing.painted[1],
            self.timing.painted[2],
            self.timing.painted[3],
            self.timing.painted[4],
            self.timing.painted[5],
            self.timing.painted[6],
            self.timing.painted[7],
            self.timing.scrolled
        )?;
        if matches!(self.measured, Some(Measurement::Dashboard)) {
            writeln!(
                to,
                "usage dashboard fixture: days=365, groups=102, crosses=37230, hourly=168, synthetic=in-memory"
            )?;
        }
        for (index, name) in SERIES.into_iter().enumerate() {
            let frames = self.timing.frames[index];
            let total = self.timing.totals[index];
            writeln!(to, "{name}: frames={frames}, total={total:?}")?;
            writeln!(to, "{name} series: {}", self.timing.series[index])?;
        }
        Ok(())
    }
}

fn stage(ctx: &egui::Context) -> usize {
    (ctx.cumulative_frame_nr() as usize / 8) % 14
}

pub(super) fn scroll_offset(view: &View, ctx: &egui::Context) -> Option<f32> {
    matches!(view.measured, Some(Measurement::Dashboard))
        .then(|| if stage(ctx) % 2 == 1 { 480.0 } else { 0.0 })
}

pub(super) fn observe_scroll(view: &mut View, offset: f32) {
    if matches!(view.measured, Some(Measurement::Dashboard)) && offset > 100.0 {
        view.timing.scrolled += 1;
    }
}

pub(super) fn prepare_pass(view: &mut View, ctx: &egui::Context) {
    if !matches!(view.measured, Some(Measurement::Dashboard)) {
        return;
    }
    use super::dashboard::Page;
    let selected = stage(ctx) / 2;
    let page = [
        Page::Overview,
        Page::Overview,
        Page::Models,
        Page::Daily,
        Page::Hourly,
        Page::Allowances,
        Page::Sources,
    ][selected];
    if view.snapshot.as_ref().is_some_and(|snapshot| {
        view.snapshot_matches_range(snapshot) && snapshot.status == usage_core::Status::Ready
    }) && view.dashboard.page == page
        && super::dashboard::measured_cost(&view.dashboard) == (selected == 1)
    {
        return;
    }
    view.dashboard.page = page;
    super::dashboard::measure_metric(&mut view.dashboard, selected == 1);
    view.period = super::Period::Year;
    view.provider = None;
    view.applied_model = None;
    view.granularity = if page == Page::Hourly {
        usage_core::Granularity::Hour
    } else {
        usage_core::Granularity::Day
    };
    let range = view.effective_period().range().unwrap();
    view.requested_range = Some(range);
    view.snapshot = Some(fixture(range, view.granularity));
    view.hide_result = false;
    super::dashboard::prepare(view);
    ctx.request_repaint();
}

fn fixture(
    range: usage_core::DateRange,
    granularity: usage_core::Granularity,
) -> usage_core::Snapshot {
    use usage_core::{
        Bucket, Cost, Day, DayModel, GroupKind, Model, Provider, Snapshot, Status, Totals,
    };
    let totals = |factor: u128| Totals {
        tokens: 160 * factor,
        tokens_known: true,
        uncached_input: 100 * factor,
        uncached_input_known: true,
        cache_read: 30 * factor,
        cache_read_known: true,
        cache_write: 10 * factor,
        cache_write_known: true,
        output: 20 * factor,
        output_known: true,
        estimate: Some(Cost {
            usd: 0.001 * factor as f64,
            partial: false,
        }),
        ..Totals::default()
    };
    let mut s = Snapshot {
        range: Some(range),
        granularity,
        status: Status::Ready,
        enabled: true,
        codex_enabled: true,
        has_history: true,
        last_success_at_ms: Some(range.end_ms - 1),
        codex_last_success_at_ms: Some(range.end_ms - 1),
        ..Snapshot::default()
    };
    if granularity == usage_core::Granularity::Hour {
        for hour in 0..168 {
            let at =
                chrono::DateTime::from_timestamp_millis(range.start_ms + hour * 3_600_000).unwrap();
            s.buckets.push(Bucket {
                label: at
                    .with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M %:z")
                    .to_string(),
                totals: totals(102),
            });
        }
        s.totals = totals(168 * 102);
        return s;
    }
    for index in 0..102 {
        s.models.push(Model {
            group: if index % 51 == 50 {
                GroupKind::Other
            } else {
                GroupKind::Named
            },
            provider: if index < 51 {
                Provider::Claude
            } else {
                Provider::Codex
            },
            label: format!("fixture-model-{index:03}"),
            totals: totals(365),
        });
    }
    s.model_overflow = vec![Provider::Claude, Provider::Codex];
    let first = chrono::DateTime::from_timestamp_millis(range.start_ms)
        .unwrap()
        .with_timezone(&chrono::Local)
        .date_naive();
    for day in 0..365 {
        let date = first + chrono::TimeDelta::days(day);
        s.daily.push(Day {
            date,
            totals: totals(102),
        });
        for group_index in 0..102 {
            s.day_models.push(DayModel {
                date,
                group_index,
                totals: totals(1),
            });
        }
    }
    s.totals = totals(365 * 102);
    s
}

pub(super) fn shape_start(view: &View, ui: &egui::Ui) -> usize {
    if view.measured.is_none() {
        return 0;
    }
    ui.ctx()
        .graphics(|g| g.get(ui.layer_id()).map_or(0, |p| p.all_entries().len()))
}

pub(super) fn observe(view: &mut View, ui: &egui::Ui, start: usize) {
    if view.measured.is_none() {
        return;
    }
    let mut text = Vec::new();
    let mut bars = 0;
    ui.ctx().graphics(|g| {
        if let Some(list) = g.get(ui.layer_id()) {
            for entry in list.all_entries().skip(start) {
                match &entry.shape {
                    egui::Shape::Text(t)
                        if entry.clip_rect.intersects(t.visual_bounding_rect()) =>
                    {
                        text.push(t.galley.text().to_owned())
                    }
                    egui::Shape::Rect(r)
                        if r.rect.width() < 3.0
                            && r.rect.height() > 0.0
                            && entry.clip_rect.intersects(r.rect) =>
                    {
                        bars += 1
                    }
                    _ => {}
                }
            }
        }
    });
    let has = |needle: &str| text.iter().any(|s| s.contains(needle));
    let index = match view.dashboard.page {
        super::dashboard::Page::Overview
            if bars > 100 && (has("Tokens per day") || has("Est. cost per day")) =>
        {
            Some(if !super::dashboard::measured_cost(&view.dashboard) {
                0
            } else {
                1
            })
        }
        super::dashboard::Page::Models if has("fixture-model-") => Some(2),
        super::dashboard::Page::Daily
            if text.iter().any(|t| {
                // A painted row label and nothing else: the short date, `Nov 27`, with at most its
                // marks. The card's meta also starts with a date, and is painted with no rows.
                let date = t
                    .trim_end_matches(" · today")
                    .trim_end_matches(" · partial");
                let words: Vec<_> = date.split(' ').collect();
                words.len() == 2
                    && chrono::NaiveDate::parse_from_str(
                        &format!("{} {} 2000", words[0], words[1]),
                        "%b %d %Y",
                    )
                    .is_ok()
            }) =>
        {
            Some(3)
        }
        super::dashboard::Page::Hourly if text.iter().any(|t| t.contains(":00 ")) => Some(4),
        super::dashboard::Page::Allowances if has("80% left") && has("33% left") => Some(5),
        super::dashboard::Page::Sources
            if has("Local usage history") && has("Stop collection for all providers") =>
        {
            Some(6)
        }
        _ => None,
    };
    if let Some(index) = index {
        view.timing.painted[index] += 1;
    }
    view.timing.painted[7] += bars;
    if matches!(view.dashboard.page, super::dashboard::Page::Allowances)
        && has("80% left")
        && has("33% left")
    {
        view.timing.allowance_windows = 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    fn dashboard_fixture_paints_every_body_metric_and_real_scroll() {
        let cache =
            std::env::temp_dir().join(format!("ivy282-frame-fixture-{}", std::process::id()));
        let mut view = View {
            measured: Some(Measurement::Dashboard),
            snapshot: Some(usage_core::Snapshot::default()),
            measuring: true,
            open: true,
            service: Some(Service::new(cache.clone(), || {})),
            ..View::default()
        };
        view.allowances.prepare_measurement();
        view.allowances.set_enabled(true);
        let ctx = egui::Context::default();
        for _ in 0..114 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                ..Default::default()
            };
            #[cfg(target_os = "linux")]
            let mut launch = None;
            let mut output = ctx.run_ui(input, |ui| {
                prepare_pass(&mut view, ui.ctx());
                super::super::show(
                    &mut view,
                    ui.ctx(),
                    &crate::theme::Theme::default(),
                    #[cfg(target_os = "linux")]
                    &mut launch,
                );
            });
            output.textures_delta.clear();
        }
        assert!(
            view.timing.painted.iter().all(|v| *v > 0),
            "{:?}",
            view.timing.painted
        );
        assert!(view.timing.scrolled > 0);
        assert_eq!(view.timing.allowance_windows, 2);
        let range = super::super::Period::Year.range().unwrap();
        let fixture = fixture(range, usage_core::Granularity::Day);
        assert_eq!(
            (
                fixture.daily.len(),
                fixture.models.len(),
                fixture.day_models.len()
            ),
            (365, 102, 37230)
        );
        assert_eq!(
            fixture.totals.tokens,
            fixture
                .day_models
                .iter()
                .map(|r| r.totals.tokens)
                .sum::<u128>()
        );
        drop(view);
        let _ = std::fs::remove_dir_all(cache);
    }

    crate::windows_unix_omission!(
        dashboard_fixture_paints_every_body_metric_and_real_scroll,
        "unix-only: native allowance fixture requires Linux x86_64"
    );

    #[test]
    fn selecting_pages_without_body_primitives_proves_nothing() {
        let ctx = egui::Context::default();
        let mut view = View {
            measured: Some(Measurement::Dashboard),
            ..View::default()
        };
        let mut output = ctx.run_ui(Default::default(), |ui| {
            for (page, label) in [
                (super::super::dashboard::Page::Overview, "Overview"),
                (super::super::dashboard::Page::Models, "Models"),
                (super::super::dashboard::Page::Daily, "Daily"),
                (super::super::dashboard::Page::Hourly, "Hourly"),
                (super::super::dashboard::Page::Allowances, "Allowances"),
                (super::super::dashboard::Page::Sources, "Sources"),
            ] {
                view.dashboard.page = page;
                let start = shape_start(&view, ui);
                ui.label(label);
                observe(&mut view, ui, start);
            }
        });
        output.textures_delta.clear();
        assert_eq!(view.timing.painted, [0; 8]);
    }
}
