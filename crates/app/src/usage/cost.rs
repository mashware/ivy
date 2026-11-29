//! The bar has calendar totals of its own: changing the full view's filters must not change them.

use super::{View, local_boundary};
use chrono::{DateTime, Local, TimeDelta};
use eframe::egui;
use std::{path::PathBuf, time::Duration};
use usage_core::{DateRange, Service, SummaryRange, UsageSummary};

#[derive(Default)]
pub(super) struct State {
    started: bool,
    requested: Option<SummaryRange>,
    #[cfg(test)]
    pub(super) cache: Option<PathBuf>,
}

#[derive(Clone, Default)]
pub(super) struct Model {
    pub(super) enabled: bool,
    pub(super) summary: Option<UsageSummary>,
}

pub(super) fn begin_pass(view: &mut View, ctx: &egui::Context, now: i64) {
    if !view.cost.started {
        view.cost.started = true;
        #[cfg(not(test))]
        let cache = super::cache_directory();
        #[cfg(test)]
        let cache = view.cost.cache.clone();
        ensure_service(view, ctx, cache);
    }
    let Some(range) = ranges(now) else {
        return;
    };
    if view.cost.requested != Some(range)
        && let Some(service) = &view.service
    {
        service.request_summary(range);
        view.cost.requested = Some(range);
    }
    if enabled(view) {
        let wait = range.today.end_ms.saturating_sub(now.saturating_mul(1000));
        ctx.request_repaint_after(Duration::from_millis(wait.max(1) as u64));
    }
}

#[cfg(test)]
pub(super) fn fixture(view: &mut View, summary: UsageSummary) {
    view.cost.started = true;
    view.cost.requested = Some(summary.range);
    view.snapshot = Some(usage_core::Snapshot {
        enabled: true,
        summary: Some(summary),
        ..Default::default()
    });
}

pub(super) fn ensure_service(view: &mut View, ctx: &egui::Context, cache: Option<PathBuf>) {
    if view.service.is_none() {
        view.service = cache.map(|cache| {
            let ctx = ctx.clone();
            Service::new(cache, move || ctx.request_repaint())
        });
    }
}

fn enabled(view: &View) -> bool {
    view.snapshot
        .as_ref()
        .is_some_and(|snapshot| snapshot.enabled || snapshot.codex_enabled)
}

pub(super) fn model(view: &View) -> Model {
    let enabled = enabled(view) && !view.measuring;
    let summary = enabled
        .then(|| view.snapshot.as_ref()?.summary.as_ref())
        .flatten()
        .filter(|summary| Some(summary.range) == view.cost.requested)
        .cloned();
    Model { enabled, summary }
}

fn ranges(now: i64) -> Option<SummaryRange> {
    let today = DateTime::from_timestamp(now, 0)?
        .with_timezone(&Local)
        .date_naive();
    let end = today.succ_opt()?;
    Some(SummaryRange {
        today: DateRange {
            start_ms: local_boundary(today, &Local)?,
            end_ms: local_boundary(end, &Local)?,
        },
        last_30_days: DateRange {
            start_ms: local_boundary(end.checked_sub_signed(TimeDelta::days(30))?, &Local)?,
            end_ms: local_boundary(end, &Local)?,
        },
    })
}

#[cfg(test)]
mod tests;
