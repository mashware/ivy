use super::*;
use chrono::TimeZone;
use usage_core::{Snapshot, Status, Totals};

fn summary(range: SummaryRange) -> UsageSummary {
    UsageSummary {
        range,
        today: Totals::default(),
        last_30_days: Totals::default(),
        status: Status::Ready,
    }
}

#[test]
fn calendar_ranges_cover_today_and_thirty_local_dates() {
    let noon = Local.with_ymd_and_hms(2026, 11, 29, 12, 0, 0).unwrap();
    let actual = ranges(noon.timestamp()).unwrap();
    assert_eq!(
        actual.today.start_ms,
        local_boundary(noon.date_naive(), &Local).unwrap()
    );
    let first = Local.with_ymd_and_hms(2026, 10, 31, 12, 0, 0).unwrap();
    assert_eq!(
        actual.last_30_days.start_ms,
        local_boundary(first.date_naive(), &Local).unwrap()
    );
    assert_eq!(actual.today.end_ms, actual.last_30_days.end_ms);
    let tomorrow = ranges(actual.today.end_ms / 1000).unwrap();
    assert_eq!(tomorrow.today.start_ms, actual.today.end_ms);
    assert_ne!(actual, tomorrow);
}

#[test]
fn yesterday_cannot_be_presented_as_todays_cost_after_rollover() {
    let ctx = egui::Context::default();
    let now = chrono::Utc::now().timestamp();
    let old = ranges(now).unwrap();
    let mut view = View::default();
    fixture(&mut view, summary(old));
    assert!(model(&view).summary.is_some());
    // A service is needed for the production range-request path, even with a cached reading.
    let cache = temporary_cache();
    ensure_service(&mut view, &ctx, Some(cache.clone()));
    begin_pass(&mut view, &ctx, old.today.end_ms / 1000);
    assert!(model(&view).enabled);
    assert!(model(&view).summary.is_none());
    drop(view);
    let _ = std::fs::remove_dir_all(cache);
}

#[test]
fn cost_opt_in_and_range_are_independent_of_modal_filters() {
    let now = chrono::Utc::now().timestamp();
    let range = ranges(now).unwrap();
    let mut view = View::default();
    fixture(&mut view, summary(range));
    view.provider = Some(usage_core::Provider::Codex);
    view.applied_model = Some("a model excluded by the summary".into());
    view.requested_range = Some(DateRange {
        start_ms: 1,
        end_ms: 2,
    });
    assert_eq!(model(&view).summary.unwrap().range, range);
    view.snapshot.as_mut().unwrap().enabled = false;
    assert!(!model(&view).enabled);
    assert!(model(&view).summary.is_none());
    view.snapshot.as_mut().unwrap().codex_enabled = true;
    assert!(model(&view).enabled);
}

fn temporary_cache() -> PathBuf {
    let mut random = [0_u8; 8];
    getrandom::fill(&mut random).unwrap();
    std::env::temp_dir().join(format!(
        "ivy301-startup-{:016x}",
        u64::from_le_bytes(random)
    ))
}

#[test]
fn the_real_pass_bootstraps_the_service_without_opening_the_modal_but_not_when_measured() {
    for measured in [true, false] {
        let mut window = crate::tests::window_of_tabs([["sleep 30", "sleep 30"]]);
        let ctx = egui::Context::default();
        let cache = temporary_cache();
        window.usage.cost.cache = Some(cache.clone());
        window.usage.measuring = measured;
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            super::super::begin_pass(&mut window, ui)
        });
        output.textures_delta.clear();
        assert_eq!(window.usage.service.is_some(), !measured);
        assert!(!window.usage.open);
        assert!(!cache.exists(), "an opted-out startup created a store");
        drop(window);
        let _ = std::fs::remove_dir_all(cache);
    }
}

#[test]
fn a_missing_or_disabled_snapshot_does_not_enable_a_zero_cost_chip() {
    let mut view = View::default();
    assert!(!model(&view).enabled);
    view.snapshot = Some(Snapshot::default());
    assert!(!model(&view).enabled);
    view.measuring = true;
    view.snapshot.as_mut().unwrap().enabled = true;
    assert!(!model(&view).enabled);
}
