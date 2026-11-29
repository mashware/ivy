use super::*;
use crate::usage::chip::{
    Source,
    bar_tests::{area, integrated, painted, texts},
};
use eframe::egui;
use usage_core::{Cost, DateRange, SummaryRange, UsageSummary};

fn reading(today: f64, month: f64) -> UsageSummary {
    let now = chrono::Utc::now().timestamp_millis();
    let totals = |usd, tokens| Totals {
        estimate: Some(Cost {
            usd,
            partial: false,
        }),
        tokens,
        tokens_known: true,
        ..Default::default()
    };
    UsageSummary {
        range: SummaryRange {
            today: DateRange {
                start_ms: now - 1000,
                end_ms: now + 86_400_000,
            },
            last_30_days: DateRange {
                start_ms: now - 29 * 86_400_000,
                end_ms: now + 86_400_000,
            },
        },
        today: totals(today, 15_001),
        last_30_days: totals(month, 218_002),
        status: Status::Ready,
    }
}

#[test]
fn small_positive_partial_and_missing_costs_are_not_fabricated_zeroes() {
    let mut totals = Totals::default();
    assert_eq!(amount(&totals, true), "—");
    totals.estimate = Some(Cost {
        usd: 0.0001,
        partial: false,
    });
    assert_eq!(amount(&totals, true), "<$0.01");
    totals.estimate.as_mut().unwrap().partial = true;
    assert_eq!(amount(&totals, true), "<$0.01*");
    assert_eq!(amount(&totals, false), "USD 0.000100 (partial)");
    totals.estimate.as_mut().unwrap().usd = 0.0;
    assert_eq!(amount(&totals, true), "~$0.00*");
}

#[test]
fn cost_alone_opens_a_summary_with_both_ranges_and_platform_notice() {
    let (mut window, ctx) = integrated();
    let area = area(1400.0);
    window.usage.chip.forced = Some((Source::Unsupported, Source::Unsupported));
    crate::usage::cost::fixture(&mut window.usage, reading(0.04, 254.24));
    for _ in 0..2 {
        painted(&mut window, &ctx, area, vec![]);
    }
    let bar = texts(&painted(&mut window, &ctx, area, vec![]));
    assert!(bar.iter().any(|text| text == "Today ~$0.04"), "{bar:?}");
    let strip = crate::chrome::strip(&window, area);
    let at = window.usage.chip.hugged(strip.chip.unwrap()).center();
    for pressed in [true, false] {
        painted(
            &mut window,
            &ctx,
            area,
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
    let shapes = painted(&mut window, &ctx, area, vec![]);
    let summary = crate::usage::chip_summary(&window.usage).expect("cost-only summary opens");
    let drawn = texts(&shapes);
    for text in [
        "AI usage",
        "Estimated cost",
        "Today",
        "Last 30 days",
        "USD 0.040000",
        "USD 254.240000",
        "15001 tokens",
        "218002 tokens",
        "Allowances are not available on this platform.",
        "Open AI usage",
    ] {
        assert!(
            drawn.iter().any(|item| item == text),
            "missing {text}: {drawn:?}"
        );
    }
    assert!(!window.usage.blocks(&ctx));
    for shape in shapes {
        if let egui::Shape::Text(text) = shape.shape
            && [
                "USD 0.040000",
                "USD 254.240000",
                "15001 tokens",
                "218002 tokens",
            ]
            .contains(&text.galley.text())
        {
            let bounds = text.galley.rect.translate(text.pos.to_vec2());
            assert!(
                summary.contains_rect(bounds),
                "figure escapes summary: {bounds:?}"
            );
            assert!(
                shape.clip_rect.contains_rect(bounds),
                "figure clipped: {bounds:?}"
            );
        }
    }
}

#[test]
fn live_cost_changes_leave_the_reserved_bar_width_fixed() {
    let (mut window, ctx) = integrated();
    let area = area(1800.0);
    window.usage.chip.forced = Some((Source::Off, Source::Off));
    crate::usage::cost::fixture(&mut window.usage, reading(0.04, 10.0));
    for _ in 0..2 {
        painted(&mut window, &ctx, area, vec![]);
    }
    let slot = window.usage.chip.slot();
    let tabs = crate::chrome::strip(&window, area).tabs;
    for usd in [999.99, 999_999.0, 999_999_999.0, 1e30] {
        crate::usage::cost::fixture(&mut window.usage, reading(usd, usd));
        let shapes = painted(&mut window, &ctx, area, vec![]);
        assert_eq!(window.usage.chip.slot(), slot);
        assert_eq!(crate::chrome::strip(&window, area).tabs, tabs);
        let rect = window
            .usage
            .chip
            .hugged(crate::chrome::strip(&window, area).chip.unwrap());
        for shape in shapes {
            if let egui::Shape::Text(text) = shape.shape
                && text.galley.text().starts_with("Today ")
            {
                assert!(rect.contains_rect(text.galley.rect.translate(text.pos.to_vec2())));
            }
        }
    }
}

#[test]
fn missing_and_failed_summaries_paint_unknown_or_dimmed_cost() {
    let mut model = Model {
        enabled: true,
        summary: None,
    };
    assert_eq!(label(&model), ("Today —".into(), Tone::Stale));
    let mut value = reading(42.0, 420.0);
    value.status = Status::Stale;
    model.summary = Some(value);
    assert_eq!(label(&model), ("Today ~$42.00".into(), Tone::Stale));
    model.summary.as_mut().unwrap().today.estimate = None;
    assert_eq!(label(&model).0, "Today —");
}

#[test]
fn a_supported_provider_does_not_hide_the_other_platform_limitation() {
    let (mut window, ctx) = integrated();
    let area = area(1600.0);
    let (_, codex) = crate::usage::chip::bar_tests::codex();
    window.usage.chip.forced = Some((Source::Unsupported, codex));
    crate::usage::cost::fixture(&mut window.usage, reading(1.23, 45.6));
    for _ in 0..2 {
        painted(&mut window, &ctx, area, vec![]);
    }
    window.usage.chip.popover = true;
    let drawn = texts(&painted(&mut window, &ctx, area, vec![]));
    assert!(
        drawn
            .iter()
            .any(|text| text == "Claude allowances are not available on this platform."),
        "{drawn:?}"
    );
    assert!(drawn.iter().any(|text| text == "USD 1.230000"), "{drawn:?}");
}

#[test]
fn a_short_summary_scrolls_figures_and_keeps_its_footer_visible_and_clickable() {
    use crate::usage::chip::{Allowance, FIVE_HOURS, Named, Reading, WEEK};
    let (mut window, ctx) = integrated();
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 480.0));
    let now = chrono::Utc::now().timestamp();
    let claude = Source::Read(Reading {
        observed_at: now,
        windows: [FIVE_HOURS, WEEK]
            .into_iter()
            .map(|length| Named {
                name: "window".into(),
                length,
                extra: false,
                window: Allowance {
                    used: Some(38.0),
                    resets_at: Some(now + 3600),
                    expired: false,
                },
            })
            .collect(),
        ..Default::default()
    });
    let (_, codex) = crate::usage::chip::bar_tests::codex();
    window.usage.chip.forced = Some((claude, codex));
    crate::usage::cost::fixture(&mut window.usage, reading(0.04, 254.24));
    for _ in 0..2 {
        painted(&mut window, &ctx, area, vec![]);
    }
    window.usage.chip.popover = true;
    for _ in 0..2 {
        painted(&mut window, &ctx, area, vec![]);
    }
    let before = painted(&mut window, &ctx, area, vec![]);
    let summary = crate::usage::chip_summary(&window.usage).unwrap();
    assert!(
        area.contains_rect(summary),
        "summary outside viewport: {summary:?} in {area:?}"
    );
    let visible = |shapes: &[egui::epaint::ClippedShape], wanted: &str| {
        shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == wanted => {
                let bounds = text.galley.rect.translate(text.pos.to_vec2());
                (area.contains_rect(bounds) && shape.clip_rect.contains_rect(bounds))
                    .then_some(bounds)
            }
            _ => None,
        })
    };
    let footer = visible(&before, "Open AI usage").expect("footer visible before scrolling");
    assert!(
        visible(&before, "USD 254.240000").is_none(),
        "fixture needs scrolling"
    );
    let at = egui::pos2(summary.left() + 30.0, summary.top() + 80.0);
    painted(
        &mut window,
        &ctx,
        area,
        vec![
            egui::Event::PointerMoved(at),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -400.0),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            },
        ],
    );
    for _ in 0..20 {
        painted(&mut window, &ctx, area, vec![]);
    }
    let after = painted(&mut window, &ctx, area, vec![]);
    assert!(
        visible(&after, "USD 254.240000").is_some(),
        "last30days figure unreachable"
    );
    assert_eq!(
        visible(&after, "Open AI usage"),
        Some(footer),
        "footer moved with contents"
    );
    let chip = window
        .usage
        .chip
        .hugged(crate::chrome::strip(&window, area).chip.unwrap())
        .center();
    for _ in 0..2 {
        for pressed in [true, false] {
            painted(
                &mut window,
                &ctx,
                area,
                vec![
                    egui::Event::PointerMoved(chip),
                    egui::Event::PointerButton {
                        pos: chip,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
    }
    let reopened = painted(&mut window, &ctx, area, vec![]);
    assert!(
        visible(&reopened, "USD 254.240000").is_none(),
        "reopening retained the previous scroll offset"
    );
    for pressed in [true, false] {
        painted(
            &mut window,
            &ctx,
            area,
            vec![
                egui::Event::PointerMoved(footer.center()),
                egui::Event::PointerButton {
                    pos: footer.center(),
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
    }
    assert!(
        window.usage.blocks(&ctx),
        "visible footer did not open AI usage"
    );
}
