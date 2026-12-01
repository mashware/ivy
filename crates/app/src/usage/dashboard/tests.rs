#![cfg(test)]

use super::*;
use usage_core::{Cost, Day, DayModel, GroupKind, Model, Totals};

#[derive(Debug)]
struct Text {
    value: String,
    rect: egui::Rect,
    clip: egui::Rect,
}
fn texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<Text> {
    fn add(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Text>) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    add(shape, clip, out);
                }
            }
            egui::Shape::Text(t) => {
                let rect = egui::Rect::from_min_size(t.pos, t.galley.size());
                if clip.intersects(rect) {
                    out.push(Text {
                        value: t.galley.text().into(),
                        rect: rect.intersect(clip),
                        clip,
                    });
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for s in shapes {
        add(&s.shape, s.clip_rect, &mut out);
    }
    out
}
fn pass(
    view: &mut View,
    ctx: &egui::Context,
    size: egui::Vec2,
    events: Vec<egui::Event>,
) -> Vec<Text> {
    #[cfg(target_os = "linux")]
    let mut launch = None;
    let mut output = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            events,
            ..Default::default()
        },
        |ui| {
            super::super::show(
                view,
                ui.ctx(),
                &Theme::default(),
                #[cfg(target_os = "linux")]
                &mut launch,
            );
        },
    );
    output.textures_delta.clear();
    texts(&output.shapes)
}
fn settled(view: &mut View, ctx: &egui::Context, size: egui::Vec2) -> Vec<Text> {
    pass(view, ctx, size, vec![]);
    pass(view, ctx, size, vec![])
}
/// What a pointer resting at `at` reads: the painted frame including its tooltip.
fn hovered(view: &mut View, ctx: &egui::Context, size: egui::Vec2, at: egui::Pos2) -> Vec<Text> {
    ctx.all_styles_mut(|s| {
        s.interaction.tooltip_delay = 0.0;
        s.interaction.show_tooltips_only_when_still = false;
    });
    for _ in 0..3 {
        pass(view, ctx, size, vec![egui::Event::PointerMoved(at)]);
    }
    pass(view, ctx, size, vec![egui::Event::PointerMoved(at)])
}
fn short(date: chrono::NaiveDate) -> String {
    date.format("%b %-d").to_string()
}
fn find<'a>(text: &'a [Text], wanted: &str) -> &'a Text {
    text.iter()
        .find(|t| t.value == wanted)
        .unwrap_or_else(|| panic!("missing {wanted}: {text:?}"))
}
fn click(view: &mut View, ctx: &egui::Context, size: egui::Vec2, at: egui::Pos2) {
    for pressed in [true, false] {
        pass(
            view,
            ctx,
            size,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
}
pub(super) fn totals(tokens: u128, cost: f64) -> Totals {
    Totals {
        tokens,
        tokens_known: true,
        uncached_input: tokens / 2,
        uncached_input_known: true,
        output: tokens / 2,
        output_known: true,
        cache_read_known: true,
        cache_write_known: true,
        estimate: Some(Cost {
            usd: cost,
            partial: false,
        }),
        ..Default::default()
    }
}
pub(super) fn fixture() -> View {
    let range = Period::Month.range().unwrap();
    let day = Local::now().date_naive();
    let t = totals(240, 2.4);
    let mut view = View {
        open: true,
        requested_range: Some(range),
        snapshot: Some(Snapshot {
            status: Status::Ready,
            range: Some(range),
            granularity: Granularity::Day,
            has_history: true,
            totals: t.clone(),
            daily: vec![Day {
                date: day,
                totals: t.clone(),
            }],
            models: vec![Model {
                provider: Provider::Claude,
                label: "model-alpha".into(),
                group: GroupKind::Named,
                totals: t.clone(),
            }],
            day_models: vec![DayModel {
                date: day,
                group_index: 0,
                totals: t,
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    prepare(&mut view);
    view
}
#[test]
fn dashboard_navigation_metric_scroll_and_close_remain_reachable() {
    for size in [egui::vec2(1100.0, 740.0), egui::vec2(800.0, 480.0)] {
        let ctx = egui::Context::default();
        let mut view = fixture();
        let mut painted = settled(&mut view, &ctx, size);
        let tokens = find(&painted, "240");
        assert!(tokens.clip.contains_rect(tokens.rect));
        let heading = find(&painted, "AI usage").rect;
        let wheel_at = tokens.rect.center();
        for _ in 0..8 {
            if painted.iter().any(|t| t.value == "Est. cost") {
                break;
            }
            painted = pass(
                &mut view,
                &ctx,
                size,
                vec![
                    egui::Event::PointerMoved(wheel_at),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -50.0),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                    },
                ],
            );
        }
        let metric = painted
            .iter()
            .rev()
            .find(|t| t.value == "Est. cost")
            .unwrap()
            .rect
            .center();
        click(&mut view, &ctx, size, metric);
        assert!(view.dashboard.metric == chart::Metric::Cost);
        let painted = settled(&mut view, &ctx, size);
        let at = find(&painted, "Est. cost per day").rect.center();
        for _ in 0..8 {
            pass(
                &mut view,
                &ctx,
                size,
                vec![
                    egui::Event::PointerMoved(at),
                    egui::Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: egui::vec2(0.0, -100.0),
                        modifiers: egui::Modifiers::NONE,
                        phase: egui::TouchPhase::Move,
                    },
                ],
            );
        }
        let scrolled = settled(&mut view, &ctx, size);
        assert_eq!(find(&scrolled, "AI usage").rect.top(), heading.top());
        let models = find(&scrolled, "Models").rect.center();
        click(&mut view, &ctx, size, models);
        let painted = settled(&mut view, &ctx, size);
        find(&painted, "Models by estimated cost");
        find(&painted, "model-alpha");
        let daily = find(&painted, "Daily").rect.center();
        click(&mut view, &ctx, size, daily);
        let painted = settled(&mut view, &ctx, size);
        find(&painted, "Daily usage");
        if size.x < 1000.0 {
            let at = find(&painted, "Input").rect.center();
            for _ in 0..3 {
                pass(
                    &mut view,
                    &ctx,
                    size,
                    vec![
                        egui::Event::PointerMoved(at),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(-500.0, 0.0),
                            modifiers: egui::Modifiers::NONE,
                            phase: egui::TouchPhase::Move,
                        },
                    ],
                );
            }
            let scrolled = settled(&mut view, &ctx, size);
            find(&scrolled, "model-alpha");
        } else {
            find(&painted, "model-alpha");
        }
        let previous = egui::Id::new("dashboard-previous-console");
        view.focus = Some(previous);
        let painted = settled(&mut view, &ctx, size);
        let close = painted
            .iter()
            .find(|t| t.value.is_empty() && t.rect.top() < heading.bottom())
            .expect("close button text slot")
            .rect
            .center();
        click(&mut view, &ctx, size, close);
        assert!(!view.open);
        assert_eq!(ctx.memory(|memory| memory.focused()), Some(previous));
    }
}
#[test]
fn hourly_is_lazy_and_restores_daily_period_and_rejects_late_scope() {
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 740.0);
    let mut view = fixture();
    let painted = settled(&mut view, &ctx, size);
    click(
        &mut view,
        &ctx,
        size,
        find(&painted, "Hourly").rect.center(),
    );
    assert_eq!(view.granularity, Granularity::Hour);
    assert!(view.period == Period::Month);
    assert!(view.effective_period() == Period::Week);
    let painted = settled(&mut view, &ctx, size);
    assert!(painted.iter().all(|t| t.value != "240"));
    assert!(!view.snapshot_matches_range(view.snapshot.as_ref().unwrap()));
    click(&mut view, &ctx, size, find(&painted, "Daily").rect.center());
    assert_eq!(view.granularity, Granularity::Day);
    assert!(view.effective_period() == Period::Month);
    let painted = settled(&mut view, &ctx, size);
    click(&mut view, &ctx, size, find(&painted, "Codex").rect.center());
    assert!(!view.snapshot_matches_range(view.snapshot.as_ref().unwrap()));
    view.hide_result = false;
    let painted = settled(&mut view, &ctx, size);
    find(&painted, "Waiting for selected history...");
    assert!(
        painted
            .iter()
            .all(|t| t.value != "Daily usage" && t.value != "model-alpha")
    );
}
#[test]
fn partial_costs_and_overflow_never_claim_an_exact_leader() {
    let mut view = fixture();
    let s = view.snapshot.as_mut().unwrap();
    s.model_overflow = vec![Provider::Claude];
    s.totals.estimate.as_mut().unwrap().partial = true;
    s.totals.estimate_causes.missing_rate = true;
    s.totals.estimate_causes.missing_counts = true;
    prepare(&mut view);
    view.dashboard.page = Page::Daily;
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 740.0);
    let text = settled(&mut view, &ctx, size);
    find(&text, "—");
    assert!(text.iter().all(|t| t.value != "model-alpha"));
    let summary = text
        .iter()
        .find(|t| t.value.contains("est. \u{2265}$2.40"))
        .unwrap_or_else(|| panic!("footer lower bound: {text:?}"))
        .rect
        .center();
    let hover = hovered(&mut view, &ctx, size, summary);
    assert!(hover.iter().any(|t| {
        t.value
            .contains("Partial estimate · at least USD 2.400000 · no rate, missing counts")
    }));
    view.dashboard.page = Page::Models;
    let text = settled(&mut view, &ctx, size);
    assert!(
        text.iter()
            .any(|t| t.value.ends_with("· ranking incomplete"))
    );
}

#[test]
fn sources_navigation_keeps_all_four_independent_grants_and_ignores_scope_filters() {
    use std::sync::atomic::Ordering;
    let size = egui::vec2(1100.0, 740.0);
    for sign_in in [false, true] {
        for client in [false, true] {
            let ctx = egui::Context::default();
            let mut view = fixture();
            let cache = std::env::temp_dir().join(format!(
                "ivy-282-dashboard-grants-{}-{sign_in}-{client}",
                std::process::id()
            ));
            view.service = Some(Service::new(cache.clone(), || {}));
            let count = super::super::source_fixture(&mut view);
            super::super::configure(
                &mut view,
                crate::settings::Usage {
                    codex_sign_in: sign_in,
                    codex_client: client,
                    ..Default::default()
                },
            );
            view.provider = Some(Provider::Codex);
            view.applied_model = Some("unmatched model".into());
            view.hide_result = true;
            let painted = settled(&mut view, &ctx, size);
            click(
                &mut view,
                &ctx,
                size,
                find(&painted, "Sources").rect.center(),
            );
            let painted = settled(&mut view, &ctx, size);
            find(&painted, "Local usage history");
            find(&painted, "Claude Code · Local, unassigned history");
            assert!(
                painted
                    .iter()
                    .all(|t| t.value != "Updating selected scope...")
            );
            assert_eq!(
                count.load(Ordering::Relaxed),
                0,
                "navigation grants no source"
            );
            let native = super::super::source_admission(&mut view, &ctx);
            assert_eq!(count.load(Ordering::Relaxed), usize::from(sign_in));
            assert_eq!(
                native,
                client && super::super::allowances::SUPPORTED_PLATFORM
            );
            assert_eq!(view.preferences.codex_sign_in, sign_in);
            assert_eq!(view.preferences.codex_client, client);
            drop(view);
            let _ = std::fs::remove_dir_all(cache);
        }
    }
}

#[test]
fn hourly_rows_keep_dst_offsets_and_header_collection_times_are_independent() {
    let mut view = fixture();
    let s = view.snapshot.as_mut().unwrap();
    s.enabled = true;
    s.codex_enabled = true;
    s.last_success_at_ms = Some(1_800_003_600_000);
    s.codex_last_success_at_ms = Some(1_800_000_000_000);
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 740.0);
    let painted = settled(&mut view, &ctx, size);
    // The exact wording against a fixed clock is `collected_time_is_the_oldest…`'s job; here,
    // one label whose hover carries both providers.
    let labels: Vec<_> = painted
        .iter()
        .filter(|t| t.value.starts_with("Collected "))
        .collect();
    assert_eq!(labels.len(), 1, "{painted:?}");
    let label = labels[0];
    let hover = hovered(&mut view, &ctx, size, label.rect.center());
    for provider in ["Claude Code: collected", "Codex: collected"] {
        assert!(
            hover.iter().any(|t| t.value.contains(provider)),
            "{provider}: {hover:?}"
        );
    }
    view.dashboard.page = Page::Hourly;
    view.granularity = Granularity::Hour;
    let range = view.effective_period().range().unwrap();
    view.requested_range = Some(range);
    let s = view.snapshot.as_mut().unwrap();
    s.granularity = Granularity::Hour;
    s.range = Some(range);
    s.buckets = vec![
        usage_core::Bucket {
            label: "2026-10-25 02:00 +02:00".into(),
            totals: totals(123, 1.0),
        },
        usage_core::Bucket {
            label: "2026-10-25 02:00 +01:00".into(),
            totals: totals(456, 2.0),
        },
    ];
    let painted = settled(&mut view, &ctx, size);
    let earlier = find(&painted, "2026-10-25 02:00 +02:00");
    let later = find(&painted, "2026-10-25 02:00 +01:00");
    assert!(later.rect.top() < earlier.rect.top());
    find(&painted, "123");
    find(&painted, "456");
}

#[test]
fn chart_metric_switch_changes_the_painted_day_model_stack_heights() {
    let mut view = fixture();
    let s = view.snapshot.as_mut().unwrap();
    let day = Local::now().date_naive();
    s.daily = vec![
        Day {
            date: day.pred_opt().unwrap(),
            totals: totals(100, 1.0),
        },
        Day {
            date: day,
            totals: totals(50, 10.0),
        },
    ];
    s.day_models = s
        .daily
        .iter()
        .map(|d| DayModel {
            date: d.date,
            group_index: 0,
            totals: d.totals.clone(),
        })
        .collect();
    let ctx = egui::Context::default();
    let heights = |mut metric| {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1100.0, 740.0),
                )),
                ..Default::default()
            },
            |ui| chart::paint(ui, s, &mut metric),
        );
        output.textures_delta.clear();
        let color = chart::series_color(s, 0);
        let mut bars = Vec::new();
        fn collect(shape: &egui::Shape, color: egui::Color32, bars: &mut Vec<egui::Rect>) {
            match shape {
                egui::Shape::Vec(shapes) => {
                    for s in shapes {
                        collect(s, color, bars)
                    }
                }
                egui::Shape::Rect(r)
                    if r.fill == color && r.rect.width() < 40.0 && r.rect.height() > 10.0 =>
                {
                    bars.push(r.rect)
                }
                _ => {}
            }
        }
        for shape in &output.shapes {
            collect(&shape.shape, color, &mut bars);
        }
        bars.sort_by(|a, b| a.left().total_cmp(&b.left()));
        bars.into_iter().map(|r| r.height()).collect::<Vec<_>>()
    };
    heights(chart::Metric::Tokens);
    let tokens = heights(chart::Metric::Tokens);
    let cost = heights(chart::Metric::Cost);
    assert_eq!(tokens.len(), 2, "{tokens:?}");
    assert_eq!(cost.len(), 2, "{cost:?}");
    assert!((tokens[0] / tokens[1] - 2.0).abs() < 0.01, "{tokens:?}");
    assert!((cost[0] / cost[1] - 0.1).abs() < 0.01, "{cost:?}");
}

#[test]
fn sources_clear_all_requires_the_visible_confirmation_and_cancel_preserves_figures() {
    let mut view = fixture();
    let size = egui::vec2(1100.0, 740.0);
    let ctx = egui::Context::default();
    let cache =
        std::env::temp_dir().join(format!("ivy-282-dashboard-clear-{}", std::process::id()));
    view.service = Some(Service::new(cache.clone(), || {}));
    view.snapshot.as_mut().unwrap().enabled = true;
    let painted = settled(&mut view, &ctx, size);
    click(
        &mut view,
        &ctx,
        size,
        find(&painted, "Sources").rect.center(),
    );
    let painted = settled(&mut view, &ctx, size);
    find(&painted, "Stop collection for all providers");
    click(
        &mut view,
        &ctx,
        size,
        find(&painted, "Clear all collected usage...").rect.center(),
    );
    let painted = settled(&mut view, &ctx, size);
    assert!(view.confirm_clear);
    assert!(!view.hide_result);
    find(&painted, "Clear all history and stop collection");
    click(
        &mut view,
        &ctx,
        size,
        find(&painted, "Cancel").rect.center(),
    );
    assert!(!view.confirm_clear);
    assert!(!view.hide_result);
    assert_eq!(view.snapshot.as_ref().unwrap().totals.tokens, 240);
    let painted = settled(&mut view, &ctx, size);
    click(
        &mut view,
        &ctx,
        size,
        find(&painted, "Clear all collected usage...").rect.center(),
    );
    let painted = settled(&mut view, &ctx, size);
    click(
        &mut view,
        &ctx,
        size,
        find(&painted, "Clear all history and stop collection")
            .rect
            .center(),
    );
    assert!(!view.confirm_clear);
    assert!(view.hide_result);
    drop(view);
    let _ = std::fs::remove_dir_all(cache);
}

#[test]
fn models_place_complete_named_estimates_before_unranked_partial_and_typed_remainders() {
    let mut view = fixture();
    view.dashboard.page = Page::Models;
    let s = view.snapshot.as_mut().unwrap();
    let mut partial = totals(900, 999.0);
    partial.estimate.as_mut().unwrap().partial = true;
    // Coverage-partial too, so the row carries the same mark a partial day does.
    partial.partial = true;
    s.models = vec![
        Model {
            provider: Provider::Claude,
            label: "partial-model".into(),
            group: GroupKind::Named,
            totals: partial,
        },
        Model {
            provider: Provider::Claude,
            label: "remainder".into(),
            group: GroupKind::Other,
            totals: totals(800, 888.0),
        },
        Model {
            provider: Provider::Claude,
            label: "Other models".into(),
            group: GroupKind::Named,
            totals: totals(700, 7.0),
        },
        Model {
            provider: Provider::Claude,
            label: "complete-model".into(),
            group: GroupKind::Named,
            totals: totals(600, 6.0),
        },
    ];
    s.model_overflow = vec![Provider::Claude];
    prepare(&mut view);
    let ctx = egui::Context::default();
    let painted = settled(&mut view, &ctx, egui::vec2(1100.0, 740.0));
    let named = find(&painted, "Other models");
    let complete = find(&painted, "complete-model");
    let partial = find(&painted, "partial-model");
    let remainder = find(&painted, "remainder");
    find(&painted, "Claude Code · combined remainder");
    find(&painted, "Claude Code · partial");
    assert!(named.rect.top() < complete.rect.top());
    assert!(complete.rect.top() < partial.rect.top());
    assert!(complete.rect.top() < remainder.rect.top());
    assert!(
        painted
            .iter()
            .any(|t| t.value.ends_with("· ranking incomplete"))
    );
}

#[test]
fn displayed_no_rate_and_measured_zero_are_distinct() {
    let mut view = fixture();
    view.dashboard.page = Page::Models;
    view.snapshot.as_mut().unwrap().models[0].totals = totals(0, 0.0);
    prepare(&mut view);
    let size = egui::vec2(1100.0, 740.0);
    let ctx = egui::Context::default();
    let painted = settled(&mut view, &ctx, size);
    find(&painted, "$0.00");
    let t = &mut view.snapshot.as_mut().unwrap().models[0].totals;
    t.estimate = None;
    t.estimate_causes.missing_rate = true;
    prepare(&mut view);
    let painted = settled(&mut view, &ctx, size);
    find(&painted, "no rate");
    assert!(painted.iter().all(|t| t.value != "$0.00"));
}

#[test]
fn positive_sub_microdollar_estimates_never_paint_as_measured_zero() {
    let size = egui::vec2(1100.0, 740.0);
    for partial in [false, true] {
        let mut view = fixture();
        view.dashboard.page = Page::Models;
        let value = &mut view.snapshot.as_mut().unwrap().models[0].totals;
        *value = totals(1, 0.0000003);
        value.estimate.as_mut().unwrap().partial = partial;
        prepare(&mut view);
        let ctx = egui::Context::default();
        let painted = settled(&mut view, &ctx, size);
        let cell = find(&painted, if partial { ">$0" } else { "<$0.01" });
        let hover = hovered(&mut view, &ctx, size, cell.rect.center());
        find(
            &hover,
            if partial {
                "Partial estimate · at least USD 0.0000003"
            } else {
                "USD 0.0000003"
            },
        );
        assert!(
            painted
                .iter()
                .all(|t| t.value != "$0.00" && t.value != "USD 0.000000")
        );
    }
}

#[test]
fn range_coverage_does_not_invent_partial_historical_dates() {
    let size = egui::vec2(1100.0, 740.0);
    for status in [
        Status::Partial,
        Status::Limit,
        Status::Stale,
        Status::Disabled,
    ] {
        let mut view = fixture();
        view.dashboard.page = Page::Daily;
        let date = Local::now().date_naive().pred_opt().unwrap();
        let s = view.snapshot.as_mut().unwrap();
        s.status = status;
        s.totals.partial = true;
        s.daily[0].date = date;
        prepare(&mut view);
        let ctx = egui::Context::default();
        let painted = settled(&mut view, &ctx, size);
        find(&painted, status_label(status));
        find(&painted, &short(date));
        assert!(
            painted
                .iter()
                .all(|t| t.value != format!("{} · partial", short(date)))
        );
        view.snapshot.as_mut().unwrap().daily[0].totals.partial = true;
        prepare(&mut view);
        let painted = settled(&mut view, &ctx, size);
        find(&painted, &format!("{} · partial", short(date)));
    }
}

#[test]
fn daily_leader_requires_known_complete_and_untied_competition() {
    let size = egui::vec2(1100.0, 740.0);
    for case in [
        "complete",
        "tie",
        "unknown-count",
        "partial",
        "unknown-model",
    ] {
        let mut view = fixture();
        view.dashboard.page = Page::Daily;
        let s = view.snapshot.as_mut().unwrap();
        let day = s.daily[0].date;
        let mut competitor = totals(if case == "tie" { 240 } else { 100 }, 1.0);
        competitor.tokens_known = case != "unknown-count";
        competitor.partial = case == "partial";
        s.models.push(Model {
            provider: Provider::Codex,
            label: "competitor".into(),
            group: if case == "unknown-model" {
                GroupKind::Unknown
            } else {
                GroupKind::Named
            },
            totals: competitor.clone(),
        });
        s.day_models.push(DayModel {
            date: day,
            group_index: 1,
            totals: competitor,
        });
        prepare(&mut view);
        let ctx = egui::Context::default();
        let painted = settled(&mut view, &ctx, size);
        find(&painted, &format!("{} · today", short(day)));
        if case == "complete" {
            find(&painted, "model-alpha");
        } else {
            find(&painted, "—");
            assert!(
                painted.iter().all(|t| t.value != "model-alpha"),
                "a {case} competitor prevents a proven leader"
            );
        }
    }
}

#[test]
fn collection_header_scopes_each_timestamp_and_keeps_first_import_limits_visible() {
    let size = egui::vec2(1100.0, 740.0);
    for (provider, expected) in [
        (None, "Not collected yet"),
        (Some(Provider::Claude), "Collected "),
        (Some(Provider::Codex), "Not collected yet"),
    ] {
        let mut view = fixture();
        view.provider = provider;
        let s = view.snapshot.as_mut().unwrap();
        s.provider = provider;
        s.enabled = true;
        s.codex_enabled = true;
        s.last_success_at_ms = Some(1_800_000_000_000);
        s.codex_last_success_at_ms = None;
        let ctx = egui::Context::default();
        let painted = settled(&mut view, &ctx, size);
        assert!(
            painted.iter().any(|t| t.value.starts_with(expected)),
            "{expected}: {painted:?}"
        );
        assert_eq!(
            painted
                .iter()
                .filter(|t| t.value.starts_with("Collected") || t.value == "Not collected yet")
                .count(),
            1,
            "one collected time for {provider:?}"
        );
        for status in [Status::Partial, Status::Limit] {
            let s = view.snapshot.as_mut().unwrap();
            s.last_success_at_ms = None;
            s.status = status;
            view.hide_result = true;
            let painted = settled(&mut view, &ctx, size);
            find(&painted, status_label(status));
            find(&painted, "Not collected yet");
            find(&painted, "Updating selected scope...");
            assert!(painted.iter().all(|t| t.value != "240"));
        }
    }
}

#[test]
fn collected_time_is_the_oldest_collecting_source_and_names_an_earlier_day() {
    let now = 1_800_000_000_000;
    let local = |ms| {
        chrono::DateTime::from_timestamp_millis(ms)
            .unwrap()
            .with_timezone(&Local)
    };
    let hour = 3_600_000;
    let (label, detail) = collected_text(
        None,
        [
            (Provider::Claude, true, Some(now - hour)),
            (Provider::Codex, true, Some(now - 2 * hour)),
        ],
        now,
    );
    let oldest = local(now - 2 * hour);
    let expected = if oldest.date_naive() == local(now).date_naive() {
        oldest.format("Collected %H:%M").to_string()
    } else {
        oldest.format("Collected %b %-d %H:%M").to_string()
    };
    assert_eq!(label, expected);
    assert!(detail.contains("Claude Code: collected") && detail.contains("Codex: collected"));
    let days = 86_400_000;
    // A provider whose collection is off still has its retained history on screen, so its last
    // sweep counts: an older one sets the time even though the collecting provider is newer.
    let (label, detail) = collected_text(
        None,
        [
            (Provider::Claude, true, Some(now)),
            (Provider::Codex, false, Some(now - 5 * days)),
        ],
        now,
    );
    assert_eq!(
        label,
        local(now - 5 * days)
            .format("Collected %b %-d %H:%M · off")
            .to_string()
    );
    assert!(detail.contains("Codex: collection off, last collected"));
    // A sweep from another year names it, so a year-old reading never passes for this week's.
    let (label, _) = collected_text(
        None,
        [
            (Provider::Claude, true, Some(now)),
            (Provider::Codex, false, Some(now - 400 * days)),
        ],
        now,
    );
    assert_eq!(
        label,
        local(now - 400 * days)
            .format("Collected %b %-d, %Y %H:%M · off")
            .to_string()
    );
    // Off and never collected contributes nothing, and is not "never collected" either.
    let (label, _) = collected_text(
        None,
        [
            (Provider::Claude, true, Some(now)),
            (Provider::Codex, false, None),
        ],
        now,
    );
    assert_eq!(label, local(now).format("Collected %H:%M").to_string());
    let (label, detail) = collected_text(
        None,
        [
            (Provider::Claude, false, None),
            (Provider::Codex, false, None),
        ],
        now,
    );
    assert_eq!(label, "Collection off");
    assert!(detail.contains("Codex: collection off"));
    let (label, _) = collected_text(
        Some(Provider::Claude),
        [
            (Provider::Claude, true, Some(now)),
            (Provider::Codex, true, None),
        ],
        now,
    );
    assert_eq!(label, local(now).format("Collected %H:%M").to_string());
}

#[test]
fn every_calendar_range_names_its_scope_and_rejects_late_range_model_or_granularity() {
    let size = egui::vec2(1100.0, 740.0);
    for (period, days, label) in [
        (Period::Week, 7, "7 days"),
        (Period::Month, 30, "30 days"),
        (Period::Quarter, 90, "90 days"),
        (Period::Year, 365, "365 days"),
    ] {
        let mut view = fixture();
        view.period = period;
        let range = period.range().unwrap();
        let local_date = |ms| {
            chrono::DateTime::from_timestamp_millis(ms)
                .unwrap()
                .with_timezone(&Local)
                .date_naive()
        };
        let end = local_date(range.end_ms);
        assert_eq!(end, Local::now().date_naive().succ_opt().unwrap());
        assert_eq!((end - local_date(range.start_ms)).num_days(), days);
        view.requested_range = Some(range);
        view.snapshot.as_mut().unwrap().range = Some(range);
        let ctx = egui::Context::default();
        let painted = settled(&mut view, &ctx, size);
        find(&painted, &format!("Last {label}"));
        find(&painted, "240");
        find(&painted, &{
            use chrono::Datelike;
            let (first, last) = (local_date(range.start_ms), local_date(range.end_ms - 1));
            // A range that crosses a year names both years, or 365 days reads `Dec 2 → Dec 1`.
            let day = |d: chrono::NaiveDate| {
                if first.year() == last.year() {
                    short(d)
                } else {
                    d.format("%b %-d, %Y").to_string()
                }
            };
            format!("{} → {}", day(first), day(last))
        });
        let selected = view.snapshot.clone();
        for mismatch in ["range", "model", "granularity"] {
            view.snapshot = selected.clone();
            view.hide_result = false;
            let s = view.snapshot.as_mut().unwrap();
            match mismatch {
                "range" => s.range.as_mut().unwrap().end_ms -= 1,
                "model" => s.model_filter = Some("another-model".into()),
                "granularity" => s.granularity = Granularity::Hour,
                _ => unreachable!(),
            }
            let painted = settled(&mut view, &ctx, size);
            find(&painted, "Waiting for selected history...");
            assert!(painted.iter().all(|t| t.value != "240"));
        }
    }
}

#[test]
fn component_tables_preserve_authoritative_totals_and_daily_dates_are_newest_first() {
    let size = egui::vec2(1100.0, 740.0);
    for page in [Page::Models, Page::Daily] {
        let mut view = fixture();
        view.dashboard.page = page;
        let s = view.snapshot.as_mut().unwrap();
        let mut t = totals(909, 1.0);
        t.uncached_input = 101;
        t.output = 202;
        t.cache_read = 303;
        t.cache_write = 404;
        s.models[0].totals = t.clone();
        s.daily[0].totals = t;
        let today = s.daily[0].date;
        let yesterday = today.pred_opt().unwrap();
        s.daily.insert(
            0,
            Day {
                date: yesterday,
                totals: totals(240, 2.4),
            },
        );
        prepare(&mut view);
        let ctx = egui::Context::default();
        let painted = settled(&mut view, &ctx, size);
        for (heading, value, next) in [
            ("Input", "101", "Output"),
            ("Output", "202", "Cache read"),
            ("Cache read", "303", "Cache write"),
            ("Cache write", "404", "Total"),
            ("Total", "909", "Est. cost"),
        ] {
            let column = find(&painted, heading);
            let value = find(&painted, value);
            assert!(
                value.rect.left() >= column.rect.left()
                    && value.rect.right() <= find(&painted, next).rect.left(),
                "{heading}: {column:?} {value:?}"
            );
            assert!(value.rect.top() > column.rect.bottom());
        }
        assert!(painted.iter().all(|t| t.value != "1010"));
        if page == Page::Daily {
            let newest = find(&painted, &format!("{} · today", short(today)));
            let older = find(&painted, &short(yesterday));
            assert!(newest.rect.top() < older.rect.top());
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn pending_source_setup_completes_while_another_page_is_active() {
    let mut view = fixture();
    view.quota.pending_failure_for_test();
    assert!(view.quota.has_pending_for_test());
    let ctx = egui::Context::default();
    let size = egui::vec2(1100.0, 740.0);
    let painted = settled(&mut view, &ctx, size);
    assert!(!view.quota.has_pending_for_test());
    click(
        &mut view,
        &ctx,
        size,
        find(&painted, "Sources").rect.center(),
    );
    let mut painted = settled(&mut view, &ctx, size);
    let at = find(&painted, "Local usage history").rect.center();
    for _ in 0..15 {
        if painted
            .iter()
            .any(|t| t.value.contains("Fixture setup failed"))
        {
            break;
        }
        painted = pass(
            &mut view,
            &ctx,
            size,
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -100.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                },
            ],
        );
    }
    assert!(
        painted
            .iter()
            .any(|t| t.value.contains("Fixture setup failed")),
        "{painted:?}"
    );
}

#[test]
fn no_store_status_finishes_the_cleared_filtered_view_without_reusing_old_figures() {
    let size = egui::vec2(1100.0, 740.0);
    for page in [Page::Overview, Page::Models, Page::Daily, Page::Hourly] {
        let mut view = fixture();
        view.dashboard.page = page;
        view.provider = Some(Provider::Claude);
        view.applied_model = Some("model-alpha".into());
        view.hide_result = true;
        view.snapshot = Some(Snapshot::default());
        let ctx = egui::Context::default();
        let painted = settled(&mut view, &ctx, size);
        find(&painted, "Collection is off.");
        find(
            &painted,
            "No stored usage. Manage local history in Sources.",
        );
        assert!(painted.iter().all(|t| {
            t.value != "Updating selected scope..."
                && t.value != "Waiting for selected history..."
                && t.value != "240"
                && t.value != "Daily usage"
        }));
    }
}

#[test]
fn populated_overview_cards_keep_modal_width_inside_the_viewport() {
    fn check(shape: &egui::Shape, screen: egui::Rect) {
        match shape {
            egui::Shape::Vec(shapes) => {
                for shape in shapes {
                    check(shape, screen);
                }
            }
            egui::Shape::Rect(r)
                if r.fill == style::rgb(0x0d1013)
                    && r.rect.width() > screen.width() * 0.8
                    && r.rect.height() > screen.height() * 0.8 =>
            {
                assert!(
                    r.rect.left() >= -0.5 && r.rect.right() <= screen.right() + 0.5,
                    "{:?}",
                    r.rect
                );
            }
            _ => {}
        }
    }
    for size in [egui::vec2(1100.0, 740.0), egui::vec2(800.0, 480.0)] {
        let mut view = fixture();
        let t = &mut view.snapshot.as_mut().unwrap().totals;
        t.estimate.as_mut().unwrap().partial = true;
        t.estimate_causes.missing_rate = true;
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        for pass in 0..4 {
            #[cfg(target_os = "linux")]
            let mut launch = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ui| {
                    super::super::show(
                        &mut view,
                        ui.ctx(),
                        &Theme::default(),
                        #[cfg(target_os = "linux")]
                        &mut launch,
                    );
                },
            );
            output.textures_delta.clear();
            if pass >= 2 {
                find(&texts(&output.shapes), "240");
                for shape in &output.shapes {
                    check(&shape.shape, screen);
                }
            }
        }
    }
}

#[test]
fn compact_cost_keeps_partial_lower_bounds_and_positive_values_distinct() {
    for (amount, partial, expected) in [
        (2.395, true, "≥$2.39"),
        (0.0000003, true, ">$0"),
        (0.0000003, false, "<$0.01"),
        (0.0, false, "$0.00"),
    ] {
        let mut view = fixture();
        let totals = &mut view.snapshot.as_mut().unwrap().totals;
        totals.estimate.as_mut().unwrap().usd = amount;
        totals.estimate.as_mut().unwrap().partial = partial;
        prepare(&mut view);
        let ctx = egui::Context::default();
        let size = egui::vec2(1100.0, 740.0);
        let painted = settled(&mut view, &ctx, size);
        let figure = find(&painted, expected).rect.center();
        let hover = hovered(&mut view, &ctx, size, figure);
        assert_eq!(
            hover
                .iter()
                .any(|t| t.value.starts_with("Partial estimate · at least")),
            partial,
            "{expected}: {hover:?}"
        );
    }
}

#[test]
fn overview_links_open_their_views_and_the_limit_banner_opens_sources() {
    let size = egui::vec2(1100.0, 740.0);
    for (link, page) in [("All models", Page::Models), ("Details", Page::Allowances)] {
        let ctx = egui::Context::default();
        let mut view = fixture();
        let painted = settled(&mut view, &ctx, size);
        click(&mut view, &ctx, size, find(&painted, link).rect.center());
        assert_eq!(view.dashboard.page, page, "{link}");
    }
    let ctx = egui::Context::default();
    let mut view = fixture();
    view.snapshot.as_mut().unwrap().status = Status::Limit;
    let painted = settled(&mut view, &ctx, size);
    find(&painted, status_label(Status::Limit));
    assert!(
        painted
            .iter()
            .any(|t| t.value.starts_with("Figures cover "))
    );
    let tab = find(&painted, "Sources").rect;
    let banner = painted
        .iter()
        .find(|t| t.value == "Sources" && t.rect.top() > tab.bottom())
        .expect("banner link");
    click(&mut view, &ctx, size, banner.rect.center());
    assert_eq!(view.dashboard.page, Page::Sources);
}

#[test]
fn a_model_filter_set_in_models_shows_in_the_header_and_clears_there() {
    let size = egui::vec2(1100.0, 740.0);
    let ctx = egui::Context::default();
    let mut view = fixture();
    view.dashboard.page = Page::Models;
    let painted = settled(&mut view, &ctx, size);
    let field = find(&painted, "Filter by exact model name").rect.center();
    click(&mut view, &ctx, size, field);
    pass(
        &mut view,
        &ctx,
        size,
        vec![egui::Event::Text("model-alpha".into())],
    );
    pass(
        &mut view,
        &ctx,
        size,
        vec![egui::Event::Key {
            key: egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }],
    );
    assert_eq!(view.applied_model.as_deref(), Some("model-alpha"));
    assert!(view.hide_result, "a new filter asks for a new comparison");
    view.dashboard.page = Page::Daily;
    let painted = settled(&mut view, &ctx, size);
    find(&painted, "Model: model-alpha");
    click(&mut view, &ctx, size, find(&painted, "Clear").rect.center());
    assert_eq!(view.applied_model, None);
    let painted = settled(&mut view, &ctx, size);
    assert!(painted.iter().all(|t| t.value != "Model: model-alpha"));
}

#[test]
fn a_long_model_filter_never_pushes_close_out_of_reach() {
    // 932 is just inside the wide layout, with a collected time that names its day: the case
    // where the chip has no room in the first row at all and has to move below it.
    for size in [
        egui::vec2(932.0, 640.0),
        egui::vec2(960.0, 640.0),
        egui::vec2(1100.0, 740.0),
    ] {
        let ctx = egui::Context::default();
        let mut view = fixture();
        view.applied_model = Some("m".repeat(120));
        let s = view.snapshot.as_mut().unwrap();
        s.enabled = true;
        s.last_success_at_ms = Some(chrono::Utc::now().timestamp_millis() - 3 * 86_400_000);
        let painted = settled(&mut view, &ctx, size);
        // Present is not enough: a chip squeezed to nothing still carries its text.
        let chip = painted
            .iter()
            .find(|t| t.value.starts_with("Model: "))
            .unwrap_or_else(|| panic!("the applied filter vanished at {size:?}"));
        assert!(
            chip.rect.width() >= 60.0,
            "the chip is squeezed to {:?} at {size:?}",
            chip.rect
        );
        let title = find(&painted, "AI usage").rect;
        let close = painted
            .iter()
            .find(|t| t.value.is_empty() && t.rect.top() < title.bottom())
            .expect("close control")
            .rect;
        assert!(close.right() <= size.x - 16.0, "{close:?} at {size:?}");
        click(&mut view, &ctx, size, close.center());
        assert!(!view.open, "Close did not close at {size:?}");
    }
}

#[test]
fn the_model_chip_shows_only_over_views_it_scopes() {
    let size = egui::vec2(1100.0, 740.0);
    let ctx = egui::Context::default();
    let mut view = fixture();
    view.applied_model = Some("model-alpha".into());
    for (page, shown) in [
        (Page::Daily, true),
        (Page::Allowances, false),
        (Page::Sources, false),
    ] {
        view.dashboard.page = page;
        view.hide_result = false;
        let painted = settled(&mut view, &ctx, size);
        assert_eq!(
            painted.iter().any(|t| t.value == "Model: model-alpha"),
            shown,
            "{page:?}"
        );
    }
}

#[test]
fn rows_with_the_same_label_keep_their_own_exact_figures() {
    let size = egui::vec2(1100.0, 740.0);
    let mut view = fixture();
    view.dashboard.page = Page::Models;
    let s = view.snapshot.as_mut().unwrap();
    s.models = [(Provider::Claude, 1_234_567), (Provider::Codex, 7_654_321)]
        .into_iter()
        .map(|(provider, tokens)| Model {
            provider,
            label: "Unknown model".into(),
            group: GroupKind::Unknown,
            totals: totals(tokens, 1.0),
        })
        .collect();
    prepare(&mut view);
    let ctx = egui::Context::default();
    let painted = settled(&mut view, &ctx, size);
    let cell = find(&painted, "7.65M").rect.center();
    let hover = hovered(&mut view, &ctx, size, cell);
    find(&hover, "7654321");
    assert!(
        hover.iter().all(|t| t.value != "1234567"),
        "another row's figure on hover: {hover:?}"
    );
}

#[test]
fn every_view_opens_under_the_same_header_without_the_old_scope_line() {
    let size = egui::vec2(1100.0, 740.0);
    for page in [
        Page::Overview,
        Page::Models,
        Page::Daily,
        Page::Hourly,
        Page::Allowances,
        Page::Sources,
    ] {
        let ctx = egui::Context::default();
        let mut view = fixture();
        view.dashboard.page = page;
        view.snapshot.as_mut().unwrap().enabled = true;
        view.snapshot.as_mut().unwrap().last_success_at_ms =
            Some(chrono::Utc::now().timestamp_millis());
        let painted = settled(&mut view, &ctx, size);
        for always in ["AI usage", "All", "Claude Code", "Codex"] {
            find(&painted, always);
        }
        if page == Page::Hourly {
            find(&painted, "Last 7 days · local hours");
        } else {
            find(&painted, "Range");
        }
        assert_eq!(
            painted
                .iter()
                .filter(|t| t.value.starts_with("Collected "))
                .count(),
            1,
            "{page:?}"
        );
        assert!(
            painted
                .iter()
                .all(|t| !t.value.contains("· Model: ") && !t.value.contains(" collected: ")),
            "{page:?} still paints the old scope or per-provider lines"
        );
    }
}

#[test]
fn a_daily_row_names_its_iso_date_and_ongoing_day_on_hover() {
    let size = egui::vec2(1100.0, 740.0);
    let ctx = egui::Context::default();
    let mut view = fixture();
    view.dashboard.page = Page::Daily;
    let today = Local::now().date_naive();
    let painted = settled(&mut view, &ctx, size);
    let label = find(&painted, &format!("{} · today", short(today)))
        .rect
        .center();
    let hover = hovered(&mut view, &ctx, size, label);
    find(&hover, &format!("{today} · today, ongoing"));
}

mod cell_formats {
    use super::super::history::cell::*;
    use usage_core::Totals;

    #[test]
    fn complete_tokens_round_to_three_significant_figures() {
        for (value, expected) in [
            (0, "0"),
            (999, "999"),
            (1_234_567, "1.23M"),
            (41_049_999, "41.0M"),
            (812_400_000, "812M"),
            (1_284_000_000, "1.28B"),
            (999_999, "1.00M"),
            (9_996, "10.0K"),
            (99_960, "100K"),
        ] {
            assert_eq!(number(value, false), expected, "{value}");
        }
    }

    #[test]
    fn partial_tokens_truncate_and_say_they_are_a_lower_bound() {
        for (value, expected) in [
            (1_999, "≥1.99K"),
            (999, "≥999"),
            (999_999, "≥999K"),
            (1_999_999, "≥1.99M"),
            (19_999_999, "≥19.9M"),
        ] {
            assert_eq!(tokens(value, true, true).compact, expected, "{value}");
        }
        let unknown = tokens(5, false, true);
        assert_eq!((unknown.compact.as_str(), unknown.partial), ("—", false));
    }

    fn priced(usd: f64, partial: bool) -> Totals {
        Totals {
            tokens_known: true,
            estimate: Some(usage_core::Cost { usd, partial }),
            ..Default::default()
        }
    }

    #[test]
    fn costs_keep_zero_tiny_partial_and_missing_apart() {
        let mut no_rate = Totals::default();
        no_rate.estimate_causes.missing_rate = true;
        for (totals, expected) in [
            (priced(293.104, false), "$293.10"),
            (priced(2.395, true), "≥$2.39"),
            (priced(0.0000003, false), "<$0.01"),
            (priced(0.0000003, true), ">$0"),
            (priced(0.0, false), "$0.00"),
            (no_rate, "no rate"),
            (Totals::default(), "—"),
        ] {
            assert_eq!(cost(&totals).compact, expected, "{:?}", totals.estimate);
        }
        let mut whole_partial = priced(2.395, false);
        whole_partial.partial = true;
        assert_eq!(cost(&whole_partial).compact, "≥$2.39");
        assert!(cost(&priced(293.104, false)).exact.contains("293.104"));
    }
}
